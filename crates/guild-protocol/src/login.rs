use ed25519_dalek::Signer;
use guild_secagg::{Identity, SigningKey};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::document::verify;
use crate::{GroupId, hex};

/// Bytes of the random number that a server gives for one login.
pub const NONCE: usize = 32;

/// The proof that somebody has the key of a member or of the administrator.
///
/// It is only for the server, so that others cannot read the messages of a group or fill its disk. No member trusts it: every message with a meaning has its own signature.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Login {
    /// The public key.
    #[serde(with = "hex::identity")]
    pub identity: Identity,
    /// The random number of the server.
    #[serde(with = "hex")]
    pub nonce: [u8; NONCE],
    #[serde(with = "hex")]
    signature: [u8; 64],
}

/// The address is part of the text, so a server cannot use the login of a member on another server.
fn text(server: &Url, group: &GroupId, nonce: &[u8; NONCE]) -> Vec<u8> {
    [
        b"federated-guild/login/1\0".as_slice(),
        &group.0,
        nonce,
        server.as_str().as_bytes(),
    ]
    .concat()
}

impl Login {
    /// Answers the random number of a server.
    pub fn new(key: &SigningKey, server: &Url, group: &GroupId, nonce: [u8; NONCE]) -> Self {
        Self {
            identity: Identity::from(key),
            nonce,
            signature: key.sign(&text(server, group, &nonce)).to_bytes(),
        }
    }

    /// Checks the signature. The server checks the random number and the identity.
    pub fn verify(&self, server: &Url, group: &GroupId) -> bool {
        verify(
            &self.identity,
            &text(server, group, &self.nonce),
            &self.signature,
        )
    }
}
