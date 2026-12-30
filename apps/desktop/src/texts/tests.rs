use gpui::SharedString;
use guild_app::{
    ColumnView, Exposure, Fault, Flaw, ProposalId, Situation, StudyLine, Template, Work,
};
use guild_data::{ColumnRef, Days, Example, Finding, OtherFormat, ReadError, Rows};
use guild_member::Stop;
use guild_protocol::{Attempt, Exchange, Failure, Sum};
use guild_study::{Analysis, Combine, Field, RowUnit, Rules, Study};
use jiff::civil::date;

use super::*;
use Language::{En, Es};

const NOW: i64 = 1_798_758_000;
const HOUR: i64 = 60 * 60;
const DAY: i64 = 24 * HOUR;

const STOPS: [Stop; 7] = [
    Stop::Person,
    Stop::FewMembersDiffer,
    Stop::Combination,
    Stop::OtherDivision,
    Stop::OtherNumbers,
    Stop::MissingRecord,
    Stop::Contradiction,
];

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

fn running() -> StudyLine {
    StudyLine {
        work: Some(Work {
            sum: Sum::Values,
            attempt: Attempt::Second,
            exchange: Exchange::Share,
            end: NOW + 11 * HOUR + 5,
        }),
        can_stop: true,
        ..line(Situation::Running)
    }
}

/// The words of some details with a space between them.
fn joined(lines: &[SharedString]) -> String {
    lines.join(" ")
}

/// A sentence starts with a capital letter, a digit or the sign of a question.
fn is_sentence(text: &str) -> bool {
    text.starts_with(|letter: char| {
        letter.is_uppercase() || letter.is_ascii_digit() || letter == '¿'
    })
}

/// Whether what happened, what to do and the cause are sentences, and no two of them say the same.
fn has_its_parts(said: &faults::Said) -> bool {
    let to_do = said.to_do.as_deref();
    let cause = said.cause.as_ref().map(Detail::words);
    let parts: Vec<&str> = [Some(&*said.happened), to_do, cause]
        .into_iter()
        .flatten()
        .collect();
    let is_new = |(index, part): (usize, &&str)| !parts[..index].contains(part);
    parts.iter().all(|part| is_sentence(part)) && parts.iter().enumerate().all(is_new)
}

#[test]
fn the_first_known_language_of_the_system_wins() {
    let system = |locales: &[&str]| first_known(locales.iter().map(|&locale| locale.to_owned()));
    assert_eq!(system(&["fr-FR", "es-AR", "en-US"]), Es);
    assert_eq!(system(&["es"]), Es);
    assert_eq!(system(&["en_US.UTF-8", "es-MX"]), En);
    assert_eq!(system(&["de"]), En);
    assert_eq!(system(&[]), En);
}

/// The faults that have no other value inside.
const PLAIN_FAULTS: [Fault; 34] = [
    Fault::Broken,
    Fault::AlreadyOpen,
    Fault::Folder,
    Fault::Keyring,
    Fault::KeyMissing,
    Fault::WrongKey,
    Fault::Storage,
    Fault::DamagedData,
    Fault::OtherVersion,
    Fault::NotACopy,
    Fault::WrongCopyKey,
    Fault::HasGroups,
    Fault::FileAccess,
    Fault::UnknownAnalysis,
    Fault::Unreachable,
    Fault::Untrusted,
    Fault::Setup,
    Fault::BadAnswer,
    Fault::Refused,
    Fault::UnknownToServer,
    Fault::UnknownInvitation,
    Fault::Changed,
    Fault::Busy,
    Fault::ServerFull,
    Fault::ServerFault,
    Fault::DamagedInvitation,
    Fault::BadAddress,
    Fault::BadName,
    Fault::TooRecent,
    Fault::Future,
    Fault::UnfitStudy,
    Fault::UnfitData,
    Fault::Unknown,
    Fault::NotAdministrator,
];

