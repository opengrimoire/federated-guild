//! Files that a person can open in another program or keep as a record.

use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::Path;

use guild_compute::Sums;
use guild_secagg::system_random;
use guild_study::{Field, Study};
use jiff::Timestamp;
use rand_core::Rng;
use serde::Deserialize;

use crate::numbers::{compare, fields, part};
use crate::{App, Fault, Result};
use guild_protocol::ProposalId;

/// With this mark, spreadsheets read the letters of the file correctly.
const MARK: &str = "\u{feff}";
/// The rights of an exported file where the system has such rights: only its owner reads and writes it.
#[cfg(unix)]
const PRIVATE: u32 = 0o600;
/// A text that begins with one of these can be a formula in a spreadsheet.
const FORMULA: [char; 6] = ['=', '+', '-', '@', '\t', '\r'];
/// Some spreadsheets divide a line at one of these and not at the comma, so a formula can also begin after them.
const DIVIDERS: [char; 2] = [';', '\t'];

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
    /// The own average minus the one of the organizations.
    pub difference: String,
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

/// A text of another person can never start a formula, also not in a spreadsheet that divides the line at another sign.
fn safe(text: &str) -> String {
    let mut safe = String::with_capacity(text.len() + 1);
    let mut starts = true;
    for letter in text.chars() {
        if starts && FORMULA.contains(&letter) {
            safe.push('\'');
        }
        safe.push(letter);
        starts = DIVIDERS.contains(&letter);
    }
    safe
}

/// The exact decimal form of `number / 10^decimals`.
fn exact(number: i128, decimals: u32) -> String {
    let mut digits = number.unsigned_abs().to_string();
    let places = usize::try_from(decimals).unwrap_or(usize::MAX);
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
    let Some(sums) = sums else {
        return Default::default();
    };
    let decimals = u32::from(field.decimals) + sums.more_decimals;
    [exact(sums.sum, decimals), exact(sums.squares, 2 * decimals)]
}

/// More decimals than the field has. An average needs a few of them, and the other ones of the machine say nothing.
const MORE_DECIMALS: usize = 2;

/// A number of a result, to calculate with it in a spreadsheet.
#[derive(Clone, Copy)]
struct Rounded {
    value: f64,
    decimals: usize,
}

impl Rounded {
    fn new(value: f64, field: &Field) -> Self {
        let decimals = usize::from(field.decimals) + MORE_DECIMALS;
        // The text is the only exact way to round to decimals.
        let value = format!("{value:.decimals$}").parse().unwrap_or(value);
        Self { value, decimals }
    }

    /// The difference of the two numbers that the person sees in the table.
    fn minus(self, other: Self) -> Self {
        Self {
            value: self.value - other.value,
            ..self
        }
    }

