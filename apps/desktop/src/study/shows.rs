//! What each state of a study shows: its step, its marker, its sentence, its actions and its first part.

use gpui::SharedString;
use guild_app::{Situation, StudyLine};
use guild_member::Stop;
use guild_protocol::Failure;

use crate::format::{count, left};
use crate::parts::marker::Kind;
use crate::texts::{Language, studies, study as words};

/// The four steps of a study, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The person says yes or no.
    Decide,
    /// The group gets ready.
    Wait,
    /// The computers add the protected numbers.
    Calculate,
    /// The result is here.
    Result,
}

impl Step {
    /// Every step, in the order of the page.
    pub const ALL: [Self; 4] = [Self::Decide, Self::Wait, Self::Calculate, Self::Result];

    /// The place of the step, from zero.
    pub fn place(self) -> usize {
        Self::ALL
            .iter()
            .position(|step| *step == self)
            .unwrap_or_default()
    }
}

/// The words of the marker of a study.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// The person has to decide.
    NeedsDecision,
    /// The group gets ready.
    WaitsForOthers,
    /// The computers work.
    Working,
    /// There is a result.
    HasResult,
    /// The person said no.
    SaidNo,
    /// The time to decide ended.
    NotDecided,
    /// The study goes on or ended without this organization.
    WithoutYou,
    /// The record is on another computer.
    Elsewhere,
    /// There is no result.
    NoResult,
}

/// What the page knows about the file of this organization for the study.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnFile {
    /// The page asked for it.
    Waiting,
    /// No file is connected.
    Missing,
    /// The file needs answers of the person.
    Unfinished {
        /// How many questions are open.
        questions: usize,
    },
    /// The file has no open question.
    Ready,
}

/// What a person can do on the page of a study.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// To choose the file with the numbers.
    Connect,
    /// To answer what the app asks about the file.
    Answer {
        /// How many questions are open.
        questions: usize,
    },
    /// To look at a file that is not ready and has no open question.
    Look,
    /// To take part with the numbers on the page.
    Approve,
    /// To choose a file after a no.
    Again,
    /// To say no.
    Decline,
    /// To start with the organizations that are ready.
    Start,
    /// To leave the study.
    Stop,
    /// To end the study for the group.
    Withdraw,
    /// To save the result as a file.
    Save,
    /// To open the record of what left this computer.
    Record,
}

/// The first part of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum First {
    /// The six rows of the approval.
    Rows,
    /// The sentence of the state.
    Sentence,
    /// The sentence of the state and the reason of the end.
    Reason,
    /// How many organizations are ready, and when the study starts.
    Start,
    /// What the computers do now.
    Work,
    /// The result.
    Result,
}

/// Where the six rows of the approval are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rows {
    /// On the page.
    Open,
    /// In one closed fold.
    Folded,
}

/// What the page of a study shows in one state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shows {
    /// The step of now, or the step where the study ended.
    pub step: Step,
    /// The look of the marker.
    pub kind: Kind,
    /// The words of the marker.
    pub mark: Mark,
    /// The sentence of the state.
    pub sentence: SharedString,
    /// The one action that the page asks for.
    pub main: Option<Action>,
    /// An action that is in sight and not possible yet, with a line that says why.
    pub dim: Option<Action>,
    /// The other actions, in the order of their buttons.
    pub quiet: Vec<Action>,
    /// The first part of the page.
    pub first: First,
    /// Where the six rows are.
    pub rows: Rows,
}

impl Shows {
    /// Whether the person can do this now.
    pub fn can(&self, action: Action) -> bool {
        self.main == Some(action) || self.quiet.contains(&action)
    }

    /// Whether the page has a button.
    pub fn has_actions(&self) -> bool {
        self.main.is_some() || self.dim.is_some() || !self.quiet.is_empty()
    }
}

