//! A small study with its numbers, for the tests of this crate.

use guild_compute::{Row, Table, counts, outcome, own_outcome, select, values};
use guild_member::StudyResult;
use guild_protocol::ProposalId;
use guild_study::{
    Analysis, Combine, FORMAT, Field, Level, Measure, RowUnit, Rules, Segment, Statistic, Study,
};

use crate::connection::FileDraft;

/// Organizations of the sample.
const MEMBERS: usize = 6;

/// The file that this organization connects. It has the same rows as the first table of [`tables`].
pub(crate) const FILE: &str = "Date,Department,Spend\n2025-01-10,Food,101.00\n2025-02-10,Food,101.00\n2025-03-10,Food,101.00\n2025-01-11,Crafts,51.50\n";

pub(crate) fn study() -> Study {
    let level = |id: &str, label: &str| Level {
        id: id.to_owned(),
        label: label.to_owned(),
    };
    Study {
        format: FORMAT,
        title: "Average spend per visit".to_owned(),
        purpose: "See which departments sell well".to_owned(),
        row: RowUnit::Day,
        first_period: "2025-01".parse().unwrap(),
        last_period: "2025-03".parse().unwrap(),
        fields: vec![Field {
            id: "spend".to_owned(),
            label: "Spend".to_owned(),
            meaning: "The average ticket of the day, with taxes".to_owned(),
            unit: "MXN".to_owned(),
            decimals: 2,
            min: 0,
            max: 2_000_000,
            combine: Combine::Mean,
            commercial: true,
        }],
        segments: vec![Segment {
            id: "department".to_owned(),
            label: "Department".to_owned(),
            levels: vec![
                level("food", "Food"),
                level("crafts", "Crafts"),
                level("clothing", "Clothing"),
            ],
        }],
        analysis: Analysis::Benchmark {
            measures: vec![Measure {
                field: "spend".to_owned(),
                statistics: vec![Statistic::Rows, Statistic::Organizations],
            }],
        },
        rules: Rules {
            min_organizations: 5,
            min_rows: 1,
            min_group: 5,
            max_rows: 1000,
        },
    }
}

/// The tables of all organizations, and this one is the first.
///
/// All have food in January and February, and four in March. Only two have crafts, and only the other ones have clothing.
pub(crate) fn tables(study: &Study) -> Vec<Table> {
    let table = |member: usize| {
        let row = |period: &str, level: usize, value: i64| Row {
            period: period.parse().unwrap(),
            levels: vec![level],
            values: vec![Some(value)],
        };
        let spend = 10_100 + 1000 * i64::try_from(member).unwrap();
        let mut rows = vec![row("2025-01", 0, spend), row("2025-02", 0, spend)];
        if member < 4 {
            rows.push(row("2025-03", 0, spend));
        }
        rows.push(if member < 2 {
            row("2025-01", 1, 5150)
        } else {
            row("2025-01", 2, 9000)
        });
        Table::new(study, rows).unwrap()
    };
    (0..MEMBERS).map(table).collect()
}

fn total(parts: impl Iterator<Item = Vec<i128>>) -> Vec<i128> {
    let add = |total: Vec<i128>, part: Vec<i128>| {
        total.iter().zip(part).map(|(sum, one)| sum + one).collect()
    };
    parts.reduce(add).unwrap()
}

/// What the first organization has after the study.
pub(crate) fn result(study: &Study) -> StudyResult {
    let tables = tables(study);
    let sum = total(tables.iter().map(|table| counts(study, table).unwrap()));
    let selection = select(study, &sum, 0).unwrap();
    let each = tables
        .iter()
        .map(|table| values(study, table, &selection).unwrap());
    StudyResult {
        group: outcome(study, &selection, &total(each)).unwrap(),
        own: Some(own_outcome(study, &tables[0]).unwrap()),
    }
}

/// An open file of a person.
pub(crate) fn draft(text: &str) -> FileDraft {
    let id = ProposalId([1; 32]);
    let name = "sales.csv".to_owned();
    FileDraft::open(id, study(), None, name, text.as_bytes().to_vec(), 1).unwrap()
}
