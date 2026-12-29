//! Helpers for the tests of this crate: a folder that disappears, and an overview with a study in every situation.

use std::path::PathBuf;

use guild_member::{Membership, Stop};
use guild_protocol::{Failure, GroupId, ProposalId};
use guild_secagg::system_random;

use crate::*;

/// A folder that disappears after the test.
pub(crate) struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        let mut bytes = [0; 16];
        rand_core::Rng::fill_bytes(&mut system_random(), &mut bytes);
        let name = format!("guild-app-{}", guild_protocol::hex::encode(bytes));
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Lists the variants without a value. A new variant does not compile until it is here, or until its pattern is after the semicolon.
macro_rules! every {
    ($type:ident: $($name:ident),+ $(; $($other:pat),+)?) => {{
        const _: fn($type) = |value| match value {
            $($type::$name => {})+
            $($($other => {})+)?
        };
        [$($type::$name),+]
    }};
}

fn stops() -> impl Iterator<Item = Stop> {
    every!(Stop: Person, FewMembersDiffer, Combination, OtherDivision, OtherNumbers, MissingRecord, Contradiction)
        .into_iter()
}

fn failures() -> impl Iterator<Item = Failure> {
    every!(Failure: Withdrawn, NotStarted, TooFewApprovals, TooFewMembers, Refused, NothingVisible, Damaged)
        .into_iter()
}

fn situations() -> Vec<Situation> {
    let simple = every!(
        Situation: Open, Proposed, Missed, Declined, Approved, LeftOut, Elsewhere, Running, Done, Finished, Expired;
        Situation::Stopped { .. }, Situation::Failed { .. }
    );
    simple
        .into_iter()
        .chain(stops().map(|reason| Situation::Stopped { reason }))
        .chain(failures().map(|reason| Situation::Failed { reason }))
        .collect()
}

/// A study that runs now.
pub(crate) fn running_line() -> StudyLine {
    let lines = overview().studies.into_iter();
    let mut running = lines.filter(|line| line.situation == Situation::Running);
    running.next().unwrap()
}

pub(crate) fn overview() -> Overview {
    let group = GroupId([7; 32]);
    let line = |(index, situation): (usize, Situation)| StudyLine {
        id: ProposalId([u8::try_from(index).unwrap(); 32]),
        group,
        title: "Average spend per visit".to_owned(),
        first_period: "2025-01".parse().unwrap(),
        last_period: "2025-03".parse().unwrap(),
        situation,
        deadline: 1_798_675_200,
        invited: 24,
        required: 20,
        approvals: (situation == Situation::Proposed).then_some(17),
        participants: (situation == Situation::Running).then_some(22),
        work: None,
        sent: (situation == Situation::Running).then_some(1_798_675_400),
        can_decide: situation == Situation::Proposed,
        can_stop: situation == Situation::Running,
        can_start: false,
        can_withdraw: false,
        fault: (situation == Situation::Running).then_some(Fault::Unreachable),
    };
    let places = [Membership::Outside, Membership::Waiting, Membership::Member];
    Overview {
        groups: places
            .map(|membership| GroupView {
                id: group,
                name: "Shops of the old town".to_owned(),
                server: "https://guild.example/".to_owned(),
                is_administrator: membership == Membership::Outside,
                membership,
                members: vec!["Marisol Bakery".to_owned()],
                invited: vec!["Hotel Aurora".to_owned()],
                answered: (membership != Membership::Waiting).then_some(1_798_200_000),
                fault: (membership == Membership::Waiting).then_some(Fault::Untrusted),
            })
            .into(),
        studies: situations().into_iter().enumerate().map(line).collect(),
        copy: CopyState {
            made: Some(1_798_100_000),
            studies_after: 2,
        },
        fault: None,
    }
}
