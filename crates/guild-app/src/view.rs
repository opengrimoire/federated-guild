use guild_member::{InvitationView, LastCopy, Membership, Stop, StudyState, StudyView};
use guild_protocol::{Attempt, Exchange, Failure, GroupId, Phase, ProposalId, Sum};
use guild_study::Period;
use serde::Serialize;

use crate::{Fault, KeyPlace};

/// What this installation is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct About {
    /// The version of the app.
    pub version: String,
    /// The folder with the data.
    pub folder: String,
    /// Where the key of the data is.
    pub key: KeyPlace,
}

/// Everything that the first screen shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Overview {
    /// The groups.
    pub groups: Vec<GroupView>,
    /// The studies of all groups, from the newest one in each group.
    pub studies: Vec<StudyLine>,
    /// The last copy of this installation.
    pub copy: CopyState,
    /// The local data cannot be used.
    pub fault: Option<Fault>,
}

/// The studies that have something new for the person.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    /// The studies that the person can decide now.
    pub decisions: Vec<ProposalId>,
    /// The studies that have their result now.
    pub results: Vec<ProposalId>,
}

impl News {
    /// Whether nothing is new.
    pub fn is_empty(&self) -> bool {
        self.decisions.is_empty() && self.results.is_empty()
    }
}

impl Overview {
    /// What the studies have for the person that they did not have before.
    pub fn news_since(&self, before: &Self) -> News {
        let mut news = News::default();
        for study in &self.studies {
            let old = before.studies.iter().find(|old| old.id == study.id);
            if study.can_decide && !old.is_some_and(|old| old.can_decide) {
                news.decisions.push(study.id);
            }
            let is_done = study.situation == Situation::Done;
            if is_done && old.is_none_or(|old| old.situation != Situation::Done) {
                news.results.push(study.id);
            }
        }
        news
    }

    /// Whether a study has something for the person that it did not have before: a decision or a result.
    pub fn has_news_since(&self, before: &Self) -> bool {
        !self.news_since(before).is_empty()
    }

    /// Whether a study needs that this computer keeps working.
    pub fn needs_computer(&self) -> bool {
        let needs =
            |study: &StudyLine| matches!(study.situation, Situation::Approved | Situation::Running);
        self.studies.iter().any(needs)
    }
}

/// The last copy of this installation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct CopyState {
    /// When, in seconds since 1970.
    pub made: Option<i64>,
    /// Studies that got numbers of this organization after it.
    pub studies_after: u32,
}

impl From<LastCopy> for CopyState {
    fn from(copy: LastCopy) -> Self {
        Self {
            made: copy.made,
            studies_after: copy.studies_after,
        }
    }
}

/// A group.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GroupView {
    /// Its identifier.
    pub id: GroupId,
    /// Its name.
    pub name: String,
    /// The address of its server.
    pub server: String,
    /// Whether this installation administers it.
    pub is_administrator: bool,
    /// The place of this organization.
    pub membership: Membership,
    /// The names of the organizations.
    pub members: Vec<String>,
    /// The organizations that did not use their invitation yet. Only the administrator has them.
    pub invited: Vec<String>,
    /// The last time that the server answered, in seconds since 1970.
    pub answered: Option<i64>,
    /// What did not work in the last look at the server.
    pub fault: Option<Fault>,
}

/// Where a study is for the person in front of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Situation {
    /// Only for an administrator without an own organization in the group: the others decide.
    Open,
    /// It needs a decision.
    Proposed,
    /// The time to decide ended without a decision.
    Missed,
    /// The person said no.
    Declined,
    /// The person said yes, and it has not started.
    Approved,
    /// It started without this organization.
    LeftOut,
    /// This organization took part from another computer or before a copy, so its record is not here.
    Elsewhere,
    /// The computers work on it.
    Running,
    /// This organization does not help any more.
    Stopped {
        /// Why.
        reason: Stop,
    },
    /// The result is here.
    Done,
    /// Only for an administrator without an own organization in the group: the members have the result.
    Finished,
    /// There is no result for anybody.
    Failed {
        /// Why.
        reason: Failure,
    },
    /// The time for a result ended.
    Expired,
}

/// How far the computers are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Work {
    /// The sum.
    pub sum: Sum,
    /// Its attempt.
    pub attempt: Attempt,
    /// The step of the sum.
    pub exchange: Exchange,
    /// When the step ends without the computers that are off, in seconds since 1970.
    pub end: i64,
}

fn work(study: &StudyView) -> Option<Work> {
    match (study.phase, study.step_end) {
        (Some(Phase::Frozen(progress)), Some(end)) => Some(Work {
            sum: progress.sum.sum,
            attempt: progress.sum.attempt,
            exchange: progress.exchange,
            end,
        }),
        _ => None,
    }
}