/// Whether a fault says what to do, and whether it gives a cause. A new fault does not compile until it has its answer here.
fn parts_of(fault: &Fault) -> (bool, bool) {
    match fault {
        Fault::AlreadyOpen | Fault::Keyring | Fault::KeyMissing | Fault::WrongKey => (true, true),
        Fault::ChangedSources { reason } | Fault::UnsafeGroup { reason } => {
            let has_more = matches!(
                reason,
                Stop::FewMembersDiffer | Stop::OtherDivision | Stop::MissingRecord
            );
            (true, has_more)
        }
        Fault::BadAnswer | Fault::TooRecent => (false, true),
        Fault::Broken
        | Fault::Folder
        | Fault::Storage
        | Fault::DamagedData
        | Fault::OtherVersion
        | Fault::WrongCopyKey
        | Fault::FileAccess
        | Fault::Unreachable
        | Fault::Untrusted
        | Fault::Setup
        | Fault::Refused
        | Fault::UnknownToServer
        | Fault::UnknownInvitation
        | Fault::Changed
        | Fault::Busy
        | Fault::ServerFull
        | Fault::ServerFault
        | Fault::DamagedInvitation
        | Fault::BadAddress
        | Fault::BadName => (true, false),
        Fault::File { reason } => {
            let is_whole = matches!(reason, ReadError::NotATable | ReadError::Empty);
            (!is_whole, false)
        }
        Fault::NotACopy
        | Fault::HasGroups
        | Fault::UnknownAnalysis
        | Fault::Future
        | Fault::UnfitStudy
        | Fault::UnfitData
        | Fault::Unknown
        | Fault::NotAdministrator
        | Fault::FullGroup
        | Fault::TooFew { .. } => (false, false),
    }
}

/// The mistake: a fault without its way out, or with a cause that only one language has.
#[test]
fn every_fault_has_a_sentence_in_both_languages() {
    let files = [
        ReadError::TooLarge,
        ReadError::NotATable,
        ReadError::Locked,
        ReadError::Damaged,
        ReadError::WrongEncoding,
        ReadError::OpenQuote { line: 1200 },
        ReadError::Empty,
    ]
    .into_iter()
    .chain(
        [
            OtherFormat::BinaryExcel,
            OtherFormat::OpenDocument,
            OtherFormat::WebPage,
            OtherFormat::Pdf,
        ]
        .map(|format| ReadError::Unsupported { format }),
    )
    .map(|reason| Fault::File { reason });
    let stops = STOPS.into_iter().flat_map(|reason| {
        [
            Fault::ChangedSources { reason },
            Fault::UnsafeGroup { reason },
        ]
    });
    let too_few = Fault::TooFew {
        found: 3,
        required: 20,
    };
    let others = PLAIN_FAULTS.into_iter().chain([Fault::FullGroup, too_few]);
    for fault in files.chain(stops).chain(others) {
        for language in [En, Es] {
            let said = faults::fault(language, &fault);
            assert!(has_its_parts(&said), "{fault:?}");
            assert_eq!(
                (said.to_do.is_some(), said.cause.is_some()),
                parts_of(&fault),
                "{fault:?}"
            );
            assert!(
                has_its_parts(&faults::trouble(language, &fault)),
                "{fault:?}"
            );
        }
    }
    let quote = Fault::File {
        reason: ReadError::OpenQuote { line: 1200 },
    };
    assert!(faults::fault(Es, &quote).lines().contains("línea 1,200"));
}

#[test]
fn a_name_that_is_too_long_shows_the_limit_of_the_core() {
    let limit = guild_protocol::limits::NAME.to_string();
    assert!(faults::fault(En, &Fault::BadName).lines().contains(&limit));
    assert!(faults::fault(Es, &Fault::BadName).lines().contains(&limit));
}

#[test]
fn a_problem_that_ends_alone_asks_for_nothing() {
    for passing in [Fault::Unreachable, Fault::Busy] {
        assert!(faults::is_passing(&passing));
        assert!(
            faults::trouble(En, &passing)
                .lines()
                .ends_with("The app keeps trying.")
        );
        assert!(!faults::fault(En, &passing).lines().contains("keeps trying"));
    }
    assert!(!faults::is_passing(&Fault::Untrusted));
}

