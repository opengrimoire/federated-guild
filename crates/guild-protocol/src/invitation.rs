//! How an organization enters a group without trust in the server.
//!
//! The administrator gives an invitation to one organization, for example by mail. It names the group by the hash of its charter, so a server cannot show another administrator. It has a secret that the server never sees, so a server cannot answer in the name of the organization with its own key.

use std::fmt;
use std::str::FromStr;

use guild_secagg::{Identity, SigningKey};
use guild_study::is_visible_text;
use hkdf::Hkdf;
use rand_core::CryptoRng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::{Host, Url};
use zeroize::Zeroizing;

use crate::document::document_id;
use crate::{Document, DocumentError, GroupId, Member, Verified, hex, limits};

const SECRET: usize = 16;
const CHECKSUM: usize = 4;
/// Bytes of the address of a server.
const ADDRESS: usize = 200;
/// The start of the text, with the version of the format.
const PREFIX: &str = "guild1-";

document_id! {
    /// What the server knows about an invitation. It does not reveal the secret.
    InvitationId
}
document_id! {
    /// The hash of a request to join.
    JoinId
}

/// Why a text is not an invitation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvitationError {
    /// It is not complete, or a character is wrong.
    #[error("the invitation is not complete or has a wrong character")]
    Damaged,
    /// The address is not `https`, or has more than a host and a port.
    #[error("the address of the server is not valid")]
    Address,
    /// The name is empty, too long or has hidden characters.
    #[error("the name of the organization is not valid")]
    Name,
}

/// The permission for one organization to join a group.
#[derive(Clone, PartialEq, Eq)]
pub struct Invitation {
    server: Url,
    group: GroupId,
    name: String,
    secret: Zeroizing<[u8; SECRET]>,
}

/// Reads the address of a server. Only a server on the same computer can work without `https`.
///
/// # Errors
///
/// Returns [`InvitationError::Address`] when the address is not acceptable.
pub fn server_address(text: &str) -> Result<Url, InvitationError> {
    let url = Url::parse(text).map_err(|_| InvitationError::Address)?;
    let local = match url.host() {
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        Some(Host::Domain(name)) => name == "localhost",
        None => return Err(InvitationError::Address),
    };
    let simple = url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none()
        && url.username().is_empty()
        && url.password().is_none();
    let secure = url.scheme() == "https" || (url.scheme() == "http" && local);
    if simple && secure && url.as_str().len() <= ADDRESS {
        Ok(url)
    } else {
        Err(InvitationError::Address)
    }
}

impl Invitation {
    /// The largest number of characters of the text of an invitation, without the spaces and line breaks that a mail program adds. A name can have four bytes for each character.
    pub const LONGEST_TEXT: usize = PREFIX.len()
        + 2 * (32 + SECRET + 1 + ADDRESS + limits::NAME * char::MAX_LEN_UTF8 + CHECKSUM);

    /// Makes an invitation with a new secret.
    ///
    /// # Errors
    ///
    /// Fails when the address or the name is not valid.
    pub fn new(
        server: &str,
        group: GroupId,
        name: String,
        rng: &mut impl CryptoRng,
    ) -> Result<Self, InvitationError> {
        if !is_visible_text(&name, limits::NAME) {
            return Err(InvitationError::Name);
        }
        let mut secret = Zeroizing::new([0; SECRET]);
        rng.fill_bytes(secret.as_mut());
        Ok(Self {
            server: server_address(server)?,
            group,
            name,
            secret,
        })
    }

    /// The address of the server.
    pub fn server(&self) -> &Url {
        &self.server
    }

    /// The group.
    pub fn group(&self) -> GroupId {
        self.group
    }

    /// The name that the group will see.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Derives a value from the secret for one use.
    fn derive(&self, purpose: &[u8], parts: &[&[u8]]) -> [u8; 32] {
        let mut value = [0; 32];
        let info = [&[purpose], parts].concat().concat();
        Hkdf::<Sha256>::new(Some(&self.group.0), self.secret.as_ref())
            .expand(&info, &mut value)
            .expect("32 bytes are a valid length for HKDF with SHA-256");
        value
    }

    /// The name of this invitation on the server.
    pub fn id(&self) -> InvitationId {
        InvitationId(self.derive(b"federated-guild/invitation-id/1\0", &[]))
    }

