//! Examples of every answer. The tests of the interface read the same file.

use std::path::PathBuf;

use guild_member::{Membership, Stop};
use guild_protocol::{Failure, GroupId, ProposalId};
use guild_secagg::system_random;
use serde_json::{Value, json};

use crate::*;

/// The examples, next to the types of the interface.
const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../apps/client/src/lib/backend/contract.json"
);
/// With this variable, the test writes the file and does not compare it.
const UPDATE: &str = "GUILD_UPDATE_CONTRACT";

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

fn faults() -> Vec<Fault> {
    let simple = every!(
        Fault: AlreadyOpen, Folder, Keyring, KeyMissing, WrongKey, Storage, NotACopy, CopyFile, Unreachable, Untrusted, Setup, BadAnswer, Refused, UnknownToServer, UnknownInvitation, Changed, Busy, ServerFull, ServerFault, DamagedInvitation, BadAddress, BadName, TooRecent, Future, UnfitStudy, UnfitData, Unknown, NotAdministrator, FullGroup;
        Fault::TooFew { .. }, Fault::ChangedSources { .. }, Fault::UnsafeGroup { .. }
    );
    let too_few = Fault::TooFew {
        found: 14,
        required: 20,
    };
    simple
        .into_iter()
        .chain([too_few])
        .chain(stops().map(|reason| Fault::ChangedSources { reason }))
        .chain(stops().map(|reason| Fault::UnsafeGroup { reason }))
        .collect()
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

fn overview() -> Overview {
    let group = GroupId([7; 32]);
    let line = |(index, situation): (usize, Situation)| StudyLine {
        id: ProposalId([u8::try_from(index).unwrap(); 32]),
        group,
        title: "Average spend per visit".to_owned(),
        situation,
        deadline: 1_798_675_200,
        invited: 24,
        required: 20,
        approvals: (situation == Situation::Proposed).then_some(17),
        participants: (situation == Situation::Running).then_some(22),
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
        fault: None,
    }
}

fn examples() -> Value {
    let broken = Overview {
        fault: Some(Fault::Storage),
        ..Overview::default()
    };
    let chosen = Preferences {
        language: Some(Language::Es),
        theme: Theme::Dark,
    };
    let about = |key| About {
        version: "0.1.0".to_owned(),
        folder: "/home/ana/.local/share/guild".to_owned(),
        key,
    };
    json!({
        "overview": [overview(), broken],
        "preferences": [Preferences::default(), chosen],
        "about": [about(KeyPlace::Keyring), about(KeyPlace::File)],
        "fault": faults(),
    })
}

#[test]
fn the_interface_has_an_example_of_every_answer() {
    let written = examples();
    if std::env::var_os(UPDATE).is_some() {
        let text = serde_json::to_string_pretty(&written).unwrap();
        std::fs::write(FILE, format!("{text}\n")).unwrap();
    }
    // The formatter of the interface can break the lines in another way.
    let stored: Value = serde_json::from_str(&std::fs::read_to_string(FILE).unwrap()).unwrap();
    assert!(
        stored == written,
        "the answers changed: run this test with {UPDATE}=1, and then the tests of the interface"
    );
}

#[test]
fn a_choice_of_the_interface_has_one_known_name() {
    let read = |value| serde_json::from_value::<Setting>(value);
    let theme = read(json!({ "name": "theme", "value": "dark" })).unwrap();
    assert_eq!(theme, Setting::Theme(Theme::Dark));
    let language = read(json!({ "name": "language", "value": "es" })).unwrap();
    assert_eq!(language, Setting::Language(Language::Es));
    assert!(read(json!({ "name": "theme", "value": "pink" })).is_err());
    assert!(read(json!({ "name": "server", "value": "dark" })).is_err());
}