#[test]
fn every_state_of_a_study_has_a_sentence() {
    let states = [
        Situation::Open,
        Situation::Proposed,
        Situation::Missed,
        Situation::Declined,
        Situation::Approved,
        Situation::LeftOut,
        Situation::Elsewhere,
        Situation::Running,
        Situation::Done,
        Situation::Finished,
        Situation::Expired,
    ]
    .into_iter()
    .chain(STOPS.map(|reason| Situation::Stopped { reason }))
    .chain(
        [
            Failure::Withdrawn,
            Failure::NotStarted,
            Failure::TooFewApprovals,
            Failure::TooFewMembers,
            Failure::Refused,
            Failure::NothingVisible,
            Failure::Damaged,
        ]
        .map(|reason| Situation::Failed { reason }),
    );
    for state in states {
        for language in [En, Es] {
            let study = line(state);
            let unknown = StudyLine {
                approvals: None,
                participants: None,
                ..study.clone()
            };
            assert!(is_sentence(&studies::situation(language, &study, NOW)));
            assert!(is_sentence(&studies::situation(language, &unknown, NOW)));
            assert!(studies::reason(language, state).is_none_or(is_sentence));
        }
    }
    let proposed = studies::situation(En, &line(Situation::Proposed), NOW);
    assert!(proposed.starts_with("Decide by "));
    assert!(proposed.ends_with(" (in 3 days)"));
}

#[test]
fn a_person_who_waits_knows_what_happens_next() {
    let approved = line(Situation::Approved);
    let next = |study: &StudyLine, now| joined(&studies::next(En, study, now));
    assert!(next(&approved, NOW).contains("20 or more"));

    let all = StudyLine {
        required: 24,
        ..approved.clone()
    };
    assert!(next(&all, NOW).contains("If one is missing"));

    let ready = StudyLine {
        approvals: Some(24),
        ..approved.clone()
    };
    assert_eq!(next(&ready, NOW), studies::all_ready(En));
    assert_eq!(next(&approved, approved.deadline), studies::late(En));
    assert_eq!(next(&line(Situation::Done), NOW), "");
}

#[test]
fn an_old_answer_of_the_server_does_not_promise_time_that_is_gone() {
    let next = |now| {
        let mut said = studies::next(En, &running(), now);
        said.extend(studies::more(En, &running(), now).map(|more| more.words().to_owned().into()));
        joined(&said)
    };
    assert!(studies::next(En, &running(), NOW).len() <= 2);
    assert!(next(NOW).contains("in 11 hours"));
    assert!(next(NOW).contains(studies::working_again(En)));
    let late = next(NOW + DAY);
    assert!(!late.contains("come back"));
    assert!(late.contains(studies::background(En)));
    // Before the first news of the work there is no mark, so the line itself says it.
    let quiet = StudyLine {
        work: None,
        ..running()
    };
    assert_eq!(
        studies::next(En, &quiet, NOW),
        [studies::background(En)],
        "the help has no line to stand beside"
    );
    assert_eq!(studies::more(En, &quiet, NOW), None);
}

/// The mistake: a line that says that organizations take part when they were only asked.
#[test]
fn before_the_start_nobody_takes_part() {
    for language in [En, Es] {
        let asked = study::asked_people_line(language, 21, "Hotels");
        assert!(asked.contains(["asked", "invitadas"][usize::from(language == Es)]));
        assert_ne!(asked, study::people_line(language, 21, "Hotels"));
    }
}

fn study() -> Study {
    Study {
        format: 1,
        title: "How full are we?".to_owned(),
        purpose: "To compare".to_owned(),
        row: RowUnit::Day,
        first_period: "2025-01".parse().unwrap(),
        last_period: "2025-06".parse().unwrap(),
        fields: vec![Field {
            id: "occupancy".to_owned(),
            label: "Occupancy".to_owned(),
            meaning: "Rooms used".to_owned(),
            unit: "%".to_owned(),
            decimals: 2,
            min: 0,
            max: 10_000,
            combine: Combine::Mean,
            commercial: false,
        }],
        segments: Vec::new(),
        analysis: Analysis::Benchmark {
            measures: Vec::new(),
        },
        rules: Rules {
            min_organizations: 5,
            min_rows: 10,
            min_group: 20,
            max_rows: 100_000,
        },
    }
}

