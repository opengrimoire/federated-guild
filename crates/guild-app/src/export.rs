//! Files that a person can open in another program or keep as a record.

use std::path::Path;

use guild_compute::Sums;
use guild_study::{Field, Study};
use jiff::Timestamp;
use serde::Deserialize;

use crate::numbers::{compare, fields, part};
use crate::{App, Fault, Result};
use guild_protocol::ProposalId;

/// With this mark, spreadsheets read the letters of the file correctly.
const MARK: &str = "\u{feff}";
/// A text that begins with one of these can be a formula in a spreadsheet.
const FORMULA: [char; 6] = ['=', '+', '-', '@', '\t', '\r'];

/// The names of the columns of an exported result, in the language of the person.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResultWords {
    /// The period.
    pub period: String,
    /// The field.
    pub measure: String,
    /// The unit.
    pub unit: String,
    /// Organizations with data.
    pub organizations: String,
    /// Rows of the group.
    pub rows: String,
    /// The average of all rows.
    pub all_rows: String,
    /// The average of the organizations.
    pub by_organization: String,
    /// The standard deviation between organizations.
    pub deviation: String,
    /// The own average.
    pub own: String,
    /// The own rows.
    pub own_rows: String,
}

/// The names of the columns of the exported numbers that left, in the language of the person.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumbersWords {
    /// The identifier of the study.
    pub study: String,
    /// The title of the study.
    pub title: String,
    /// The name of the group.
    pub group: String,
    /// The address of the server that got the numbers.
    pub server: String,
    /// When the first number left.
    pub first_sent: String,
    /// When the last number left.
    pub last_sent: String,
    /// The period.
    pub period: String,
    /// The field.
    pub measure: String,
    /// The unit.
    pub unit: String,
    /// The 1 or 0 of the first sum.
    pub counted: String,
    /// The 1 or 0 of the second sum.
    pub has_data: String,
    /// The rows.
    pub rows: String,
    /// The sum of the rows.
    pub sum: String,
    /// The sum of their squares.
    pub squares: String,
    /// The own average.
    pub average: String,
    /// The square of the own average.
    pub average_square: String,
}

/// A text of another person can never start a formula.
fn safe(text: &str) -> String {
    if text.starts_with(FORMULA) {
        format!("'{text}")
    } else {
        text.to_owned()
    }
}

/// The exact decimal form of `number / 2^bits / 10^decimals`.
fn exact(number: i128, bits: u32, decimals: u32) -> String {
    let size = number.unsigned_abs();
    let one = 1_u128 << bits;
    let mut digits = (size / one).to_string();
    let mut rest = size % one;
    let mut places = usize::try_from(decimals).unwrap_or(usize::MAX);
    while rest > 0 {
        rest *= 10;
        digits.push(char::from(b'0' + u8::try_from(rest / one).unwrap_or(0)));
        rest %= one;
        places += 1;
    }
    if digits.len() <= places {
        digits.insert_str(0, &"0".repeat(places + 1 - digits.len()));
    }
    let (whole, part) = digits.split_at(digits.len() - places);
    let part = part.trim_end_matches('0');
    let sign = if number < 0 { "-" } else { "" };
    if part.is_empty() {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{part}")
    }
}

fn both(sums: Option<&Sums>, field: &Field) -> [String; 2] {
    let decimals = u32::from(field.decimals);
    match sums {
        Some(sums) => [
            exact(sums.sum, sums.fraction_bits, decimals),
            exact(sums.squares, 2 * sums.fraction_bits, 2 * decimals),
        ],
        None => Default::default(),
    }
}

/// A moment in seconds since 1970 as the text of ISO 8601, in universal time.
fn moment(seconds: i64) -> String {
    Timestamp::from_second(seconds)
        .map_or_else(|_| seconds.to_string(), |moment| moment.to_string())
}

fn flag(value: bool) -> String {
    u8::from(value).to_string()
}

