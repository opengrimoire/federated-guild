//! What a server says about a group. Nothing here has a signature: a member uses it to know what to ask for, and checks each answer.

use serde::{Deserialize, Serialize};

use crate::{ListId, ProposalId, SumId, hex};

/// The request to create a group.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewGroup {
    /// The code that the operator of the server gave, when the server needs one.
    pub code: Option<String>,
    /// The signed charter.
    #[serde(with = "hex")]
    pub charter: Vec<u8>,
}

/// The answer to a login.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Token {
    /// The text for the header `Authorization`.
    pub token: String,
}

/// The step inside a sum. `docs/secure-sum.md` numbers them; the public keys are already in the approvals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Exchange {
    /// Members send encrypted pieces of their secrets.
    Share,
    /// Members send their protected numbers.
    Contribute,
    /// Members sign the list of contributors.
    Confirm,
    /// Members send the pieces that open the total.
    Reveal,
}

/// Why a study ended without a result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    /// The administrator stopped it before the start.
    Withdrawn,
    /// Nobody started it in time after the approval.
    NotStarted,
    /// Fewer organizations approved than the study requires.
    TooFewApprovals,
    /// Too many members were away in both attempts of a sum.
    TooFewMembers,
    /// Too many members refused, for example because of an earlier result.
    Refused,
    /// No part of the result has enough organizations.
    NothingVisible,
    /// A member sent something that damages the total.
    Damaged,
}

/// Where a running study is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Progress {
    /// The sum and its attempt.
    pub sum: SumId,
    /// In a sum of values: how many members can be away without a change of the visible parts.
    pub assumed_lost: u32,
    /// The step.
    pub exchange: Exchange,
    /// Seconds until the step ends without the members that are away.
    pub seconds_left: u32,
}

/// The state of a study on the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case", deny_unknown_fields)]
pub enum Phase {
    /// The organizations decide.
    Open {
        /// Approvals that arrived.
        approvals: u32,
    },
    /// The group is fixed, and the computers work.
    Frozen(Progress),
    /// Both totals are open.
    Done,
    /// It ended without a result.
    Failed {
        /// Why.
        reason: Failure,
    },
}

/// A total that is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opened {
    /// The sum and its attempt.
    pub sum: SumId,
    /// The same as in [`Progress`].
    pub assumed_lost: u32,
}

/// One study of a group.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudyStatus {
    /// Its name.
    pub proposal: ProposalId,
    /// Its state.
    pub state: Phase,
    /// The totals that members can check, from the first one.
    pub opened: Vec<Opened>,
}

/// Everything that a member asks for again and again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupStatus {
    /// The newest member list.
    pub members: Option<ListId>,
    /// Answers to invitations that the administrator has not processed. Only the administrator gets it.
    pub waiting: u32,
    /// The studies, from the newest one.
    pub studies: Vec<StudyStatus>,
}

/// Some signed documents of one kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Documents {
    /// The bytes of each document.
    #[serde(with = "hex::list")]
    pub documents: Vec<Vec<u8>>,
}

/// The random number for a login.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Challenge {
    /// The number that the login signs.
    #[serde(with = "hex")]
    pub nonce: [u8; crate::NONCE],
}

/// Why a server does not do what somebody asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum ServerError {
    /// There is no login, or it is too old.
    #[error("the server asks for a new login")]
    Login,
    /// This key cannot do it.
    #[error("the server does not allow this")]
    Forbidden,
    /// It does not exist, or this key cannot know about it.
    #[error("the server does not have this")]
    NotFound,
    /// Something else is already in this place.
    #[error("the server already has another answer")]
    Conflict,
    /// The study is at another step.
    #[error("the study is at another step")]
    NotNow,
    /// The content is wrong.
    #[error("the server cannot accept this content")]
    Invalid,
    /// The content is larger than the limit.
    #[error("the content is too large")]
    TooLarge,
    /// Too many requests in a short time.
    #[error("there are too many requests")]
    TooManyRequests,
    /// The server or the group reached a limit.
    #[error("the server has no more space for this")]
    Full,
    /// The server has a problem of its own.
    #[error("the server has a problem")]
    Internal,
}

/// The body of each answer that is not a success.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Problem {
    /// The reason.
    pub error: ServerError,
}