#[test]
fn a_finding_shows_an_example_of_the_file() {
    let study = study();
    let column = |name: Option<&str>, number| ColumnRef {
        name: name.map(str::to_owned),
        number,
    };
    let columns = [column(Some("Total"), 2), column(Some("Total"), 5)].map(|column| ColumnView {
        column,
        examples: Vec::new(),
    });
    let say = |language, finding| findings::finding(language, &finding, &study, &columns);
    let example = |line, text: &str| Example {
        line,
        text: text.to_owned(),
    };
    let rows = |first| Rows {
        count: 3,
        of: 1200,
        first,
    };

    assert_eq!(
        say(
            En,
            Finding::ShortRows {
                rows: rows(example(1041, "x"))
            }
        ),
        "Rows that end before the last column: 3 of 1,200, for example line 1,041 (“x”)."
    );
    assert!(
        say(
            Es,
            Finding::WithoutDate {
                rows: rows(example(7, ""))
            }
        )
        .contains("3 de 1,200, por ejemplo la línea 7.")
    );
    let missing = |column| Finding::MissingColumn { column };
    assert!(say(En, missing(column(Some("Total"), 5))).contains("“Total (5)”"));
    assert!(say(En, missing(column(Some("Date"), 1))).contains("“Date”"));
    assert!(say(Es, missing(column(None, 3))).contains("“Columna 3”"));

    let outside = say(
        En,
        Finding::OutOfBounds {
            field: "occupancy".to_owned(),
            count: 2,
            of: 90,
            smallest: "0.50".to_owned(),
            largest: "1200".to_owned(),
        },
    );
    assert!(
        outside
            .contains("the study accepts from 0.00 to 100.00%, and yours go from 0.50 to 1,200.")
    );
    let days = Days {
        first: date(2024, 1, 1),
        last: date(2024, 2, 29),
    };
    assert!(
        say(Es, Finding::NoRows { days: Some(days) })
            .contains("de 1 de enero de 2024 a 29 de febrero de 2024")
    );
    let empty = ["2025-02", "2025-03"].map(|period| period.parse().unwrap());
    assert_eq!(
        say(
            Es,
            Finding::EmptyPeriods {
                periods: empty.to_vec()
            }
        ),
        "No hay filas para febrero de 2025 y marzo de 2025."
    );
}

#[test]
fn the_question_about_two_marks_comes_only_when_a_person_can_answer_it() {
    let choose = |one: &str, other: &str| {
        let [one, other] = [one, other].map(|text| Example {
            line: 2,
            text: text.to_owned(),
        });
        findings::can_choose_mark(&one, &other)
    };
    assert!(choose("1.234", "$ 12,500 MXN"));
    assert!(!choose("1.23", "12,500"));
    assert!(!choose("1.234", "1,234,567"));
    assert!(!choose("1234.500", "1,234"));
}

#[test]
fn every_problem_of_a_draft_has_a_sentence() {
    let flaws = [
        Flaw::Text,
        Flaw::Duplicate,
        Flaw::Count { min: 1, max: 3 },
        Flaw::Order,
        Flaw::Bounds,
        Flaw::Range { min: 1, max: 1000 },
        Flaw::Future,
        Flaw::TooRecent,
        Flaw::TooLarge,
        Flaw::Other,
    ];
    for flaw in flaws
        .into_iter()
        .chain(STOPS.map(|reason| Flaw::Unsafe { reason }))
    {
        assert!(has_its_parts(&propose::flaw(En, flaw)), "{flaw:?}");
        assert!(has_its_parts(&propose::flaw(Es, flaw)), "{flaw:?}");
    }
    let range = Flaw::Range { min: 1, max: 1000 };
    assert_eq!(
        &*propose::flaw(Es, range).lines(),
        "Escribe un número de 1 a 1,000."
    );
    assert_eq!(
        propose::each_month(En, 1),
        "This for each month, option and number: 1 part."
    );
    assert!(propose::each_month(Es, 1200).ends_with("1,200 partes."));
}

#[test]
fn only_another_number_starts_without_texts() {
    let templates = [
        Template::Income,
        Template::Spend,
        Template::Occupancy,
        Template::Days,
    ];
    for template in templates {
        for language in [En, Es] {
            assert!(propose::start(language, template).is_some());
        }
    }
    assert!(propose::start(En, Template::Own).is_none());
}