/// A study in a list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StudyLine {
    /// Its identifier.
    pub id: ProposalId,
    /// Its group.
    pub group: GroupId,
    /// Its title.
    pub title: String,
    /// Its first period. Two studies of a group often differ only in their time.
    pub first_period: Period,
    /// Its last period.
    pub last_period: Period,
    /// Where it is.
    pub situation: Situation,
    /// The end of the time to decide, in seconds since 1970.
    pub deadline: i64,
    /// Organizations that were asked.
    pub invited: u32,
    /// Organizations that the study needs to start.
    pub required: u32,
    /// Organizations that approved, when the server said it.
    pub approvals: Option<u32>,
    /// Organizations that take part, after the start.
    pub participants: Option<u32>,
    /// What the computers do now, when the server said it.
    pub work: Option<Work>,
    /// When the last numbers of this organization left, in seconds since 1970.
    pub sent: Option<i64>,
    /// Whether the person can say yes or no now.
    pub can_decide: bool,
    /// Whether the person can stop the help of this organization.
    pub can_stop: bool,
    /// Whether the person can start it now.
    pub can_start: bool,
    /// Whether the person can withdraw it.
    pub can_withdraw: bool,
    /// What did not work in the last look at the server.
    pub fault: Option<Fault>,
}

impl GroupView {
    pub(crate) fn new(group: guild_member::GroupView, fault: Option<Fault>) -> Self {
        let invited = |invitation: InvitationView| invitation.name;
        Self {
            id: group.id,
            name: group.name,
            server: group.server,
            is_administrator: group.is_administrator,
            membership: group.membership,
            members: group.members,
            invited: group.invitations.into_iter().map(invited).collect(),
            answered: group.answered,
            fault,
        }
    }
}

impl StudyLine {
    pub(crate) fn new(study: &StudyView, now: i64, fault: Option<Fault>) -> Self {
        let situation = situation(study, now);
        let approvals = match study.phase {
            Some(Phase::Open { approvals }) => Some(approvals),
            _ => None,
        };
        let is_open = matches!(study.phase, None | Some(Phase::Open { .. })) && {
            use Situation::{Approved, Declined, Missed, Open, Proposed};
            matches!(situation, Open | Proposed | Missed | Declined | Approved)
        };
        let required = study.content.rules.min_group;
        Self {
            id: study.id,
            group: study.group,
            title: study.content.title.clone(),
            first_period: study.content.first_period,
            last_period: study.content.last_period,
            situation,
            deadline: study.approval_end,
            invited: study.invited,
            required,
            approvals,
            participants: study
                .participants
                .as_ref()
                .map(|names| u32::try_from(names.len()).unwrap_or(u32::MAX)),
            work: work(study),
            sent: study.sent,
            can_decide: now < study.approval_end
                && matches!(situation, Situation::Proposed | Situation::Declined),
            can_stop: matches!(situation, Situation::Approved | Situation::Running),
            can_start: study.is_administrator
                && is_open
                && approvals.is_some_and(|approvals| approvals >= required),
            can_withdraw: study.is_administrator && is_open,
            fault,
        }
    }
}

fn situation(study: &StudyView, now: i64) -> Situation {
    let Some(state) = study.state else {
        return match study.phase {
            None | Some(Phase::Open { .. }) => Situation::Open,
            Some(Phase::Frozen(_)) => Situation::Running,
            Some(Phase::Done) => Situation::Finished,
            Some(Phase::Failed { reason }) => Situation::Failed { reason },
        };
    };
    match state {
        StudyState::Proposed if now >= study.approval_end => Situation::Missed,
        StudyState::Proposed => Situation::Proposed,
        StudyState::Declined => Situation::Declined,
        StudyState::Approved => Situation::Approved,
        StudyState::LeftOut => Situation::LeftOut,
        StudyState::Elsewhere => Situation::Elsewhere,
        StudyState::Running => Situation::Running,
        StudyState::Stopped { reason } => Situation::Stopped { reason },
        StudyState::Done => Situation::Done,
        StudyState::Failed { reason } => Situation::Failed { reason },
        StudyState::Expired => Situation::Expired,
    }
}

#[cfg(test)]
mod tests {
    use guild_protocol::ProposalId;

    use super::*;
    use crate::testing;

    #[test]
    fn only_a_decision_or_a_result_is_news() {
        let lines = testing::overview().studies;
        let with = |situation| Overview {
            studies: lines
                .iter()
                .filter(|line| line.situation == situation)
                .map(|line| StudyLine {
                    id: ProposalId([1; 32]),
                    ..line.clone()
                })
                .collect(),
            ..Overview::default()
        };
        let [asked, waits, runs, done] = [
            Situation::Proposed,
            Situation::Approved,
            Situation::Running,
            Situation::Done,
        ]
        .map(with);
        assert!(asked.has_news_since(&Overview::default()));
        assert!(done.has_news_since(&runs));
        assert!(!asked.has_news_since(&asked));
        assert!(!done.has_news_since(&done));
        assert!(!waits.has_news_since(&asked));
        assert!(!runs.has_news_since(&waits));
    }
}
