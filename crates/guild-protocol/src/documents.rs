//! The five documents that make a study: who the group is, what it asks, and who agreed.

use std::collections::BTreeSet;

use guild_secagg::{Identity, Keys, SigningKey};
use guild_study::{Study, is_visible_text};
use rand_core::CryptoRng;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::document::document_id;
use crate::{Document, DocumentError, SumId, hex};

/// Limits of the documents.
pub mod limits {
    /// Characters of the name of a group or an organization.
    pub const NAME: usize = 80;
    /// Shortest time for one exchange, in seconds.
    pub const MIN_EXCHANGE_SECONDS: u32 = 1;
    /// Longest time for one exchange: 14 days.
    pub const MAX_EXCHANGE_SECONDS: u32 = 14 * 24 * 60 * 60;
    /// Members of a group.
    pub const MEMBERS: usize = guild_secagg::MAX_GROUP;
    /// Seconds between the year 1970 and the year 10000. A later time is an error.
    pub const TIME: i64 = 253_402_300_800;
}

document_id! {
    /// The name of a group for ever: the hash of its charter.
    GroupId
}
document_id! {
    /// The hash of one version of a member list.
    ListId
}
document_id! {
    /// The name of a study in a group: the hash of its proposal.
    ProposalId
}
document_id! {
    /// The hash of an approval.
    ApprovalId
}
document_id! {
    /// The hash of a roster.
    RosterId
}

fn require(valid: bool, problem: &'static str) -> Result<(), DocumentError> {
    if valid {
        Ok(())
    } else {
        Err(DocumentError::Content(problem))
    }
}

/// Whether each element is larger than the one before it. Then the list has one order and no repetition.
fn is_ascending<T: Ord>(mut items: impl Iterator<Item = T>) -> bool {
    let Some(mut last) = items.next() else {
        return true;
    };
    items.all(|item| {
        let larger = item > last;
        last = item;
        larger
    })
}

/// The start of a group. The administrator signs it with a key that is only for this group.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Charter {
    /// Name that people read.
    pub name: String,
    /// The key that signs the member lists, the proposals and the rosters.
    #[serde(with = "hex::identity")]
    pub administrator: Identity,
    /// Random bytes, so that two groups never have the same hash.
    #[serde(with = "hex")]
    pub salt: [u8; 32],
}

impl Charter {
    /// The charter of a new group.
    pub fn new(name: String, administrator: &SigningKey, rng: &mut impl CryptoRng) -> Self {
        let mut salt = [0; 32];
        rng.fill_bytes(&mut salt);
        Self {
            name,
            administrator: Identity::from(administrator),
            salt,
        }
    }
}

impl Document for Charter {
    const PURPOSE: &'static str = "charter";
    const LIMIT: usize = 1024;
    type Id = GroupId;

    fn check(&self) -> Result<(), DocumentError> {
        require(
            is_visible_text(&self.name, limits::NAME),
            "the name of the group is empty, too long or has hidden characters",
        )
    }

    fn signer(&self) -> Option<Identity> {
        Some(self.administrator)
    }
}

/// One organization of a group.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    /// Its public key.
    #[serde(with = "hex::identity")]
    pub identity: Identity,
    /// Name that people read. The administrator chose it in the invitation.
    pub name: String,
}

/// The organizations of a group. The administrator signs each version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemberList {
    /// The group.
    pub group: GroupId,
    /// Grows by one with each change.
    pub version: u32,
    /// The members, ordered by identity.
    pub members: Vec<Member>,
}

impl MemberList {
    /// Finds a member.
    pub fn member(&self, identity: &Identity) -> Option<&Member> {
        self.members
            .binary_search_by_key(identity, |member| member.identity)
            .ok()
            .and_then(|position| self.members.get(position))
    }

    /// The next version, with one more organization.
    pub fn with(&self, member: Member) -> Self {
        let mut members = self.members.clone();
        members.push(member);
        members.sort_by_key(|member| member.identity);
        Self {
            group: self.group,
            version: self.version.saturating_add(1),
            members,
        }
    }
}

impl Document for MemberList {
    const PURPOSE: &'static str = "member-list";
    const LIMIT: usize = 64 * 1024;
    type Id = ListId;

    fn check(&self) -> Result<(), DocumentError> {
        require(
            self.members.len() <= limits::MEMBERS,
            "the group has too many members",
        )?;
        require(
            is_ascending(self.members.iter().map(|member| member.identity)),
            "the members are not in order, or one appears twice",
        )?;
        require(
            self.members
                .iter()
                .all(|member| is_visible_text(&member.name, limits::NAME)),
            "the name of a member is empty, too long or has hidden characters",
        )?;
        let names: BTreeSet<_> = self
            .members
            .iter()
            .map(|member| member.name.to_lowercase())
            .collect();
        require(
            names.len() == self.members.len(),
            "two members have the same name",
        )
    }