/// Says what the page of a study shows. The role of the person is in the line: only an administrator can start or withdraw.
pub fn shows(language: Language, line: &StudyLine, file: OwnFile, now: i64) -> Shows {
    let situation = line.situation;
    let decide = line.can_decide.then(|| decision(situation, file)).flatten();
    let start = line.can_start.then_some(Action::Start);
    let save = (situation == Situation::Done).then_some(Action::Save);
    let main = decide.or(start).or(save);
    let quiet = [
        (situation == Situation::Proposed).then_some(Action::Decline),
        line.can_stop.then_some(Action::Stop),
        start.filter(|_| main != start),
        line.can_withdraw.then_some(Action::Withdraw),
        save.and(line.sent).map(|_| Action::Record),
    ];
    // An administrator sees the start before enough organizations are ready, and reads what it needs.
    let waits = matches!(situation, Situation::Open | Situation::Approved);
    let dim = (main.is_none() && waits && line.can_withdraw).then_some(Action::Start);
    let (kind, mark) = marker(situation);
    Shows {
        step: step(line),
        kind,
        mark,
        sentence: studies::situation(language, line, now),
        main,
        dim,
        quiet: quiet.into_iter().flatten().collect(),
        first: first(situation),
        rows: rows(situation),
    }
}

/// The next act of a person who can still decide. It depends on the file, because a person approves only numbers that they saw.
fn decision(situation: Situation, file: OwnFile) -> Option<Action> {
    match file {
        OwnFile::Waiting => None,
        OwnFile::Missing if situation == Situation::Declined => Some(Action::Again),
        OwnFile::Missing => Some(Action::Connect),
        OwnFile::Unfinished { questions: 0 } => Some(Action::Look),
        OwnFile::Unfinished { questions } => Some(Action::Answer { questions }),
        OwnFile::Ready => Some(Action::Approve),
    }
}

/// The step of now. A study that ended without a result stays at the step where it ended.
fn step(line: &StudyLine) -> Step {
    match line.situation {
        Situation::Proposed | Situation::Missed | Situation::Declined => Step::Decide,
        Situation::Open | Situation::Approved => Step::Wait,
        Situation::LeftOut | Situation::Elsewhere | Situation::Running => Step::Calculate,
        // A person can stop before the start. The app stops an organization only when the study starts.
        Situation::Stopped {
            reason: Stop::Person,
        } if line.sent.is_none() => Step::Wait,
        Situation::Stopped { .. } => Step::Calculate,
        Situation::Failed {
            reason: Failure::Withdrawn | Failure::NotStarted | Failure::TooFewApprovals,
        } => Step::Wait,
        Situation::Failed { .. } => Step::Calculate,
        Situation::Done | Situation::Finished | Situation::Expired => Step::Result,
    }
}

fn marker(situation: Situation) -> (Kind, Mark) {
    match situation {
        Situation::Proposed => (Kind::NeedsYou, Mark::NeedsDecision),
        Situation::Open | Situation::Approved => (Kind::Waits, Mark::WaitsForOthers),
        Situation::Running => (Kind::Works, Mark::Working),
        Situation::Done | Situation::Finished => (Kind::Done, Mark::HasResult),
        Situation::Declined => (Kind::Ended, Mark::SaidNo),
        Situation::Missed => (Kind::Ended, Mark::NotDecided),
        Situation::LeftOut | Situation::Stopped { .. } => (Kind::Ended, Mark::WithoutYou),
        Situation::Elsewhere => (Kind::Ended, Mark::Elsewhere),
        Situation::Failed { .. } | Situation::Expired => (Kind::Ended, Mark::NoResult),
    }
}

/// The marker of a study in the list, in at most four words. It has the number of now where there is one.
pub fn in_list(language: Language, line: &StudyLine, now: i64) -> (Kind, SharedString) {
    let (kind, mark) = marker(line.situation);
    let text = match line.situation {
        Situation::Proposed => left(language, line.deadline, now),
        Situation::Open | Situation::Approved => line
            .approvals
            .map(|ready| studies::ready_of(language, count(ready), count(line.invited))),
        Situation::Done => Some(studies::result(language).to_owned()),
        // The person has no own organization in the group, so there is no result to open.
        Situation::Finished => Some(studies::delivered(language).to_owned()),
        Situation::Missed
        | Situation::Declined
        | Situation::LeftOut
        | Situation::Elsewhere
        | Situation::Running
        | Situation::Stopped { .. }
        | Situation::Failed { .. }
        | Situation::Expired => None,
    };
    let text = text.unwrap_or_else(|| words::marks(language, mark).to_owned());
    (kind, text.into())
}

