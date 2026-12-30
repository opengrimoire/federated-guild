//! Invented groups and studies. All names are made up.

use std::time::{SystemTime, UNIX_EPOCH};

use guild_app::{
    CopyState, Fault, GroupId, GroupView, Invited, NewGroup, Overview, ProposalId, Situation,
    StudyLine, Work,
};
use guild_member::{Membership, Stop};
use guild_protocol::{Attempt, Exchange, Failure, Sum};

use super::Quiet;

const HOUR: i64 = 60 * 60;
const DAY: i64 = 24 * HOUR;

/// The organizations of the first group.
pub const SHOPS: [&str; 21] = [
    "Panadería Marisol",
    "Café El Portal",
    "Artesanías Xóchitl",
    "Librería del Centro",
    "La Casa del Mezcal",
    "Textiles Oaxaqueños",
    "Chocolates Doña Rosa",
    "Joyería Monte Albán",
    "Mercería Lupita",
    "Vinos y Quesos Alameda",
    "Papelería Reforma",
    "Dulces Típicos Santo Domingo",
    "Zapatería El Paso",
    "Flores Jalatlaco",
    "Tienda Agua Clara",
    "Sombreros Tlacolula",
    "Cerámica Barro Negro",
    "Galería Cinco Señores",
    "Ropa Étnica Mitla",
    "Helados La Soledad",
    "Farmacia San Felipe",
];
/// Organizations of the second group.
const OFFICES: usize = 6;
const FIRST_GROUP: u8 = 1;
const SECOND_GROUP: u8 = 2;
const NEW_GROUP: u8 = 3;
/// The first study. The others follow.
const FIRST_STUDY: u8 = 100;
/// The number of a study that runs now.
pub const RUNNING: u8 = 2;
/// The number of a study that the person approved.
pub const APPROVED: u8 = 3;
/// The number of a study of the group that the person administers. It waits for more organizations.
pub const WAITING: u8 = 4;
/// The number of a study with a result.
pub const DONE: u8 = 5;
/// The number of a study that this computer stopped.
pub const STOPPED: u8 = 6;
/// The number of a study that ended without a result.
pub const FAILED: u8 = 7;

/// The identifier of the study with this number.
pub fn study_id(number: u8) -> ProposalId {
    identifier(FIRST_STUDY + number)
}

/// An identifier that ends with this number.
fn identifier<T: From<[u8; 32]>>(number: u8) -> T {
    let mut bytes = [0; 32];
    bytes[31] = number;
    bytes.into()
}

/// What the invitation of the example is for.
pub fn invited() -> Invited {
    Invited {
        group: identifier(NEW_GROUP),
        name: "Hoteles de la costa".to_owned(),
        server: "https://hoteles.example/".to_owned(),
        organization: "Hotel Aurora".to_owned(),
        membership: Membership::Outside,
    }
}

/// The group after the person joined it.
pub fn joined() -> GroupView {
    let Invited {
        group,
        name,
        server,
        ..
    } = invited();
    GroupView {
        id: group,
        name,
        server,
        is_administrator: false,
        membership: Membership::Waiting,
        members: Vec::new(),
        invited: Vec::new(),
        answered: Some(now()),
        fault: None,
    }
}

/// A group that the person just created.
pub fn created(group: NewGroup) -> GroupView {
    let members: Vec<String> = group.organization.into_iter().collect();
    GroupView {
        id: identifier(NEW_GROUP),
        name: group.name,
        server: group.server,
        is_administrator: true,
        membership: if members.is_empty() {
            Membership::Outside
        } else {
            Membership::Member
        },
        members,
        invited: Vec::new(),
        answered: Some(now()),
        fault: None,
    }
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
    })
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

fn groups(now: i64) -> Vec<GroupView> {
    vec![
        GroupView {
            id: identifier(FIRST_GROUP),
            name: "Comercios del centro histórico".to_owned(),
            server: "https://comercios.example/".to_owned(),
            is_administrator: false,
            membership: Membership::Member,
            members: names(&SHOPS),
            invited: Vec::new(),
            answered: Some(now - 20),
            fault: None,
        },
        GroupView {
            id: identifier(SECOND_GROUP),
            name: "Red de oficinas de turismo".to_owned(),
            server: "https://turismo.example/".to_owned(),
            is_administrator: true,
            membership: Membership::Outside,
            members: names(&SHOPS[..OFFICES]),
            invited: names(&["Hotel Aurora", "Posada San Pablo"]),
            answered: Some(now - 20),
            fault: None,
        },
    ]
}