    /// Proves that the owner of the invitation chose this key.
    fn proof(&self, identity: &Identity) -> [u8; 32] {
        self.derive(
            b"federated-guild/invitation-proof/1\0",
            &[&identity.0, self.name.as_bytes()],
        )
    }

    /// The request of an organization that got the invitation.
    ///
    /// # Errors
    ///
    /// Never in practice: the invitation was already checked.
    pub fn accept(&self, key: &SigningKey) -> Result<Verified<JoinRequest>, DocumentError> {
        let identity = Identity::from(key);
        let request = JoinRequest {
            group: self.group,
            invitation: self.id(),
            identity,
            proof: self.proof(&identity),
        };
        Verified::sign(request, key)
    }

    /// Checks a request on the device of the administrator, and gives the new member.
    pub fn admit(&self, request: &Verified<JoinRequest>) -> Option<Member> {
        // The comparison of two hashes tells nothing about the proof through its time.
        let same = Sha256::digest(request.proof) == Sha256::digest(self.proof(&request.identity));
        let valid = request.group == self.group && request.invitation == self.id() && same;
        valid.then(|| Member {
            identity: request.identity,
            name: self.name.clone(),
        })
    }

    /// The text that travels to the organization. Whoever has it can join in its place.
    pub fn to_text(&self) -> Zeroizing<String> {
        let address = self.server.as_str().as_bytes();
        let mut bytes = Zeroizing::new(Vec::new());
        bytes.extend_from_slice(self.group.0.as_slice());
        bytes.extend_from_slice(self.secret.as_ref());
        // Both texts are shorter than 256 bytes, or 320 for the name, which is the last part.
        bytes.push(address.len() as u8);
        bytes.extend_from_slice(address);
        bytes.extend_from_slice(self.name.as_bytes());
        let checksum = checksum(&bytes);
        bytes.extend_from_slice(&checksum);
        Zeroizing::new(format!("{PREFIX}{}", *Zeroizing::new(hex::encode(&*bytes))))
    }
}

fn checksum(bytes: &[u8]) -> [u8; CHECKSUM] {
    let [a, b, c, d, ..] = <[u8; 32]>::from(Sha256::digest(bytes));
    [a, b, c, d]
}

impl FromStr for Invitation {
    type Err = InvitationError;

    /// Reads the text of an invitation. Spaces and line breaks are ignored, because mail programs add them.
    fn from_str(text: &str) -> Result<Self, InvitationError> {
        let compact: Zeroizing<String> =
            Zeroizing::new(text.chars().filter(|c| !c.is_whitespace()).collect());
        let read = || {
            let bytes = Zeroizing::new(hex::decode(compact.strip_prefix(PREFIX)?)?);
            let (content, found) = bytes.split_last_chunk::<CHECKSUM>()?;
            if checksum(content) != *found {
                return None;
            }
            let (group, rest) = content.split_first_chunk::<32>()?;
            let (secret, rest) = rest.split_first_chunk::<SECRET>()?;
            let (length, rest) = rest.split_first()?;
            let (address, name) = rest.split_at_checked(usize::from(*length))?;
            Some((
                GroupId(*group),
                Zeroizing::new(*secret),
                String::from_utf8(address.to_vec()).ok()?,
                String::from_utf8(name.to_vec()).ok()?,
            ))
        };
        let (group, secret, address, name) = read().ok_or(InvitationError::Damaged)?;
        if !is_visible_text(&name, limits::NAME) {
            return Err(InvitationError::Name);
        }
        Ok(Self {
            server: server_address(&address)?,
            group,
            name,
            secret,
        })
    }
}

/// It shows no secret.
impl fmt::Debug for Invitation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Invitation")
            .field("group", &self.group)
            .finish_non_exhaustive()
    }
}

/// The answer to an invitation. The new key of the organization signs it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JoinRequest {
    /// The group.
    pub group: GroupId,
    /// The invitation.
    pub invitation: InvitationId,
    /// The public key of the organization.
    #[serde(with = "hex::identity")]
    pub identity: Identity,
    /// A value that only somebody with the secret of the invitation can calculate. It covers the key and the name.
    #[serde(with = "hex")]
    pub proof: [u8; 32],
}

impl Document for JoinRequest {
    const PURPOSE: &'static str = "join-request";
    const LIMIT: usize = 1024;
    type Id = JoinId;

    fn check(&self) -> Result<(), DocumentError> {
        Ok(())
    }

    fn signer(&self) -> Option<Identity> {
        Some(self.identity)
    }
}
