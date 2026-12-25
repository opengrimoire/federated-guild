//! The states of a study on the side of a member.
//!
//! The server says where a study is, and the member decides what that means for itself. An end is final: a server cannot open a study again after it said that the study failed, and so cannot ask for another attempt with the same rows.

use guild_compute::Refusal;
use guild_protocol::Failure;
use serde::{Deserialize, Serialize};

/// Why this member stopped to help with a study.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stop {
    /// A person decided it.
    Person,
    /// The group changed by too few members since an earlier result, or between two attempts.
    FewMembersDiffer,
    /// The result could describe a few members together with earlier ones.
    Combination,
    /// An earlier result has the same data divided in another way.
    OtherDivision,
    /// An earlier result used another column or another unit for the same question.
    OtherNumbers,
    /// This organization took part in a study about the same months from another computer or before a copy, and its record is not here.
    MissingRecord,
    /// The numbers of the group contradict themselves.
    Contradiction,
}

impl From<Refusal> for Stop {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::FewMembersDiffer => Self::FewMembersDiffer,
            Refusal::Combination => Self::Combination,
            Refusal::OtherDivision => Self::OtherDivision,
            Refusal::OtherNumbers => Self::OtherNumbers,
            Refusal::MissingRecord => Self::MissingRecord,
            Refusal::Unreadable => Self::Contradiction,
        }
    }
}

/// Where a study is for this member.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum StudyState {
    /// The administrator proposes it, and this member has not decided.
    Proposed,
    /// This member said no.
    Declined,
    /// This member said yes, and the study has not started.
    Approved,
    /// The study started without this member.
    LeftOut,
    /// This organization approved it with the same key in another place, or before it came back from a copy. The record of what it sent is not here.
    Elsewhere,
    /// The computers work on it.
    Running,
    /// This member does not help any more. The others can still finish.
    Stopped {
        /// Why.
        reason: Stop,
    },
    /// The result is here.
    Done,
    /// There is no result for anybody.
    Failed {
        /// Why.
        reason: Failure,
    },
    /// The time for a result ended. This member came back too late, or the server never answered again.
    Expired,
}

impl StudyState {
    /// Whether nothing more can happen.
    pub const fn is_over(self) -> bool {
        matches!(
            self,
            Self::LeftOut | Self::Elsewhere | Self::Done | Self::Failed { .. } | Self::Expired
        )
    }

    /// Whether this member gave its keys to the study, so it has secrets for it.
    pub const fn takes_part(self) -> bool {
        matches!(self, Self::Approved | Self::Running | Self::Stopped { .. })
    }

    /// Whether the study can go from this state to another one. Nothing else changes a state.
    pub const fn can_become(self, next: Self) -> bool {
        matches!(
            (self, next),
            (
                Self::Proposed,
                Self::Declined
                    | Self::Approved
                    | Self::LeftOut
                    | Self::Elsewhere
                    | Self::Failed { .. }
                    | Self::Expired
            ) | (
                Self::Declined,
                Self::Approved
                    | Self::LeftOut
                    | Self::Elsewhere
                    | Self::Failed { .. }
                    | Self::Expired
            ) | (
                Self::Approved,
                Self::Running
                    | Self::Stopped { .. }
                    | Self::LeftOut
                    | Self::Elsewhere
                    | Self::Failed { .. }
                    | Self::Expired
            ) | (
                Self::Running,
                Self::Stopped { .. } | Self::Done | Self::Failed { .. } | Self::Expired
            ) | (
                Self::Stopped { .. },
                Self::LeftOut | Self::Elsewhere | Self::Done | Self::Failed { .. } | Self::Expired
            )
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [StudyState; 10] = [
        StudyState::Proposed,
        StudyState::Declined,
        StudyState::Approved,
        StudyState::LeftOut,
        StudyState::Elsewhere,
        StudyState::Running,
        StudyState::Stopped {
            reason: Stop::Person,
        },
        StudyState::Done,
        StudyState::Failed {
            reason: Failure::TooFewMembers,
        },
        StudyState::Expired,
    ];

    #[test]
    fn an_end_is_final() {
        for state in ALL.into_iter().filter(|state| state.is_over()) {
            assert!(ALL.into_iter().all(|next| !state.can_become(next)));
        }
    }

    #[test]
    fn a_member_that_stopped_does_not_help_again() {
        let stopped = StudyState::Stopped {
            reason: Stop::Person,
        };
        assert!(!stopped.can_become(StudyState::Running));
        assert!(!stopped.can_become(StudyState::Approved));
    }

    #[test]
    fn every_study_can_end() {
        for state in ALL.into_iter().filter(|state| !state.is_over()) {
            assert!(
                ALL.into_iter()
                    .any(|next| next.is_over() && state.can_become(next))
            );
        }
    }
}
