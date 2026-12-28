//! Difficult files with known content, to measure how many connect without help and to prove that none gives a wrong number silently.

use std::fmt::{self, Display, Write};

use guild_compute::Row;
use guild_data::{
    Amount, ColumnRef, Dash, DataFile, DateOrder, DateSource, Filter, Finding, Keep, Mapping, Mark,
    Need, NumberSource, ReadError, Record, SegmentLink, connect, suggest,
};
use guild_study::{
    Analysis, Combine, FORMAT, Field, Level, Measure, Period, PeriodUnit, RowUnit, Rules, Segment,
    Statistic, Study,
};
use jiff::civil::{Date, date};

mod cases;
pub mod workbook;
pub mod zip;

pub use cases::cases;

/// How much help a file needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Help {
    /// The suggested connection is correct and nothing is open.
    Nothing,
    /// The person only confirms something.
    Confirmation,
    /// The person answers one question.
    Answer,
    /// The program says what to change in the file.
    Message,
}

impl Display for Help {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Nothing => "no help",
            Self::Confirmation => "one confirmation",
            Self::Answer => "one answer",
            Self::Message => "a message",
        })
    }
}

/// A change of the connection by the person.
type Answer = Box<dyn Fn(&mut Mapping)>;

/// A difficult file.
pub struct Case {
    /// What is difficult.
    pub name: &'static str,
    /// The help that it needs.
    pub help: Help,
    file: Vec<u8>,
    /// The rows that are correct.
    rows: Vec<Row>,
    answer: Option<Answer>,
    /// The kind of a finding that is not correct for this file, so a person does not confirm it.
    refused: Option<&'static str>,
}

/// What happened with a file.
#[derive(Debug)]
pub struct Outcome {
    /// The help that it needed.
    pub help: Help,
    /// What the program said.
    pub said: Vec<String>,
}

/// The file gave other numbers than its content.
#[derive(Debug)]
pub struct WrongNumbers;

impl Case {
    /// The bytes of the file, as a person has it on the disk.
    #[must_use]
    pub fn file(&self) -> &[u8] {
        &self.file
    }

    /// Reads the file as the app does, with an answer only when the program asks for something.
    ///
    /// # Errors
    ///
    /// Fails when the rows are not correct.
    pub fn run(&self) -> Result<Outcome, WrongNumbers> {
        let study = study();
        let mut mapping = Mapping::default();
        let file = match DataFile::open(&self.file, &mapping.choices) {
            Ok(file) => file,
            Err(error) => return Ok(refused(&error)),
        };
        mapping = suggest(&file, &study, None).mapping;
        let connection = connect(&file, &study, &mapping, None);
        let mut said = names(connection.findings());
        let is_open = |findings: &[Finding], least: Need| {
            findings.iter().any(|finding| finding.need() <= least)
        };
        let mut help = if is_open(connection.findings(), Need::Confirm) {
            Help::Confirmation
        } else {
            Help::Nothing
        };
        let mut findings = connection.findings().to_vec();
        let mut result = connection.confirm(&findings);
        // A person answers only when the program asks.
        if let (Some(answer), Help::Confirmation) = (&self.answer, help) {
            help = Help::Answer;
            answer(&mut mapping);
            let connection = connect(&file, &study, &mapping, None);
            findings = connection.findings().to_vec();
            result = connection.confirm(&findings);
            if result.is_err() {
                said.extend(names(&findings));
            }
        }
        match result {
            _ if self
                .refused
                .is_some_and(|kind| said.iter().any(|said| said == kind)) =>
            {
                Ok(Outcome {
                    help: Help::Message,
                    said,
                })
            }
            Err(_) => Ok(Outcome {
                help: Help::Message,
                said,
            }),
            Ok(prepared) if prepared.rows == self.rows => Ok(Outcome { help, said }),
            Ok(_) => Err(WrongNumbers),
        }
    }
}

fn refused(error: &ReadError) -> Outcome {
    Outcome {
        help: Help::Message,
        said: vec![error.to_string()],
    }
}

/// The kinds of the findings.
fn names(findings: &[Finding]) -> Vec<String> {
    let kind = |finding: &Finding| {
        let value = serde_json::to_value(finding).ok()?;
        Some(value.get("kind")?.as_str()?.to_owned())
    };
    findings.iter().filter_map(kind).collect()
}