/// A study of the first group that nobody can change.
fn study(number: u8, title: &str, situation: Situation, now: i64) -> StudyLine {
    let period = |text: &str| text.parse().expect("a correct period");
    StudyLine {
        id: study_id(number),
        group: identifier::<GroupId>(FIRST_GROUP),
        title: title.to_owned(),
        first_period: period("2025-01"),
        last_period: period("2025-12"),
        situation,
        deadline: now + 3 * DAY + 60,
        invited: u32::try_from(SHOPS.len()).expect("few organizations"),
        required: 20,
        approvals: None,
        participants: None,
        work: None,
        sent: None,
        can_decide: false,
        can_stop: false,
        can_start: false,
        can_withdraw: false,
        fault: None,
    }
}

fn studies(now: i64) -> Vec<StudyLine> {
    let study = |number, title, situation| study(number, title, situation, now);
    vec![
        StudyLine {
            approvals: Some(17),
            can_decide: true,
            ..study(
                1,
                "¿Cuánto gasta en promedio cada cliente, por mes y tipo de tienda?",
                Situation::Proposed,
            )
        },
        StudyLine {
            participants: Some(21),
            work: Some(Work {
                sum: Sum::Values,
                attempt: Attempt::First,
                exchange: Exchange::Confirm,
                end: now + 11 * HOUR + 60,
            }),
            sent: Some(now - 50),
            can_stop: true,
            ..study(2, "Ventas por hora de apertura", Situation::Running)
        },
        StudyLine {
            approvals: Some(12),
            can_stop: true,
            ..study(3, "Rotación del personal en 2025", Situation::Approved)
        },
        StudyLine {
            group: identifier(SECOND_GROUP),
            approvals: Some(4),
            invited: u32::try_from(OFFICES).expect("few organizations"),
            required: 5,
            can_withdraw: true,
            ..study(4, "Visitantes por origen", Situation::Open)
        },
        StudyLine {
            participants: Some(21),
            sent: Some(now - 12 * DAY),
            ..study(DONE, "Ventas mensuales de 2025", Situation::Done)
        },
        study(
            6,
            "Ventas mensuales sin temporada alta",
            Situation::Stopped {
                reason: Stop::OtherDivision,
            },
        ),
        study(
            7,
            "Costo de la renta por metro cuadrado",
            Situation::Failed {
                reason: Failure::TooFewApprovals,
            },
        ),
        StudyLine {
            deadline: now - 40 * DAY,
            ..study(8, "Horas de trabajo por semana", Situation::Missed)
        },
    ]
}

/// A copy of this moment.
pub fn copied() -> CopyState {
    CopyState {
        made: Some(now()),
        studies_after: 0,
    }
}

/// Two groups, studies in many situations and an old copy.
pub fn usual() -> Overview {
    let now = now();
    Overview {
        groups: groups(now),
        studies: studies(now),
        copy: CopyState {
            made: Some(now - 20 * DAY),
            studies_after: 1,
        },
        fault: None,
    }
}

/// The same groups before their first study. The copy is of this moment.
pub fn quiet(who: Quiet) -> Overview {
    let mut groups = groups(now());
    match who {
        Quiet::Ready => {}
        Quiet::Few => {
            groups.retain(|group| group.is_administrator);
            for group in &mut groups {
                group.members.truncate(1);
                group.invited.clear();
            }
        }
        Quiet::Member => groups.retain(|group| !group.is_administrator),
        Quiet::Waiting => {
            groups.retain(|group| !group.is_administrator);
            for group in &mut groups {
                group.membership = Membership::Waiting;
            }
        }
    }
    Overview {
        groups,
        studies: Vec::new(),
        copy: copied(),
        fault: None,
    }
}

/// The same, but the first server has not answered for hours.
pub fn offline() -> Overview {
    let mut overview = usual();
    let first = &mut overview.groups[0];
    first.answered = Some(now() - 5 * HOUR);
    first.fault = Some(Fault::Unreachable);
    overview
}

impl super::Example {
    /// The study that waits for the decision of the organization.
    pub fn undecided() -> ProposalId {
        identifier(FIRST_STUDY + 1)
    }
}

/// A study that this computer just proposed, after the ones that are there.
pub fn proposed(studies: usize, decision_days: u32) -> StudyLine {
    let number = u8::try_from(studies).unwrap_or(u8::MAX - FIRST_STUDY - 1) + 1;
    let now = now();
    StudyLine {
        deadline: now + i64::from(decision_days) * DAY,
        ..study(number, "", Situation::Open, now)
    }
}