fn first(situation: Situation) -> First {
    match situation {
        Situation::Proposed => First::Rows,
        Situation::Open | Situation::Approved => First::Start,
        Situation::Running => First::Work,
        Situation::Stopped { .. } | Situation::Failed { .. } => First::Reason,
        Situation::Done => First::Result,
        Situation::Declined
        | Situation::Missed
        | Situation::LeftOut
        | Situation::Elsewhere
        | Situation::Finished
        | Situation::Expired => First::Sentence,
    }
}

/// A person who decides or waits reads the rows. After the end they are one step deeper.
fn rows(situation: Situation) -> Rows {
    match situation {
        Situation::Proposed
        | Situation::Declined
        | Situation::Open
        | Situation::Approved
        | Situation::Running => Rows::Open,
        Situation::Missed
        | Situation::LeftOut
        | Situation::Elsewhere
        | Situation::Stopped { .. }
        | Situation::Done
        | Situation::Finished
        | Situation::Failed { .. }
        | Situation::Expired => Rows::Folded,
    }
}

#[cfg(test)]
mod tests {
    use guild_app::ProposalId;

    use super::*;
    use crate::texts::Language::En;

    const NOW: i64 = 1_767_000_000;
    const DAY: i64 = 86_400;

    fn line(situation: Situation) -> StudyLine {
        StudyLine {
            id: ProposalId([1; 32]),
            group: [2; 32].into(),
            title: "How full are we?".to_owned(),
            first_period: "2025-01".parse().unwrap(),
            last_period: "2025-06".parse().unwrap(),
            situation,
            deadline: NOW + 3 * DAY,
            invited: 24,
            required: 20,
            approvals: Some(21),
            participants: Some(22),
            work: None,
            sent: None,
            can_decide: false,
            can_stop: false,
            can_start: false,
            can_withdraw: false,
            fault: None,
        }
    }

    /// A study that waits for the decision of a member.
    fn proposed() -> StudyLine {
        StudyLine {
            can_decide: true,
            ..line(Situation::Proposed)
        }
    }

    fn administrator(line: StudyLine) -> StudyLine {
        StudyLine {
            can_start: true,
            can_withdraw: true,
            ..line
        }
    }

    fn of(line: &StudyLine, file: OwnFile) -> Shows {
        shows(En, line, file, NOW)
    }

    /// A state where a person can do nothing: one sentence, and the rows one step deeper.
    fn ended(situation: Situation, step: Step, mark: Mark, first: First) {
        let shows = of(&line(situation), OwnFile::Ready);
        assert_eq!((shows.step, shows.mark, shows.first), (step, mark, first));
        assert_eq!((shows.kind, shows.rows), (Kind::Ended, Rows::Folded));
        assert!(!shows.has_actions());
        assert_eq!((shows.main, shows.quiet), (None, Vec::new()));
    }

    /// The words of the marker of a study in the list.
    fn listed(line: &StudyLine) -> String {
        in_list(En, line, NOW).1.to_string()
    }

    #[test]
    fn the_marker_in_the_list_has_the_number_of_now() {
        assert_eq!(listed(&proposed()), "3 days to decide");
        let soon = |seconds| StudyLine {
            deadline: NOW + seconds,
            ..proposed()
        };
        assert_eq!(listed(&soon(2 * 60 * 60 + 59)), "2 hours to decide");
        assert_eq!(listed(&soon(61)), "1 minute to decide");
        assert_eq!(listed(&line(Situation::Open)), "21 of 24 ready");
        assert_eq!(listed(&line(Situation::Approved)), "21 of 24 ready");
    }

    /// The mistake: "3 days to decide" for a time that passed.
    #[test]
    fn without_a_number_the_marker_has_its_usual_words() {
        for seconds in [59, 0, -5 * DAY] {
            let late = StudyLine {
                deadline: NOW + seconds,
                ..proposed()
            };
            assert_eq!(listed(&late), "Needs your decision");
        }
        let unknown = StudyLine {
            approvals: None,
            ..line(Situation::Open)
        };
        assert_eq!(listed(&unknown), "Waits for the others");
        assert_eq!(
            listed(&line(Situation::Running)),
            "The computers are working"
        );
    }