/// The sentences of the approval page never say less than `docs/privacy.md`.
#[test]
fn the_approval_page_says_what_the_server_knows_and_what_a_liar_can_do() {
    let said = [
        (study::server_sees(En).to_owned(), "public keys"),
        (study::server_sees(Es).to_owned(), "claves públicas"),
        (
            study::server_sees(En).to_owned(),
            "except in the cases below",
        ),
        (
            study::server_sees(Es).to_owned(),
            "salvo en los casos de abajo",
        ),
        (study::members_see(En, "rows"), "except in the cases below"),
        (study::except_line(En).into(), "except in the cases below"),
        (study::except_line(Es).into(), "salvo en los casos de abajo"),
        (
            study::members_see(Es, "filas"),
            "salvo en los casos de abajo",
        ),
        (
            study::counts(En).to_owned(),
            "The server can end your connection",
        ),
        (
            study::counts(Es).to_owned(),
            "El servidor puede cortar tu conexión",
        ),
        (study::false_count(En).to_owned(), "only real one"),
        (study::false_count(Es).to_owned(), "única real"),
        (
            groups::why(En).into(),
            "Of your file, only protected numbers leave",
        ),
        (
            groups::why(Es).into(),
            "De tu archivo solo salen números protegidos",
        ),
    ];
    for (text, part) in said {
        assert!(text.contains(part), "{text}");
    }
}

#[test]
fn each_exposure_uses_the_unit_of_the_study() {
    let say = |language, exposure| study::exposure(language, exposure, RowUnit::Day);
    assert!(say(En, Exposure::Rows).contains("how many days"));
    assert!(say(Es, Exposure::LargeMember).contains("(días)"));
    for exposure in [
        Exposure::OthersTogether,
        Exposure::Participation,
        Exposure::Counts,
        Exposure::MemberList,
        Exposure::FewAverages,
        Exposure::FalseCount,
        Exposure::Helpers,
    ] {
        assert!(is_sentence(&say(En, exposure)) && is_sentence(&say(Es, exposure)));
    }
}

/// The longest value that a text realistically gets for each name in braces, in English and in Spanish. A count has five digits, and a name is the name of an organization. A name with the name of a text before it is the value in that text only.
const LONGEST: &[(&str, &str, &str)] = &[
    ("day_of.day", "30", "30"),
    (
        "asked_line.fields",
        "Gasto por cliente and Clientes",
        "Gasto por cliente y Clientes",
    ),
    (
        "asked_line.times",
        "Each quarter from September 2026 to September 2026",
        "Cada trimestre de septiembre de 2026 a septiembre de 2026",
    ),
    (
        "people_line.group",
        "Comercios del centro histórico",
        "Comercios del centro histórico",
    ),
    ("file_line.file", "ventas por día.csv", "ventas por día.csv"),
    ("file_open.file", "ventas por día.csv", "ventas por día.csv"),
    (
        "file_open.answers",
        "The app needs 12,345 answers about your file",
        "La aplicación necesita 12,345 respuestas sobre tu archivo",
    ),
    ("near_day_of.day", "30", "30"),
    ("step_of.count", "9", "9"),
    ("missing_in.step", "Columns", "Columnas"),
    ("problems_in.step", "Question", "Plantilla"),
    ("large_member_line.unit", "weeks", "semanas"),
    ("members_line.unit", "weeks", "semanas"),
    ("rows.unit", "weeks", "semanas"),
    ("numbers", "12,345", "12,345"),
    ("at", "4", "4"),
    (
        "column",
        "Hotel Posada del Carmen",
        "Hotel Posada del Carmen",
    ),
    ("comma", "1,5", "1,5"),
    ("count", "12,345", "12,345"),
    ("day", "September 30, 2026", "30 de septiembre de 2026"),
    (
        "days",
        "from September 1, 2026 to September 30, 2026",
        "del 1 de septiembre de 2026 al 30 de septiembre de 2026",
    ),
    ("distance", "in 23 hours", "dentro de 23 horas"),
    (
        "example",
        "Hotel Posada del Carmen",
        "Hotel Posada del Carmen",
    ),
    (
        "expected",
        "Hotel Posada del Carmen",
        "Hotel Posada del Carmen",
    ),
    ("factor", "1,000", "1,000"),
    ("first", "September 2026", "septiembre de 2026"),
    ("found", "12,345", "12,345"),
    (
        "group",
        "Hotel Posada del Carmen",
        "Hotel Posada del Carmen",
    ),
    ("high", "12,345.6", "12,345.6"),
    ("invited", "12,345", "12,345"),
    ("largest", "1,234,567", "1,234,567"),
    ("last", "September 2026", "septiembre de 2026"),
    ("least", "12,345", "12,345"),
    ("limits", "from 0 to 1,000,000", "de 0 a 1,000,000"),
    ("line", "12,345", "12,345"),
    ("longest", "12,345", "12,345"),
    ("low", "12,345.6", "12,345.6"),
    ("max", "1,000,000", "1,000,000"),
    ("small.members", "19", "19"),
    ("members", "12,345", "12,345"),
    ("min", "1,000,000", "1,000,000"),
    (
        "moment",
        "September 30, 2026 at 10:45",
        "30 de septiembre de 2026 a las 10:45",
    ),
    ("month", "September", "septiembre"),
    ("most", "12,345", "12,345"),
    ("name", "Hotel Posada del Carmen", "Hotel Posada del Carmen"),
    ("number", "12,345", "12,345"),
    ("of", "12,345", "12,345"),
    ("one", "September 2026", "septiembre de 2026"),
    (
        "option",
        "Hotel Posada del Carmen",
        "Hotel Posada del Carmen",
    ),
    (
        "organization",
        "Hotel Posada del Carmen",
        "Hotel Posada del Carmen",
    ),
    ("organizations", "12,345", "12,345"),
    ("other", "September 2026", "septiembre de 2026"),
    (
        "over",
        "Averages of the 12,345 quarters with both numbers",
        "Promedios de los 12,345 trimestres con ambos números",
    ),
    ("own", "from 0 to 1,234,567", "de 0 a 1,234,567"),
    ("percent", "100", "100"),
    ("period", "September 2026", "septiembre de 2026"),
    (
        "periods",
        "September 2026 and November 2026",
        "septiembre de 2026 y noviembre de 2026",
    ),
    ("point", "1.5", "1.5"),
    (
        "problem",
        "Hotel Posada del Carmen",
        "Hotel Posada del Carmen",
    ),
    ("quarter", "4", "4"),
    ("ready", "12,345", "12,345"),
    ("required", "12,345", "12,345"),
    ("rows", "12,345", "12,345"),
    (
        "sheets",
        "Hotel Posada del Carmen",
        "Hotel Posada del Carmen",
    ),
    ("some", "12,345", "12,345"),
    ("text", "Hotel Posada del Carmen", "Hotel Posada del Carmen"),
    ("time", "10:45", "10:45"),
    (
        "title",
        "Hotel Posada del Carmen",
        "Hotel Posada del Carmen",
    ),
    ("unit", "thousands of pesos", "miles de pesos"),
    ("units", "thousands of pesos", "miles de pesos"),
    ("used", "Hotel Posada del Carmen", "Hotel Posada del Carmen"),
    ("value", "12,345.6", "12,345.6"),
    ("what", "Hotel Posada del Carmen", "Hotel Posada del Carmen"),
    ("year", "2026", "2026"),
];