/// A cell with quotes around it when its text could end it.
fn quoted(text: &str) -> String {
    if text.contains(['"', ',', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

fn write(path: &Path, rows: impl Iterator<Item = Vec<String>>) -> Result<()> {
    let mut table = MARK.to_owned();
    for row in rows {
        let cells: Vec<String> = row.iter().map(|cell| quoted(cell)).collect();
        table.push_str(&cells.join(","));
        table.push_str("\r\n");
    }
    std::fs::write(path, table).map_err(|_| Fault::FileAccess)
}

fn segment_names(study: &Study) -> impl Iterator<Item = String> {
    study.segments.iter().map(|segment| safe(&segment.label))
}

fn safe_part(study: &Study, levels: &[usize], field: &Field) -> impl Iterator<Item = String> {
    let categories = part(study, levels, field).categories;
    categories
        .into_iter()
        .map(|category| safe(&category))
        .chain([safe(&field.label), safe(&field.unit)])
}

impl App {
    /// Writes a result to a table that a spreadsheet can open. A hidden part has empty cells.
    ///
    /// # Errors
    ///
    /// Fails when there is no result, or when the file cannot be written.
    pub async fn export_result(
        &self,
        study: &ProposalId,
        path: &Path,
        words: ResultWords,
    ) -> Result<()> {
        let (content, result) = self.found_result(study).await?;
        let head = std::iter::once(words.period)
            .chain(segment_names(&content))
            .chain([
                words.measure,
                words.unit,
                words.organizations,
                words.rows,
                words.all_rows,
                words.by_organization,
                words.deviation,
                words.own,
                words.own_rows,
            ])
            .collect();
        let known = fields(&content);
        let text = |number: Option<f64>| number.map(|number| number.to_string());
        let compared = compare(&content, &result);
        let rows = compared.iter().filter_map(|cell| {
            let field = known.get(cell.measure)?;
            let (group, own) = (cell.line.group, cell.line.own);
            let averages = group.and_then(|group| group.by_organization);
            let numbers = [
                group.map(|group| group.organizations.to_string()),
                group.map(|group| group.rows.to_string()),
                text(group.and_then(|group| Some(group.all_rows?.mean))),
                text(averages.map(|spread| spread.mean)),
                text(averages.and_then(|spread| spread.deviation)),
                text(own.map(|own| own.average)),
                own.map(|own| own.rows.to_string()),
            ];
            let row = std::iter::once(cell.line.period.to_string())
                .chain(safe_part(&content, &cell.levels, field))
                .chain(numbers.map(Option::unwrap_or_default));
            Some(row.collect())
        });
        write(path, std::iter::once(head).chain(rows))
    }

    /// Writes every number that left this computer for a study, exactly and before its protection.
    ///
    /// # Errors
    ///
    /// Fails when nothing left, or when the file cannot be written.
    pub async fn export_numbers(
        &self,
        study: &ProposalId,
        path: &Path,
        words: NumbersWords,
    ) -> Result<()> {
        let sent = self.desk().await?.runtime.disclosure(study).await?;
        let sent = sent.ok_or(Fault::Unknown)?;
        let known_study = self.study(study).await?;
        let content = &sent.study;
        let moments = || sent.sums.iter().map(|sum| sum.moment);
        // Each line says everything about itself, so that nobody needs the app to understand the file.
        let record = [
            study.to_string(),
            safe(&content.title),
            safe(&known_study.group_name),
            safe(&known_study.server),
            moments().min().map(moment).unwrap_or_default(),
            moments().max().map(moment).unwrap_or_default(),
        ];
        let head = [
            words.study,
            words.title,
            words.group,
            words.server,
            words.first_sent,
            words.last_sent,
            words.period,
        ]
        .into_iter()
        .chain(segment_names(content))
        .chain([
            words.measure,
            words.unit,
            words.counted,
            words.has_data,
            words.rows,
            words.sum,
            words.squares,
            words.average,
            words.average_square,
        ])
        .collect();
        let known = fields(content);
        let rows = sent.cells.iter().filter_map(|cell| {
            let field = known.get(cell.measure)?;
            let values = cell.values.as_ref();
            let row = record
                .iter()
                .cloned()
                .chain([cell.period.to_string()])
                .chain(safe_part(content, &cell.levels, field))
                .chain([
                    flag(cell.has_data),
                    values
                        .map(|values| flag(values.has_data))
                        .unwrap_or_default(),
                    values
                        .map(|values| values.rows.to_string())
                        .unwrap_or_default(),
                ])
                .chain(both(
                    values.and_then(|values| values.all_rows.as_ref()),
                    field,
                ))
                .chain(both(
                    values.and_then(|values| values.by_organization.as_ref()),
                    field,
                ));
            Some(row.collect())
        });
        write(path, std::iter::once(head).chain(rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exported_number_is_exact() {
        assert_eq!(exact(12_345, 0, 2), "123.45");
        assert_eq!(exact(-5, 0, 2), "-0.05");
        assert_eq!(exact(-1200, 0, 2), "-12");
        assert_eq!(exact(0, 40, 6), "0");
        assert_eq!(exact(3, 1, 1), "0.15");
        assert_eq!(exact(1, 4, 0), "0.0625");
        let largest = 1_000_000_000_000_000_i128 << 40;
        assert_eq!(exact(largest, 40, 0), "1000000000000000");
        assert_eq!(exact((1 << 80) + 1, 80, 0).len(), 82);
    }

    #[test]
    fn a_name_of_another_organization_never_becomes_a_formula() {
        for text in ["=HYPERLINK(\"x\")", "+1", "-1", "@SUM(A1)", "\t=1"] {
            assert!(safe(text).starts_with('\''));
        }
        assert_eq!(safe("Hotels - north"), "Hotels - north");
    }

    #[test]
    fn a_moment_has_its_time_zone() {
        assert_eq!(moment(1_798_675_200), "2026-12-31T00:00:00Z");
    }

    #[test]
    fn a_name_never_ends_its_cell() {
        assert_eq!(quoted("Food, fresh"), "\"Food, fresh\"");
        assert_eq!(quoted("The \"best\""), "\"The \"\"best\"\"\"");
        assert_eq!(quoted("Food"), "Food");
    }
}
