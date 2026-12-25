//! Identities, membership lists, signed messages and their limits.
//!
//! The server and the members share this crate, so both check a message with the same code. It has no network, no clock and no storage.

mod document;
mod documents;
mod frozen;
pub mod hex;
mod invitation;
mod login;
mod status;
mod sum;

pub use document::{Document, DocumentError, Verified};
pub use documents::{
    Approval, ApprovalId, Charter, GroupId, ListId, Member, MemberList, Proposal, ProposalId,
    Roster, RosterEntry, RosterId, limits,
};
pub use frozen::{FrozenGroup, GroupError};
pub use invitation::{
    Invitation, InvitationError, InvitationId, JoinId, JoinRequest, server_address,
};
pub use login::{Login, NONCE};
pub use status::{
    Challenge, Documents, Exchange, Failure, GroupStatus, NewGroup, Opened, Phase, Problem,
    Progress, ServerError, StudyStatus, Token,
};
pub use sum::{Attempt, Message, Sum, SumId};

/// A text is not the hexadecimal form of 32 bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("this is not an identifier of 64 hexadecimal digits")]
pub struct NotAnId;

#[cfg(test)]
mod tests;