/// The words of a text of a catalog with the longest realistic value in each place of a value.
fn filled(of: &str, words: &str, language: Language) -> String {
    let mut text = String::new();
    let mut rest = words;
    while let Some(start) = rest.find('{') {
        let end = rest[start..].find('}').expect("a value has an end") + start;
        let name = &rest[start + 1..end];
        let in_text = format!("{of}.{name}");
        let (_, english, spanish) = LONGEST
            .iter()
            .find(|(known, _, _)| *known == in_text)
            .or_else(|| LONGEST.iter().find(|(known, _, _)| *known == name))
            .unwrap_or_else(|| panic!("the value {name} has no longest realistic value"));
        text.push_str(&rest[..start]);
        text.push_str(match language {
            En => english,
            Es => spanish,
        });
        rest = &rest[end + 1..];
    }
    text + rest
}

/// How many sentences a paragraph has. A sentence ends with a period, a question mark or an exclamation mark before a space, a closing mark or the end.
fn sentences(paragraph: &str) -> usize {
    let letters: Vec<char> = paragraph.chars().collect();
    let ends = letters.iter().enumerate().filter(|(place, letter)| {
        let closes = |next: &char| next.is_whitespace() || matches!(next, '”' | ')' | '»');
        matches!(letter, '.' | '?' | '!') && letters.get(place + 1).is_none_or(closes)
    });
    // A text without a period, as a label, is one sentence.
    let closed = paragraph.trim_end_matches(['”', ')', '»']);
    let has_open_end = !closed.ends_with(['.', '?', '!']);
    ends.count() + usize::from(has_open_end)
}