    #[test]
    fn without_a_file_a_person_connects_one_or_says_no() {
        let shows = of(&proposed(), OwnFile::Missing);
        assert_eq!(shows.main, Some(Action::Connect));
        assert_eq!(shows.quiet, [Action::Decline]);
        assert_eq!((shows.step, shows.first), (Step::Decide, First::Rows));
        assert_eq!(
            (shows.kind, shows.mark),
            (Kind::NeedsYou, Mark::NeedsDecision)
        );
        assert_eq!(shows.rows, Rows::Open);
        assert!(
            shows.sentence.starts_with("Decide by"),
            "{}",
            shows.sentence
        );
    }

    /// The mistake: a person approves numbers that the app could not read yet.
    #[test]
    fn a_file_with_open_questions_cannot_be_approved() {
        let shows = of(&proposed(), OwnFile::Unfinished { questions: 3 });
        assert_eq!(shows.main, Some(Action::Answer { questions: 3 }));
        assert_eq!(shows.quiet, [Action::Decline]);
        assert!(!shows.can(Action::Approve));
        let shows = of(&proposed(), OwnFile::Unfinished { questions: 0 });
        assert_eq!(shows.main, Some(Action::Look));
        assert!(!shows.can(Action::Approve));
    }

    #[test]
    fn a_file_that_is_ready_can_be_approved() {
        let shows = of(&proposed(), OwnFile::Ready);
        assert_eq!(shows.main, Some(Action::Approve));
        assert_eq!(shows.quiet, [Action::Decline]);
        assert_eq!(shows.first, First::Rows);
    }

    #[test]
    fn a_file_that_is_not_here_yet_gives_no_way_to_approve() {
        let shows = of(&proposed(), OwnFile::Waiting);
        assert_eq!(shows.main, None);
        assert_eq!(shows.quiet, [Action::Decline]);
    }

    #[test]
    fn an_administrator_who_decides_can_also_start_and_withdraw() {
        let shows = of(&administrator(proposed()), OwnFile::Ready);
        assert_eq!(shows.main, Some(Action::Approve));
        assert_eq!(
            shows.quiet,
            [Action::Decline, Action::Start, Action::Withdraw]
        );
    }

    #[test]
    fn a_person_who_missed_the_time_reads_one_sentence() {
        ended(
            Situation::Missed,
            Step::Decide,
            Mark::NotDecided,
            First::Sentence,
        );
    }

    #[test]
    fn an_organization_that_was_left_out_reads_one_sentence() {
        ended(
            Situation::LeftOut,
            Step::Calculate,
            Mark::WithoutYou,
            First::Sentence,
        );
    }

    #[test]
    fn a_study_from_another_computer_reads_one_sentence() {
        ended(
            Situation::Elsewhere,
            Step::Calculate,
            Mark::Elsewhere,
            First::Sentence,
        );
    }

    #[test]
    fn a_result_that_expired_reads_one_sentence() {
        ended(
            Situation::Expired,
            Step::Result,
            Mark::NoResult,
            First::Sentence,
        );
    }

    #[test]
    fn a_person_who_said_no_decides_again_while_there_is_time() {
        let again = StudyLine {
            can_decide: true,
            ..line(Situation::Declined)
        };
        let shows = of(&again, OwnFile::Missing);
        assert_eq!(shows.main, Some(Action::Again));
        assert_eq!(shows.quiet, []);
        assert_eq!((shows.first, shows.rows), (First::Sentence, Rows::Open));
        assert_eq!((shows.step, shows.mark), (Step::Decide, Mark::SaidNo));
        // With a file, the way goes on as before the no.
        assert_eq!(of(&again, OwnFile::Ready).main, Some(Action::Approve));
        // After the deadline nothing is left to do.
        let late = of(&line(Situation::Declined), OwnFile::Missing);
        assert_eq!((late.main, late.quiet), (None, Vec::new()));
    }

    #[test]
    fn a_person_who_approved_waits_and_can_stop() {
        let approved = StudyLine {
            can_stop: true,
            ..line(Situation::Approved)
        };
        let shows = of(&approved, OwnFile::Ready);
        assert_eq!((shows.main, &*shows.quiet), (None, &[Action::Stop][..]));
        assert_eq!((shows.step, shows.first), (Step::Wait, First::Start));
        assert_eq!(
            (shows.kind, shows.mark),
            (Kind::Waits, Mark::WaitsForOthers)
        );
        assert_eq!(shows.rows, Rows::Open);
        let shows = of(&administrator(approved), OwnFile::Ready);
        assert_eq!(shows.main, Some(Action::Start));
        assert_eq!(shows.quiet, [Action::Stop, Action::Withdraw]);
    }