/// Runs every case and prints a table.
///
/// # Errors
///
/// Fails when a file gives a wrong number, or needs other help than expected.
pub fn run() -> Result<(), String> {
    let cases = cases();
    let mut report = String::new();
    let mut wrong = Vec::new();
    let mut counts = [
        (Help::Nothing, 0),
        (Help::Confirmation, 0),
        (Help::Answer, 0),
        (Help::Message, 0),
    ];
    for case in &cases {
        let (help, said) = match case.run() {
            Ok(outcome) => {
                for (help, count) in &mut counts {
                    *count += usize::from(*help == outcome.help);
                }
                if outcome.help != case.help {
                    wrong.push(case.name);
                }
                (outcome.help.to_string(), outcome.said.join(", "))
            }
            Err(WrongNumbers) => {
                wrong.push(case.name);
                ("WRONG NUMBERS".to_owned(), String::new())
            }
        };
        let _ = writeln!(report, "{:<44} {help:<17} {said}", case.name);
    }
    println!("{report}");
    for (help, count) in counts {
        println!("{help}: {count} of {}", cases.len());
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!("Other result than expected: {}", wrong.join("; ")))
    }
}

/// One line of the content.
#[derive(Clone, Copy, Debug)]
struct Sale {
    date: Date,
    is_south: bool,
    /// In cents.
    income: i64,
    nights: i64,
}

const DAYS: [i8; 8] = [3, 7, 10, 14, 18, 22, 25, 28];
/// Every one of these days can also be a month.
const EARLY_DAYS: [i8; 8] = [2, 3, 5, 6, 8, 9, 11, 12];

/// Different numbers for each day of the first three months of 2025.
fn sales(days: [i8; 8]) -> Vec<Sale> {
    let months = (1..=3).flat_map(|month| days.map(|day| date(2025, month, day)));
    let sale = |(place, date): (i64, Date)| Sale {
        date,
        is_south: place % 3 == 0,
        income: 123_456 + place * 31_427,
        nights: 2 + place * 7 % 11,
    };
    (0..).zip(months).map(sale).collect()
}

fn rows(sales: &[Sale]) -> Vec<Row> {
    let records: Vec<Record> = sales
        .iter()
        .map(|sale| Record {
            date: sale.date,
            levels: vec![usize::from(sale.is_south)],
            values: [sale.income, sale.nights]
                .map(|value| Some(Amount::from_units(value)))
                .to_vec(),
        })
        .collect();
    guild_data::rows(&study(), &records)
}

/// The study of all the cases. Its words are in English and most files are in Spanish.
#[must_use]
pub fn study() -> Study {
    let field = |id: &str, label: &str, meaning: &str, unit: &str, decimals, max| Field {
        id: id.into(),
        label: label.into(),
        meaning: meaning.into(),
        unit: unit.into(),
        decimals,
        min: 0,
        max,
        combine: Combine::Sum,
        commercial: false,
    };
    let level = |id: &str, label: &str| Level {
        id: id.into(),
        label: label.into(),
    };
    let measure = |field: &str| Measure {
        field: field.into(),
        statistics: vec![Statistic::Rows],
    };
    let month = |month| Period::containing(PeriodUnit::Month, date(2025, month, 1));
    Study {
        format: FORMAT,
        title: "Income and nights".into(),
        purpose: "Compare small hotels".into(),
        row: RowUnit::Record,
        first_period: month(1),
        last_period: month(3),
        fields: vec![
            field(
                "income",
                "Income",
                "Sales without taxes",
                "MXN",
                2,
                5_000_000,
            ),
            field(
                "nights",
                "Nights",
                "Nights that guests paid",
                "nights",
                0,
                100,
            ),
        ],
        segments: vec![Segment {
            id: "region".into(),
            label: "Region".into(),
            levels: vec![level("north", "North"), level("south", "South")],
        }],
        analysis: Analysis::Benchmark {
            measures: vec![measure("income"), measure("nights")],
        },
        rules: Rules {
            min_organizations: 5,
            min_rows: 3,
            min_group: 5,
            max_rows: 1_000,
        },
    }
}

/// Answers for the income column.
fn income(change: impl Fn(&mut NumberSource) + 'static) -> Option<Answer> {
    Some(Box::new(move |mapping| {
        if let Some(link) = mapping.fields.get_mut("income") {
            change(&mut link.source);
        }
    }))
}

fn income_mark(answer: Mark) -> Option<Answer> {
    income(move |source| {
        if let NumberSource::Column { mark, .. } = source {
            *mark = Some(answer);
        }
    })
}

fn income_factor(answer: &'static str) -> Option<Answer> {
    income(move |source| {
        if let (NumberSource::Column { factor, .. }, Ok(answer)) = (source, answer.parse()) {
            *factor = answer;
        }
    })
}