/// The most characters of a text of this level, and the most sentences of each of its paragraphs.
fn limits(level: Level) -> (Option<usize>, Option<usize>) {
    match level {
        Level::Label => (Some(40), None),
        Level::Button => (Some(32), None),
        Level::Title => (Some(48), None),
        Level::Line => (Some(100), None),
        Level::Help => (Some(220), Some(2)),
        Level::Detail => (None, Some(3)),
        Level::Given => (None, None),
    }
}

/// Each form of each text of the catalogs in each language: the name of the form, its level, the name of the language, and the words with the longest realistic values.
fn every_form() -> Vec<(String, Level, &'static str, String)> {
    let mut forms = Vec::new();
    for (catalog, table) in catalogs() {
        for text in table {
            for form in text.forms {
                let name = match form.case {
                    "" => format!("{catalog}::{}", text.name),
                    case => format!("{catalog}::{} ({case})", text.name),
                };
                let english = filled(text.name, form.english, En);
                let spanish = filled(text.name, form.spanish, Es);
                forms.push((name.clone(), text.level, "English", english));
                forms.push((name, text.level, "Spanish", spanish));
            }
        }
    }
    forms
}

/// The texts that break a rule, one in each line, or nothing.
fn report(broken: &[String]) -> String {
    broken.join("\n")
}

#[test]
fn every_text_keeps_the_limits_of_its_level() {
    let mut broken = Vec::new();
    for (name, level, language, words) in every_form() {
        let (most_letters, most_sentences) = limits(level);
        let length = words.chars().count();
        if most_letters.is_some_and(|most| length > most) {
            broken.push(format!("{name} in {language}: {length} characters"));
        }
        let longest = words.lines().map(sentences).max().unwrap_or_default();
        if most_sentences.is_some_and(|most| longest > most) {
            broken.push(format!("{name} in {language}: {longest} sentences"));
        }
    }
    assert!(broken.is_empty(), "{}", report(&broken));
}

/// A finding is in sight beside its answers, so it says what is there and, at most, what the person can do.
#[test]
fn a_finding_has_at_most_two_sentences() {
    let findings = findings::TABLE.iter().flat_map(|text| {
        let forms = text.forms.iter();
        forms.map(|form| (text.name, [form.english, form.spanish]))
    });
    for (name, words) in findings {
        for words in words {
            assert!(sentences(words) <= 2, "{name}: {words}");
        }
    }
}

#[test]
fn a_button_has_a_capital_letter_and_no_period_and_a_line_is_one_sentence() {
    let mut broken = Vec::new();
    for (name, level, language, words) in every_form() {
        let starts_well = words.starts_with(char::is_uppercase);
        if level == Level::Button && !(starts_well && !words.contains('.')) {
            broken.push(format!("{name} in {language}: {words}"));
        }
        if level == Level::Line && sentences(&words) != 1 {
            broken.push(format!("{name} in {language}: {words}"));
        }
    }
    assert!(broken.is_empty(), "{}", report(&broken));
}

/// Each short line about who sees what and about what the others can find out, in one language. The line with the exception is not here.
fn privacy_lines(language: Language) -> Vec<String> {
    let mut lines = vec![
        study::leaves_line(language, 12, "240"),
        study::server_line(language).to_owned(),
        study::members_line(language, study::unit_words(language, RowUnit::Day)),
        study::administrator_line(language).to_owned(),
    ];
    let exposures = [
        Exposure::OthersTogether,
        Exposure::MemberList,
        Exposure::Counts,
        Exposure::Rows,
        Exposure::LargeMember,
        Exposure::FewAverages,
        Exposure::FalseCount,
        Exposure::Participation,
        Exposure::Helpers,
    ];
    lines.extend(
        exposures.map(|exposure| study::exposure_line(language, exposure, RowUnit::Day).text),
    );
    lines
}