    fn text(self) -> String {
        let text = format!("{:.*}", self.decimals, self.value);
        let text = text.trim_end_matches('0').trim_end_matches('.');
        if text == "-0" { "0" } else { text }.to_owned()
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
    replace(path, table.as_bytes()).map_err(|_| Fault::FileAccess)
}

/// Writes a complete file under another name first, so an error never damages the file that the person chose to replace.
///
/// The other name is random and must be new. So the numbers never go through a link that somebody put in the folder, and only this person can read the file.
fn replace(path: &Path, content: &[u8]) -> std::io::Result<()> {
    let mut name = path.file_name().ok_or(ErrorKind::InvalidInput)?.to_owned();
    name.push(format!(".{:08x}.part", system_random().next_u32()));
    let draft = path.with_file_name(name);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, PRIVATE);
    let written = options.open(&draft).and_then(|mut file| {
        file.write_all(content)?;
        file.sync_all()
    });
    let done = written.and_then(|()| std::fs::rename(&draft, path));
    if done.is_err() {
        // The first error is the one to report.
        let _ = std::fs::remove_file(&draft);
    }
    done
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
        let known = fields(&content);
        let compared = compare(&content, &result);
        let has_all_rows = compared.iter().any(|cell| {
            let group = cell.line.group;
            group.is_some_and(|group| group.all_rows.is_some())
        });
        let head = std::iter::once(words.period)
            .chain(segment_names(&content))
            .chain([words.measure, words.unit, words.organizations, words.rows])
            .chain(has_all_rows.then_some(words.all_rows))
            .chain([
                words.by_organization,
                words.deviation,
                words.own,
                words.difference,
                words.own_rows,
            ])
            .collect();
        let rows = compared.iter().filter_map(|cell| {
            let field = known.get(cell.measure)?;
            let (group, own) = (cell.line.group, cell.line.own);
            let averages = group.and_then(|group| group.by_organization);
            let rounded = |number: Option<f64>| number.map(|number| Rounded::new(number, field));
            let all_rows = rounded(group.and_then(|group| Some(group.all_rows?.mean)));
            let average = rounded(averages.map(|spread| spread.mean));
            let own_average = rounded(own.map(|own| own.average));
            let difference = own_average
                .zip(average)
                .map(|(own, group)| own.minus(group));
            let numbers = [
                group.map(|group| group.organizations.to_string()),
                group.map(|group| group.rows.to_string()),
            ]
            .into_iter()
            .chain(has_all_rows.then(|| all_rows.map(Rounded::text)))
            .chain([
                average.map(Rounded::text),
                rounded(averages.and_then(|spread| spread.deviation)).map(Rounded::text),
                own_average.map(Rounded::text),
                difference.map(Rounded::text),
                own.map(|own| own.rows.to_string()),
            ]);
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
        assert_eq!(exact(12_345, 2), "123.45");
        assert_eq!(exact(-5, 2), "-0.05");
        assert_eq!(exact(-1200, 2), "-12");
        assert_eq!(exact(0, 6), "0");
        let largest = 10_i128.pow(32) + 1;
        assert_eq!(exact(largest, 14), "1000000000000000000.00000000000001");
    }

    #[test]
    fn a_result_has_only_useful_decimals_and_its_difference_adds_up() {
        let mut field = crate::samples::study().fields.remove(0);
        let number = |value, field: &Field| Rounded::new(value, field);
        assert_eq!(number(101.123_456, &field).text(), "101.1235");
        assert_eq!(number(-0.000_01, &field).text(), "0");
        assert_eq!(number(1200.0, &field).text(), "1200");
        field.decimals = 0;
        let (own, group) = (number(6.504, &field), number(6.996, &field));
        assert_eq!((own.text(), group.text()), ("6.5".into(), "7".into()));
        assert_eq!(own.minus(group).text(), "-0.5");
    }

    #[test]
    fn a_table_replaces_a_file_only_when_it_is_complete() {
        let place = crate::testing::Folder::new();
        let path = place.0.join("table.csv");
        replace(&path, b"first").unwrap();
        replace(&path, b"second").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"second");
        // A folder with this name cannot be replaced, and no part of the table stays.
        let folder = place.0.join("folder");
        std::fs::create_dir_all(folder.join("inside")).unwrap();
        assert!(replace(&folder, b"third").is_err());
        assert_eq!(std::fs::read_dir(&place.0).unwrap().count(), 2);
    }

    #[test]
    fn a_name_of_another_organization_never_becomes_a_formula() {
        for text in ["=HYPERLINK(\"x\")", "+1", "-1", "@SUM(A1)", "\t=1"] {
            assert!(safe(text).starts_with('\''));
        }
        assert_eq!(safe("Hotels - north"), "Hotels - north");
    }

    /// Where a spreadsheet divides the line at a semicolon or a tab, the text after it is a cell of its own.
    #[test]
    fn attack_a_formula_behind_the_divider_of_another_spreadsheet() {
        let safe_text = safe("A;=cmd|'/C calc'!A0;B");
        assert_eq!(safe_text, "A;'=cmd|'/C calc'!A0;B");
        assert_eq!(safe("a\t@SUM(A1)"), "a\t'@SUM(A1)");
        assert_eq!(safe("Hotels; north"), "Hotels; north");
    }

    /// Somebody who can write in the folder puts links there, at the name of the table and at a name that the draft could have.
    #[cfg(unix)]
    #[test]
    fn attack_an_exported_table_with_links_in_its_folder() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let place = crate::testing::Folder::new();
        let (path, other) = (place.0.join("table.csv"), place.0.join("other.txt"));
        std::fs::write(&other, b"other").unwrap();
        symlink(&other, &path).unwrap();
        let guess = format!("table.csv.{}.part", std::process::id());
        symlink(place.0.join("stolen.txt"), place.0.join(guess)).unwrap();
        replace(&path, b"numbers").unwrap();
        assert_eq!(std::fs::read(&other).unwrap(), b"other");
        assert!(!place.0.join("stolen.txt").exists());
        let table = std::fs::symlink_metadata(&path).unwrap();
        assert!(table.is_file());
        // Only the person reads the numbers, also on a computer with other accounts.
        assert_eq!(table.permissions().mode() & 0o777, PRIVATE);
        assert_eq!(std::fs::read(&path).unwrap(), b"numbers");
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