    fn signer(&self) -> Option<Identity> {
        None
    }
}

/// A question to exactly one version of a group.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    /// The group.
    pub group: GroupId,
    /// The member list. Who joins later waits for the next study, so nobody takes part whom the others did not see.
    pub members: ListId,
    /// The question.
    pub study: Study,
    /// When the approval ends, in seconds since 1970.
    pub approval_end: i64,
    /// The time for each exchange of a sum.
    pub exchange_seconds: u32,
}

impl Document for Proposal {
    const PURPOSE: &'static str = "proposal";
    const LIMIT: usize = guild_study::limits::BYTES + 1024;
    type Id = ProposalId;

    fn check(&self) -> Result<(), DocumentError> {
        let problems = self.study.problems();
        if !problems.is_empty() {
            return Err(DocumentError::Study(problems));
        }
        require(
            (0..limits::TIME).contains(&self.approval_end),
            "the end of the approval is not a real date",
        )?;
        require(
            (limits::MIN_EXCHANGE_SECONDS..=limits::MAX_EXCHANGE_SECONDS)
                .contains(&self.exchange_seconds),
            "the time for an exchange is too short or too long",
        )
    }

    fn signer(&self) -> Option<Identity> {
        None
    }
}

/// The agreement of one organization with one exact proposal, with its public keys for every sum that the study can need.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    /// The proposal.
    pub proposal: ProposalId,
    /// The organization.
    #[serde(with = "hex::identity")]
    pub member: Identity,
    /// The keys, in the order of [`SumId::ALL`].
    #[serde(serialize_with = "write_keys", deserialize_with = "read_keys")]
    pub keys: Vec<Keys>,
}

fn write_keys<S: Serializer>(keys: &[Keys], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(keys.iter().map(|keys| hex::encode(keys.to_bytes())))
}

fn read_keys<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Keys>, D::Error> {
    Vec::<String>::deserialize(deserializer)?
        .iter()
        .map(|text| hex::decode(text).and_then(|bytes| Keys::from_bytes(&bytes).ok()))
        .collect::<Option<_>>()
        .ok_or_else(|| serde::de::Error::custom("a public key does not have the correct form"))
}

impl Document for Approval {
    const PURPOSE: &'static str = "approval";
    const LIMIT: usize = 4 * 1024;
    type Id = ApprovalId;

    fn check(&self) -> Result<(), DocumentError> {
        require(
            self.keys.len() == SumId::ALL.len(),
            "an approval needs the keys of each sum",
        )?;
        let valid = SumId::ALL.iter().zip(&self.keys).all(|(sum, keys)| {
            keys.identity() == self.member && keys.verify(&sum.context(&self.proposal)).is_ok()
        });
        require(valid, "a public key is weak or belongs to something else")
    }

    fn signer(&self) -> Option<Identity> {
        Some(self.member)
    }
}

/// One organization that takes part in a study.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RosterEntry {
    /// The organization.
    #[serde(with = "hex::identity")]
    pub member: Identity,
    /// Its approval.
    pub approval: ApprovalId,
}

/// The organizations that approved a proposal. After the administrator signs it, nobody can join or change its keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roster {
    /// The proposal.
    pub proposal: ProposalId,
    /// The approvals, ordered by identity.
    pub entries: Vec<RosterEntry>,
}

impl Roster {
    /// The roster of some approvals.
    pub fn new<'a>(
        proposal: ProposalId,
        approvals: impl IntoIterator<Item = &'a crate::Verified<Approval>>,
    ) -> Self {
        let mut entries: Vec<_> = approvals
            .into_iter()
            .map(|approval| RosterEntry {
                member: approval.member,
                approval: approval.id(),
            })
            .collect();
        entries.sort_by_key(|entry| entry.member);
        Self { proposal, entries }
    }

    /// The identities, for [`guild_secagg::Session::new`].
    pub fn identities(&self) -> BTreeSet<Identity> {
        self.entries.iter().map(|entry| entry.member).collect()
    }
}

impl Document for Roster {
    const PURPOSE: &'static str = "roster";
    const LIMIT: usize = 24 * 1024;
    type Id = RosterId;

    fn check(&self) -> Result<(), DocumentError> {
        require(
            self.entries.len() <= limits::MEMBERS,
            "the roster has too many members",
        )?;
        require(
            is_ascending(self.entries.iter().map(|entry| entry.member)),
            "the roster is not in order, or a member appears twice",
        )
    }

    fn signer(&self) -> Option<Identity> {
        None
    }
}