fn income_dash(answer: Dash) -> Option<Answer> {
    income(move |source| {
        if let NumberSource::Column { dash, .. } = source {
            *dash = Some(answer);
        }
    })
}

fn date_order(answer: DateOrder) -> Option<Answer> {
    Some(Box::new(move |mapping| {
        if let Some(DateSource::Column { order, .. }) = &mut mapping.date {
            *order = Some(answer);
        }
    }))
}

fn category(text: &'static str, level: &'static str) -> Option<Answer> {
    Some(Box::new(move |mapping| {
        if let Some(SegmentLink::Column { texts, .. }) = mapping.segments.get_mut("region") {
            texts.insert(text.into(), Some(level.into()));
        }
    }))
}

fn named(name: &str) -> ColumnRef {
    ColumnRef {
        name: Some(name.into()),
        number: 1,
    }
}

fn only(column: &'static str, texts: &'static [(&'static str, Keep)]) -> Option<Answer> {
    Some(Box::new(move |mapping| {
        let texts = texts.iter().map(|&(text, keep)| (text.to_owned(), keep));
        mapping.filters.push(Filter {
            column: named(column),
            texts: texts.collect(),
        });
    }))
}

fn income_column(name: &'static str) -> Option<Answer> {
    Some(Box::new(move |mapping| {
        let study = study();
        let link = guild_data::FieldLink::new(&study.fields[0], NumberSource::column(named(name)));
        mapping.fields.insert("income".into(), link);
    }))
}

fn equal_rows(answer: Keep) -> Option<Answer> {
    Some(Box::new(move |mapping| mapping.equal_rows = Some(answer)))
}

fn totals(answer: Keep) -> Option<Answer> {
    Some(Box::new(move |mapping| mapping.totals = Some(answer)))
}

#[cfg(test)]
mod tests {
    use guild_data::{Choices, Format, Header, limits};

    use super::workbook::Value;
    use super::*;
    use crate::Random;

    #[test]
    fn every_file_needs_the_expected_help_and_none_gives_a_wrong_number() {
        for case in cases() {
            let outcome = case.run();
            let is_expected = matches!(&outcome, Ok(outcome) if outcome.help == case.help);
            assert!(is_expected, "{}: {outcome:?}", case.name);
        }
    }

    /// The place of the first bytes that are equal, after a place.
    fn find(file: &[u8], bytes: &[u8], after: usize) -> usize {
        let mut windows = file[after..].windows(bytes.len());
        after
            + windows
                .position(|window| window == bytes)
                .expect("in the file")
    }

    fn book() -> Vec<u8> {
        workbook::xlsx(&[(
            "Data",
            vec![vec!["Fecha".into()], vec!["2025-01-03".into()]],
        )])
    }

    const SHEET: &str = "xl/worksheets/sheet1.xml";

    /// Changes the expanded size of a part in the list of parts.
    fn with_size(mut file: Vec<u8>, part: &str, size: u32) -> Vec<u8> {
        let list = find(&file, b"PK\x01\x02", 0);
        let list = find(&file, part.as_bytes(), list) - 46;
        file[list + 24..list + 28].copy_from_slice(&size.to_le_bytes());
        file
    }

    fn open(file: &[u8]) -> Result<DataFile, ReadError> {
        DataFile::open(file, &Choices::default())
    }

    #[test]
    fn attack_a_workbook_that_expands_without_end() {
        assert!(open(&book()).is_ok());
        assert_eq!(
            open(&with_size(book(), SHEET, u32::MAX - 1)).err(),
            Some(ReadError::TooLarge)
        );
        assert_eq!(
            open(&with_size(book(), SHEET, 10)).err(),
            Some(ReadError::Damaged)
        );
    }

    #[test]
    fn attack_many_sheets_that_are_slow_to_look_at() {
        let sheet = vec![
            vec!["Fecha".into(), "Zona".into(), "Notas".into()],
            vec![
                "2025-01-03".into(),
                "Norte".into(),
                Value::Text("x".repeat(100_000)),
            ],
        ];
        let names: Vec<String> = (1..=20).map(|number| format!("Hotel {number}")).collect();
        let sheets: Vec<_> = names
            .iter()
            .map(|name| (name.as_str(), sheet.clone()))
            .collect();
        let known = |file: &[u8], sheet: Option<&str>| {
            let choices = Choices {
                sheet: sheet.map(Into::into),
                ..Choices::default()
            };
            let file = DataFile::open(file, &choices).expect("a workbook");
            let findings = connect(&file, &study(), &Mapping::default(), None);
            let is_said = super::names(findings.findings()).contains(&"unknown_sheets".to_owned());
            let Format::Workbook { sheet, sheets, .. } = file.format else {
                panic!("a workbook");
            };
            let known = sheets.iter().filter(|sheet| sheet.is_known);
            assert_eq!(is_said, known.clone().count() < sheets.len());
            (sheet, known.count())
        };
        let honest = workbook::xlsx(&sheets);
        assert_eq!(known(&honest, None), ("Hotel 1".to_owned(), 20));
        // The program does not know which part is a sheet, so the largest part counts for each one.
        let large = with_size(honest, "[Content_Types].xml", 60_000_000);
        let (sheet, count) = known(&large, None);
        assert!(sheet == "Hotel 1" && (2..20).contains(&count), "{count}");
        // The sheet that a person chose is always known.
        assert_eq!(known(&large, Some("Hotel 20")).0, "Hotel 20");
    }

    #[test]
    fn a_cell_with_the_name_of_the_locked_content_is_not_a_password() {
        let table = vec![
            vec!["Fecha".into(), "Notas".into()],
            vec!["2025-01-03".into(), "EncryptedPackage".into()],
        ];
        assert!(open(&workbook::xls("Data", &table)).is_ok());
        let locked = workbook::compound("EncryptedPackage", vec![1; 5000]);
        assert_eq!(open(&locked).err(), Some(ReadError::Locked));
    }

    #[test]
    fn attack_a_workbook_with_two_lists_of_parts() {
        let mut hidden = book();
        hidden.extend(book());
        assert_eq!(open(&hidden).err(), Some(ReadError::Damaged));
        let mut longer = book();
        longer.push(0);
        assert_eq!(open(&longer).err(), Some(ReadError::Damaged));
        let mut large = book();
        let end = find(&large, b"PK\x05\x06", 0);
        let locator = [b"PK\x06\x07".as_slice(), &[0; 16]].concat();
        large.splice(end..end, locator);
        assert_eq!(open(&large).err(), Some(ReadError::Damaged));
    }

    #[test]
    fn attack_a_workbook_with_a_cell_far_to_the_right() {
        let mut far = vec![Value::Empty; limits::COLUMNS];
        far.push("x".into());
        let book = workbook::xlsx(&[("Data", vec![far])]);
        assert_eq!(open(&book).err(), Some(ReadError::TooLarge));
    }

    #[test]
    fn attack_changed_bytes_never_stop_the_program() {
        let study = study();
        let table = vec![
            vec!["Fecha".into(), "Ingresos".into()],
            vec![Value::Day(date(2025, 1, 3)), Value::Number(10.5)],
        ];
        let csv = b"Fecha;Zona;Ingresos\n03/01/2025;Norte;1.200,50\n\"a\";b;-\n".to_vec();
        let files = [
            workbook::xlsx(&[("Data", table.clone())]),
            workbook::xls("Data", &table),
            csv,
        ];
        let mut random = Random::new(7, 0);
        for file in &files {
            for _ in 0..400 {
                let mut changed = file.clone();
                for _ in 0..=random.below(4) {
                    let place = random.below(changed.len());
                    changed[place] = u8::try_from(random.below(256)).expect("a byte");
                }
                if let Ok(file) = open(&changed) {
                    let mapping = suggest(&file, &study, None).mapping;
                    let _ = connect(&file, &study, &mapping, None);
                }
            }
        }
    }

    #[test]
    fn a_choice_changes_how_a_file_is_read() {
        let sheet = |name: &str| {
            vec![
                vec![Value::from(name), "Ingresos".into()],
                vec!["2025-01-03".into(), Value::Number(1.0)],
            ]
        };
        let book = workbook::xlsx(&[("Enero", sheet("Fecha")), ("Febrero", sheet("Día"))]);
        let read = |choices: &Choices| {
            let file = DataFile::open(&book, choices).expect("a workbook");
            let Format::Workbook { sheet, missing, .. } = file.format else {
                panic!("a workbook");
            };
            (sheet, missing, file.columns[0].name.clone())
        };
        let choices = |sheet: &str| Choices {
            sheet: Some(sheet.into()),
            ..Choices::default()
        };
        let february = ("Febrero".to_owned(), None, Some("Día".to_owned()));
        assert_eq!(read(&choices("Febrero")), february);
        let other = (
            "Enero".to_owned(),
            Some("Marzo".to_owned()),
            Some("Fecha".to_owned()),
        );
        assert_eq!(read(&choices("Marzo")), other);
        let no_names = Choices {
            header: Some(Header::None),
            ..Choices::default()
        };
        assert_eq!(read(&no_names).2, None);
    }
}
