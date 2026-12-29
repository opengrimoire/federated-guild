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

/// A sentence starts with a capital letter, a digit or the sign of a question.
fn is_sentence(text: &str) -> bool {
    text.starts_with(|letter: char| {
        letter.is_uppercase() || letter.is_ascii_digit() || letter == '¿'
    })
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
    let others = [
        Fault::BadName,
        Fault::BadAddress,
        Fault::Unreachable,
        Fault::Busy,
        Fault::TooFew {
            found: 3,
            required: 20,
        },
    ];
    for fault in files.chain(stops).chain(others) {
        for language in [En, Es] {
            assert!(is_sentence(&faults::fault(language, &fault)), "{fault:?}");
            assert!(is_sentence(&faults::trouble(language, &fault)), "{fault:?}");
        }
    }
    let quote = Fault::File {
        reason: ReadError::OpenQuote { line: 1200 },
    };
    assert!(faults::fault(Es, &quote).contains("línea 1,200"));
}

#[test]
fn a_name_that_is_too_long_shows_the_limit_of_the_core() {
    let limit = guild_protocol::limits::NAME.to_string();
    assert!(faults::fault(En, &Fault::BadName).contains(&limit));
    assert!(faults::fault(Es, &Fault::BadName).contains(&limit));
}

#[test]
fn a_problem_that_ends_alone_asks_for_nothing() {
    for passing in [Fault::Unreachable, Fault::Busy] {
        assert!(faults::is_passing(&passing));
        assert!(faults::trouble(En, &passing).ends_with("The app keeps trying."));
        assert!(!faults::fault(En, &passing).contains("keeps trying"));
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
    let next = |study: &StudyLine, now| studies::next(En, study, now).join(" ");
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
    let next = |now| studies::next(En, &running(), now).join(" ");
    assert!(next(NOW).contains("in 11 hours"));
    assert!(next(NOW).contains(studies::working_again(En)));
    let late = next(NOW + DAY);
    assert!(!late.contains("come back"));
    assert!(late.contains(studies::background(En)));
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
            .contains("The study accepts from 0.00 to 100.00%, and yours go from 0.50 to 1,200.")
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
        assert!(is_sentence(&propose::flaw(En, flaw)), "{flaw:?}");
        assert!(is_sentence(&propose::flaw(Es, flaw)), "{flaw:?}");
    }
    let range = Flaw::Range { min: 1, max: 1000 };
    assert_eq!(propose::flaw(Es, range), "Escribe un número de 1 a 1,000.");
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
            groups::why(En).to_owned(),
            "Of your file, only protected numbers leave",
        ),
        (
            groups::why(Es).to_owned(),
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