/// The mistake: a short line that drops the fact that makes a person careful.
#[test]
fn the_short_lines_keep_the_words_that_matter() {
    let line = |language, exposure| study::exposure_line(language, exposure, RowUnit::Day).text;
    let said = [
        (study::server_line(En).to_owned(), "network address"),
        (study::server_line(Es).to_owned(), "dirección de red"),
        (line(En, Exposure::FalseCount), "lies"),
        (line(En, Exposure::FalseCount), "your numbers"),
        (line(Es, Exposure::FalseCount), "miente"),
        (line(Es, Exposure::FalseCount), "tus números"),
        (study::server_line(En).to_owned(), "stops"),
        (study::server_line(En).to_owned(), "The study"),
        (study::server_line(Es).to_owned(), "El estudio"),
        (study::server_line(En).to_owned(), "keys"),
        (study::server_line(Es).to_owned(), "claves"),
        (study::server_line(Es).to_owned(), "se sale"),
        (
            study::members_line(En, "days").to_owned(),
            "which ones approved",
        ),
        (
            study::members_line(Es, "días").to_owned(),
            "cuáles aprobaron",
        ),
        (line(En, Exposure::Counts), "if yours has data"),
        (line(Es, Exposure::Counts), "si la tuya tiene"),
        (line(En, Exposure::Helpers), "one third or more"),
        (line(Es, Exposure::Helpers), "un tercio o más"),
        (line(En, Exposure::Helpers), "one third"),
        (line(En, Exposure::Helpers), "server"),
        (line(Es, Exposure::Helpers), "un tercio"),
        (line(Es, Exposure::Helpers), "servidor"),
        (line(En, Exposure::MemberList), "Invented organizations"),
        (line(En, Exposure::MemberList), "one real organization"),
        (line(Es, Exposure::MemberList), "Organizaciones inventadas"),
        (line(Es, Exposure::MemberList), "la única real"),
        (line(En, Exposure::LargeMember), "describes mostly you"),
        (
            line(Es, Exposure::LargeMember),
            "te describe sobre todo a ti",
        ),
        (line(En, Exposure::FewAverages), "few organizations"),
        (line(En, Exposure::FewAverages), "close to your average"),
        (line(Es, Exposure::FewAverages), "pocas organizaciones"),
        (line(Es, Exposure::FewAverages), "acercarse a tu promedio"),
        (line(En, Exposure::Counts), "how many organizations"),
        (line(Es, Exposure::Counts), "cuántas organizaciones"),
        (
            study::except_line(En).to_owned(),
            "except in the cases below",
        ),
        (
            study::except_line(Es).to_owned(),
            "salvo en los casos de abajo",
        ),
    ];
    for (text, part) in said {
        assert!(text.contains(part), "{text}");
    }
}

/// The mistake: a short line that promises what the whole text does not, as "the server never sees your numbers".
#[test]
fn no_short_line_promises() {
    let promises = [
        (
            En,
            vec![
                "not", "never", "only", "no", "nobody", "cannot", "none", "nothing", "without",
                "always", "safe", "safely", "secure", "secret", "private", "hidden",
            ],
        ),
        (
            Es,
            vec![
                "no",
                "nunca",
                "jamás",
                "solo",
                "sólo",
                "solamente",
                "únicamente",
                "nadie",
                "nada",
                "ningún",
                "ninguna",
                "ninguno",
                "tampoco",
                "sin",
                "siempre",
                "segura",
                "seguro",
                "secreta",
                "secreto",
                "privada",
                "privado",
                "oculta",
                "oculto",
            ],
        ),
    ];
    for (language, words) in promises {
        for line in privacy_lines(language) {
            let lower = line.to_lowercase();
            let found = lower
                .split(|letter: char| !letter.is_alphabetic())
                .find(|word| words.contains(word));
            assert_eq!(found, None, "{line}");
        }
        // The one line that says "not" names its exception.
        let except = study::except_line(language).to_lowercase();
        assert!(
            except.split(' ').any(|word| words.contains(&word)),
            "{except}"
        );
    }
}

/// The mistake: a line that calls itself the whole text and hides the rest of it.
#[test]
fn a_line_is_the_whole_text_only_when_the_words_are_the_same() {
    for language in [En, Es] {
        for exposure in [
            Exposure::OthersTogether,
            Exposure::MemberList,
            Exposure::Counts,
            Exposure::Rows,
            Exposure::LargeMember,
            Exposure::FewAverages,
            Exposure::FalseCount,
            Exposure::Participation,
            Exposure::Helpers,
        ] {
            let line = study::exposure_line(language, exposure, RowUnit::Week);
            let whole = study::exposure(language, exposure, RowUnit::Week);
            assert_eq!(line.is_whole, line.text == whole.words(), "{}", line.text);
            assert!(line.text.chars().count() <= 100, "{}", line.text);
        }
    }
}
