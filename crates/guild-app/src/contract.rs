//! Examples of every answer. The tests of the interface read the same file.

use std::path::PathBuf;

use guild_compute::{describe, preview};
use guild_data::{
    ColumnRef, Days, Delimiter, Encoding, Example, Finding, Format, Header, OtherFormat, ReadError,
    Rows, SheetInfo,
};
use guild_member::{Invited, Membership, SentSum, Stop};
use guild_protocol::{Attempt, Exchange, Failure, GroupId, ProposalId, Sum};
use guild_secagg::system_random;
use guild_study::{Combine, RowUnit};
use serde::de::DeserializeOwned;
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

fn read_errors() -> Vec<ReadError> {
    let simple = every!(
        ReadError: TooLarge, NotATable, Locked, Damaged, WrongEncoding, Empty;
        ReadError::Unsupported { .. }, ReadError::OpenQuote { .. }
    );
    let formats = every!(OtherFormat: BinaryExcel, OpenDocument, WebPage, Pdf);
    let unsupported = formats.map(|format| ReadError::Unsupported { format });
    let quote = ReadError::OpenQuote { line: 8 };
    simple
        .into_iter()
        .chain(unsupported)
        .chain([quote])
        .collect()
}

fn faults() -> Vec<Fault> {
    let simple = every!(
        Fault: Broken, AlreadyOpen, Folder, Keyring, KeyMissing, WrongKey, Storage, DamagedData, OtherVersion, NotACopy, WrongCopyKey, HasGroups, FileAccess, UnknownAnalysis, Unreachable, Untrusted, Setup, BadAnswer, Refused, UnknownToServer, UnknownInvitation, Changed, Busy, ServerFull, ServerFault, DamagedInvitation, BadAddress, BadName, TooRecent, Future, UnfitStudy, UnfitData, Unknown, NotAdministrator, FullGroup;
        Fault::File { .. }, Fault::TooFew { .. }, Fault::ChangedSources { .. }, Fault::UnsafeGroup { .. }
    );
    let too_few = Fault::TooFew {
        found: 14,
        required: 20,
    };
    simple
        .into_iter()
        .chain([too_few])
        .chain(
            read_errors()
                .into_iter()
                .map(|reason| Fault::File { reason }),
        )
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

#[test]
fn only_a_decision_or_a_result_is_news() {
    let lines = overview().studies;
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

/// A study that runs now.
pub(crate) fn running_line() -> StudyLine {
    let lines = overview().studies.into_iter();
    let mut running = lines.filter(|line| line.situation == Situation::Running);
    running.next().unwrap()
}

fn overview() -> Overview {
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

/// Every finding, with texts of a person and numbers of a real size.
fn findings() -> Vec<Finding> {
    let example = |line, text: &str| Example {
        line,
        text: text.to_owned(),
    };
    let rows = || Rows {
        count: 12,
        of: 480,
        first: example(9, "Total enero"),
    };
    let column = || ColumnRef {
        name: Some("Importe".to_owned()),
        number: 4,
    };
    let field = || "spend".to_owned();
    let days = Days {
        first: "2025-01-02".parse().unwrap(),
        last: "2025-01-31".parse().unwrap(),
    };
    let period = "2025-01".parse().unwrap();
    let texts = || vec![("Artesanía".to_owned(), 41), (String::new(), 3)];
    let mut findings = every!(
        Finding: MonthColumns, NoDate;
        Finding::WiderRows { .. }, Finding::ExtraCells { .. }, Finding::ShortRows { .. },
        Finding::OtherSheet { .. }, Finding::SimilarSheets { .. }, Finding::UnknownSheets { .. },
        Finding::NoSource { .. }, Finding::MissingColumn { .. }, Finding::SameColumn { .. },
        Finding::ChangedField { .. }, Finding::UnclearNumbers { .. }, Finding::MixedNumbers { .. },
        Finding::MixedUnits { .. }, Finding::OtherUnit { .. }, Finding::Factor { .. },
        Finding::ChangedSize { .. }, Finding::Dashes { .. }, Finding::NotNumbers { .. },
        Finding::MissingValues { .. }, Finding::OutOfBounds { .. }, Finding::UnclearDates { .. },
        Finding::MixedDates { .. }, Finding::OnlyMonths { .. }, Finding::NumberDates { .. },
        Finding::OtherPeriods { .. }, Finding::WithoutDate { .. }, Finding::Totals { .. },
        Finding::MaybeTotals { .. }, Finding::Cancelled { .. }, Finding::EqualRows { .. },
        Finding::UnknownTexts { .. }, Finding::UnknownFilterTexts { .. }, Finding::TooManyTexts { .. },
        Finding::NoRows { .. }, Finding::TooManyRows { .. }, Finding::EmptyPeriods { .. },
        Finding::PartialPeriod { .. }
    )
    .to_vec();
    findings.extend([
        Finding::WiderRows { rows: rows() },
        Finding::ExtraCells { rows: rows() },
        Finding::ShortRows { rows: rows() },
        Finding::OtherSheet {
            expected: "Ventas".to_owned(),
            used: "Resumen".to_owned(),
        },
        Finding::SimilarSheets {
            sheets: vec!["Enero".to_owned(), "Febrero".to_owned()],
        },
        Finding::UnknownSheets {
            sheets: vec!["Marzo".to_owned()],
        },
        Finding::NoSource { target: field() },
        Finding::MissingColumn { column: column() },
        Finding::SameColumn {
            column: ColumnRef {
                name: None,
                number: 5,
            },
        },
        Finding::ChangedField { field: field() },
        Finding::UnclearNumbers {
            field: field(),
            example: example(3, "1,234"),
        },
        Finding::MixedNumbers {
            field: field(),
            point: example(3, "1,234.50"),
            comma: example(7, "1.234,50"),
        },
        Finding::MixedUnits {
            field: field(),
            units: vec!["$".to_owned(), "USD".to_owned()],
        },
        Finding::OtherUnit {
            field: field(),
            unit: "USD".to_owned(),
        },
        Finding::Factor {
            field: field(),
            factor: "1000".to_owned(),
            largest: "8200".to_owned(),
        },
        Finding::ChangedSize {
            field: field(),
            is_larger: true,
            largest: "820000".to_owned(),
        },
        Finding::Dashes {
            field: field(),
            example: example(5, "-"),
        },
        Finding::NotNumbers {
            field: field(),
            rows: rows(),
        },
        Finding::MissingValues {
            field: field(),
            count: 4,
            of: 480,
        },
        Finding::OutOfBounds {
            field: field(),
            count: 2,
            of: 480,
            smallest: "-150".to_owned(),
            largest: "30000.5".to_owned(),
        },
        Finding::UnclearDates {
            example: example(2, "03/04/2025"),
        },
        Finding::MixedDates {
            one: example(2, "13/04/2025"),
            other: example(3, "04/13/2025"),
        },
        Finding::OnlyMonths {
            example: example(2, "abr-25"),
        },
        Finding::NumberDates { days },
        Finding::OtherPeriods {
            rows: rows(),
            is_doubtful: true,
        },
        Finding::OtherPeriods {
            rows: rows(),
            is_doubtful: false,
        },
        Finding::WithoutDate { rows: rows() },
        Finding::Totals {
            rows: rows(),
            dated: 0,
        },
        Finding::Totals {
            rows: rows(),
            dated: 12,
        },
        Finding::MaybeTotals { rows: rows() },
        Finding::Cancelled {
            column: column(),
            rows: rows(),
        },
        Finding::EqualRows { rows: rows() },
        Finding::UnknownTexts {
            segment: "department".to_owned(),
            texts: texts(),
            count: 2,
        },
        Finding::UnknownFilterTexts {
            column: column(),
            texts: texts(),
            count: 14,
        },
        Finding::TooManyTexts { column: column() },
        Finding::NoRows { days: Some(days) },
        Finding::NoRows { days: None },
        Finding::TooManyRows {
            count: 250_000,
            max: 200_000,
        },
        Finding::EmptyPeriods {
            periods: vec![period, period.plus(1)],
        },
        Finding::PartialPeriod {
            period,
            empty: days,
        },
    ]);
    findings
}

fn files() -> [FileView; 2] {
    let text = samples::draft(samples::FILE).view();
    let view = |finding: Finding| FindingView {
        need: finding.need(),
        is_confirmed: finding.need() == guild_data::Need::Confirm,
        finding,
    };
    let workbook = FileView {
        name: "ventas 2025.xlsx".to_owned(),
        format: Format::Workbook {
            sheet: "Resumen".to_owned(),
            sheets: vec![SheetInfo {
                name: "Resumen".to_owned(),
                same_columns: true,
                is_known: false,
            }],
            missing: Some("Ventas".to_owned()),
        },
        header: Header::None,
        mapping: guild_data::Mapping::default(),
        findings: findings().into_iter().map(view).collect(),
        is_ready: false,
        ..text.clone()
    };
    [text, workbook]
}

fn study_pages() -> Vec<StudyPage> {
    let content = samples::study();
    let line = |index: usize| overview().studies[index].clone();
    let decide = StudyPage {
        line: line(1),
        group_name: "Shops of the old town".to_owned(),
        server: "https://guild.example/".to_owned(),
        definition: String::from_utf8(content.canonical_bytes()).unwrap(),
        content,
        asked: Some(vec!["Marisol Bakery".to_owned(), "Hotel Aurora".to_owned()]),
        participants: None,
        approved: None,
        exposures: every!(Exposure: OthersTogether, Participation, Counts, Rows, LargeMember, MemberList, Helpers).into(),
        sent: Vec::new(),
    };
    let sums = every!(Sum: Counts, Values);
    let attempts = every!(Attempt: First, Second);
    let work = every!(Exchange: Share, Contribute, Confirm, Reveal).map(|exchange| StudyPage {
        line: StudyLine {
            work: Some(Work {
                sum: Sum::Values,
                attempt: Attempt::First,
                exchange,
                end: 1_798_680_000,
            }),
            ..line(7)
        },
        asked: None,
        participants: Some(vec!["Marisol Bakery".to_owned()]),
        approved: Some(1_798_300_000),
        sent: sums
            .into_iter()
            .zip(attempts)
            .map(|(sum, attempt)| SentSum {
                sum,
                attempt,
                moment: 1_798_310_000,
                count: 72,
            })
            .collect(),
        ..decide.clone()
    });
    [decide].into_iter().chain(work).collect()
}

fn numbers() -> [NumbersPage; 2] {
    let study = samples::study();
    let table = &samples::tables(&study)[0];
    let counts = guild_compute::counts(&study, table).unwrap();
    [
        NumbersPage::new(&study, &preview(&study, table).unwrap(), 0),
        // Nothing more left, because too few organizations had data.
        NumbersPage::new(&study, &describe(&study, &counts, None).unwrap(), 0),
    ]
}

fn draft_check() -> DraftCheck {
    let (segment, level) = (0, 1);
    let spots = every!(
        Spot: Title, Purpose, Periods, Group, Decision, Exchange, Study;
        Spot::Measure { .. }, Spot::Segment { .. }, Spot::Level { .. }
    );
    let flaws = every!(
        Flaw: Text, Duplicate, Order, Bounds, Future, TooRecent, TooLarge, Other;
        Flaw::Count { .. }, Flaw::Range { .. }, Flaw::Unsafe { .. }
    );
    let places = [
        Spot::Measure { measure: 0 },
        Spot::Segment { segment },
        Spot::Level { segment, level },
    ];
    let problem = |spot, flaw| DraftProblem { spot, flaw };
    let ranges = [
        Flaw::Count { min: 2, max: 60 },
        Flaw::Range { min: 5, max: 100 },
    ];
    DraftCheck {
        problems: spots
            .into_iter()
            .chain(places)
            .map(|spot| problem(spot, Flaw::Text))
            .chain(
                flaws
                    .into_iter()
                    .chain(ranges)
                    .chain(stops().map(|reason| Flaw::Unsafe { reason }))
                    .map(|flaw| problem(Spot::Study, flaw)),
            )
            .collect(),
        parts: 36,
        members: 8,
        is_small: true,
        min_organizations: 5,
        newest: "2026-09".parse().unwrap(),
    }
}

/// Checks that the core reads each example of the interface.
fn read_by<T: DeserializeOwned>(examples: Value) -> Value {
    for example in examples.as_array().unwrap() {
        let read = serde_json::from_value::<T>(example.clone());
        assert!(read.is_ok(), "{example}: {:?}", read.err());
    }
    examples
}

/// What the interface sends. A person of the interface can only write these forms.
fn questions() -> Value {
    let column = json!({ "name": "Importe", "number": 4 });
    let choices = |header: Value, encoding: Value, delimiter: Value, sheet: Value| json!({ "encoding": encoding, "delimiter": delimiter, "sheet": sheet, "header": header });
    let null = || Value::Null;
    let line = json!({ "kind": "line", "line": 3 });
    let mut answers = vec![
        json!({ "kind": "read", "choices": choices(line, null(), null(), json!("Ventas")) }),
        json!({ "kind": "read", "choices": choices(json!({ "kind": "none" }), null(), null(), null()) }),
        json!({ "kind": "date", "source": null }),
        json!({ "kind": "date", "source": { "kind": "column", "column": column, "order": "day_first" } }),
        json!({ "kind": "date", "source": { "kind": "column", "column": column, "order": null } }),
        json!({ "kind": "date", "source": { "kind": "parts", "year": column, "month": column, "day": null } }),
        json!({ "kind": "field", "field": "spend", "source": null }),
        json!({ "kind": "field", "field": "spend", "source": { "kind": "rows" } }),
        json!({ "kind": "field", "field": "spend", "source": { "kind": "column", "column": column, "mark": "comma", "factor": "1000", "dash": "missing" } }),
        json!({ "kind": "segment", "segment": "department", "source": null }),
        json!({ "kind": "segment", "segment": "department", "source": { "kind": "constant", "level": "food" } }),
        json!({ "kind": "segment", "segment": "department", "source": { "kind": "column", "column": column, "texts": { "Comida": "food", "Otro": null } } }),
        json!({ "kind": "filters", "filters": [{ "column": column, "texts": { "Cancelada": "leave_out", "Pagada": "keep" } }] }),
        json!({ "kind": "totals", "keep": "leave_out" }),
        json!({ "kind": "equal_rows", "keep": "keep" }),
        json!({ "kind": "confirm", "finding": findings()[0] }),
    ];
    let encodings = every!(Encoding: Utf8, Utf16Le, Utf16Be, Windows1252, Cp850);
    let delimiters = every!(Delimiter: Tab, Semicolon, Pipe, Comma);
    answers.extend(encodings.map(|encoding| json!({ "kind": "read", "choices": choices(null(), json!(encoding), json!(delimiters[0]), null()) })));
    answers.extend(delimiters.map(|delimiter| json!({ "kind": "read", "choices": choices(null(), null(), json!(delimiter), null()) })));
    json!({
        "answer": read_by::<Answer>(answers.into()),
        "new_group": read_by::<NewGroup>(json!([
            { "server": "https://guild.example", "name": "Shops", "organization": "Marisol Bakery", "code": "abc" },
            { "server": "https://guild.example", "name": "Shops", "organization": null, "code": null },
        ])),
        "template": read_by::<Template>(json!(["income", "spend", "occupancy", "days", "own"])),
        "setting": read_by::<Setting>(json!([
            { "name": "language", "value": "es" },
            { "name": "theme", "value": "dark" },
        ])),
        "result_words": read_by::<ResultWords>(json!([{
            "period": "Period", "measure": "Number", "unit": "Unit", "organizations": "Organizations", "rows": "Rows",
            "all_rows": "Average of all rows", "by_organization": "Average of organizations", "deviation": "Deviation",
            "own": "Yours", "difference": "Your difference", "own_rows": "Your rows",
        }])),
        "numbers_words": read_by::<NumbersWords>(json!([{
            "study": "Study", "title": "Title", "group": "Group", "server": "Server", "first_sent": "First sent",
            "last_sent": "Last sent", "period": "Period", "measure": "Number", "unit": "Unit", "counted": "First sum",
            "has_data": "Second sum", "rows": "Rows", "sum": "Sum", "squares": "Squares", "average": "Average",
            "average_square": "Square of the average",
        }])),
    })
}

fn study_drafts() -> Vec<StudyDraft> {
    let draft = |row, combine, period: &str| StudyDraft {
        title: "Average spend per visit".to_owned(),
        purpose: "See which departments sell well".to_owned(),
        row,
        first_period: period.parse().unwrap(),
        last_period: period.parse().unwrap(),
        measures: vec![MeasureDraft {
            label: "Spend".to_owned(),
            meaning: "The average ticket of the day".to_owned(),
            unit: "MXN".to_owned(),
            decimals: 2,
            min: 0,
            max: 20_000,
            combine,
            commercial: true,
        }],
        segments: vec![SegmentDraft {
            label: "Department".to_owned(),
            levels: vec!["Food".to_owned(), "Crafts".to_owned()],
        }],
        min_group: 20,
        decision_days: 7,
        exchange_hours: 24,
    };
    let [sum, mean] = every!(Combine: Sum, Mean);
    let mut drafts: Vec<StudyDraft> = every!(RowUnit: Record, Day, Week, Month)
        .map(|row| draft(row, mean, "2025-01"))
        .into();
    drafts.push(draft(RowUnit::Day, sum, "2025-Q1"));
    drafts.push(draft(RowUnit::Day, sum, "2025"));
    read_by::<StudyDraft>(json!(drafts));
    drafts
}

fn examples() -> Value {
    let broken = Overview {
        fault: Some(Fault::Storage),
        ..Overview::default()
    };
    let chosen = Preferences {
        language: Some(Language::Es),
        theme: Theme::Dark,
        zoom: Percent(125),
        text_size: Percent(110),
        motion: false,
        notifications: false,
        window: Some(WindowPlace {
            x: -20,
            y: 40,
            width: 1280,
            height: 800,
            is_maximized: true,
        }),
    };
    let about = |key| About {
        version: "0.1.0".to_owned(),
        folder: "/home/ana/.local/share/guild".to_owned(),
        key,
    };
    let study = samples::study();
    let invited = Invited {
        group: GroupId([7; 32]),
        name: "Shops of the old town".to_owned(),
        server: "https://guild.example/".to_owned(),
        organization: "Marisol Bakery".to_owned(),
        membership: Membership::Outside,
    };
    let mut examples = json!({
        "overview": [overview(), broken],
        "preferences": [Preferences::default(), chosen],
        "about": [about(KeyPlace::Keyring), about(KeyPlace::File)],
        "fault": faults(),
        "invited": [invited],
        "file": files(),
        "numbers": numbers(),
        "study": study_pages(),
        "result": [ResultPage::new(&study, &samples::result(&study), 0)],
        "draft": study_drafts(),
        "draft_check": [draft_check()],
    });
    if let (Value::Object(examples), Value::Object(questions)) = (&mut examples, questions()) {
        examples.extend(questions);
    }
    examples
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
    assert_eq!(language, Setting::Language(Some(Language::Es)));
    assert!(read(json!({ "name": "theme", "value": "pink" })).is_err());
    assert!(read(json!({ "name": "server", "value": "dark" })).is_err());
}