    /// The mistake: "Start now" while too few organizations are ready.
    #[test]
    fn an_administrator_starts_only_when_enough_are_ready() {
        let few = StudyLine {
            can_stop: true,
            can_withdraw: true,
            ..line(Situation::Approved)
        };
        let shows = of(&few, OwnFile::Ready);
        assert_eq!((shows.main, shows.dim), (None, Some(Action::Start)));
        assert!(!shows.can(Action::Start));
        assert_eq!(shows.quiet, [Action::Stop, Action::Withdraw]);
    }

    #[test]
    fn an_administrator_without_an_organization_starts_or_withdraws() {
        let shows = of(&administrator(line(Situation::Open)), OwnFile::Missing);
        assert_eq!(shows.main, Some(Action::Start));
        assert_eq!(shows.quiet, [Action::Withdraw]);
        assert_eq!((shows.step, shows.first), (Step::Wait, First::Start));
        assert_eq!(shows.mark, Mark::WaitsForOthers);
    }

    #[test]
    fn a_study_that_runs_says_what_the_computers_do_and_can_stop() {
        let running = StudyLine {
            can_stop: true,
            ..line(Situation::Running)
        };
        let shows = of(&running, OwnFile::Ready);
        assert_eq!((shows.main, &*shows.quiet), (None, &[Action::Stop][..]));
        assert_eq!((shows.step, shows.first), (Step::Calculate, First::Work));
        assert_eq!((shows.kind, shows.mark), (Kind::Works, Mark::Working));
        assert!(
            shows.sentence.contains("keep the app open"),
            "{}",
            shows.sentence
        );
    }

    #[test]
    fn a_study_that_stopped_says_why_at_the_step_where_it_ended() {
        let person = Situation::Stopped {
            reason: Stop::Person,
        };
        ended(person, Step::Wait, Mark::WithoutYou, First::Reason);
        let sent = StudyLine {
            sent: Some(NOW),
            ..line(person)
        };
        assert_eq!(of(&sent, OwnFile::Ready).step, Step::Calculate);
        let app = Situation::Stopped {
            reason: Stop::Combination,
        };
        ended(app, Step::Calculate, Mark::WithoutYou, First::Reason);
    }

    #[test]
    fn a_study_that_failed_says_why_at_the_step_where_it_ended() {
        let before = [
            Failure::Withdrawn,
            Failure::NotStarted,
            Failure::TooFewApprovals,
        ];
        for reason in before {
            let failed = Situation::Failed { reason };
            ended(failed, Step::Wait, Mark::NoResult, First::Reason);
        }
        let after = [
            Failure::TooFewMembers,
            Failure::Refused,
            Failure::NothingVisible,
            Failure::Damaged,
        ];
        for reason in after {
            let failed = Situation::Failed { reason };
            ended(failed, Step::Calculate, Mark::NoResult, First::Reason);
        }
    }

    #[test]
    fn a_study_that_is_done_shows_the_result_first() {
        let done = StudyLine {
            sent: Some(NOW),
            ..line(Situation::Done)
        };
        let shows = of(&done, OwnFile::Ready);
        assert_eq!(shows.main, Some(Action::Save));
        assert_eq!(shows.quiet, [Action::Record]);
        assert_eq!((shows.step, shows.first), (Step::Result, First::Result));
        assert_eq!((shows.kind, shows.mark), (Kind::Done, Mark::HasResult));
        assert_eq!(shows.rows, Rows::Folded);
        // Without a record there is nothing to open.
        assert_eq!(of(&line(Situation::Done), OwnFile::Ready).quiet, []);
    }

    #[test]
    fn an_administrator_reads_that_the_organizations_have_the_result() {
        let shows = of(&line(Situation::Finished), OwnFile::Missing);
        assert_eq!((shows.main, &*shows.quiet), (None, &[][..]));
        assert_eq!((shows.step, shows.first), (Step::Result, First::Sentence));
        assert_eq!((shows.kind, shows.mark), (Kind::Done, Mark::HasResult));
        assert_eq!(shows.rows, Rows::Folded);
    }
}
