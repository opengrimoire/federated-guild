//! The numbers of each field.

use std::collections::BTreeSet;

use guild_compute::{Answers, Row};
use guild_study::{Combine, Field, RowUnit};

use super::{Counter, Work};
use crate::decimal::{Decimal, Factor, Mark};
use crate::file::ColumnRef;
use crate::finding::Finding;
use crate::mapping::{Dash, NumberSource};
use crate::survey::{Example, NumberCell, NumberSurvey};
use crate::units;

/// Factors between units that people mix up.
const FACTORS: [&str; 4] = ["1000", "0.001", "100", "0.01"];
/// Of one hundred values, how many must fit the limits to propose a factor.
const FITS: usize = 95;
/// A percentage that is written as a part of one needs this factor.
const PERCENT: &str = "100";
const THOUSAND: &str = "1000";

/// How to read the numbers of one field.
pub(super) enum Numbers<'a> {
    Rows,
    Column {
        place: usize,
        mark: Mark,
        factor: &'a Factor,
        dash: Option<Dash>,
    },
}

/// A column that a field uses, before its mark is known.
struct Look<'a> {
    column: &'a ColumnRef,
    place: usize,
    chosen: Option<Mark>,
    factor: &'a Factor,
    dash: Option<Dash>,
    survey: NumberSurvey,
}

impl<'a> Work<'a> {
    pub(super) fn numbers(&mut self, rows: &[usize]) -> Option<Vec<Numbers<'a>>> {
        let study = self.study;
        let mut used = BTreeSet::new();
        let looks: Vec<Option<Option<Look<'a>>>> = study
            .fields
            .iter()
            .map(|field| self.look(field, rows, &mut used))
            .collect();
        // One program wrote the file, so a column without a proof follows the others.
        let proved: Vec<Mark> = looks
            .iter()
            .flatten()
            .flatten()
            .filter_map(|look| look.chosen.or_else(|| look.survey.mark()))
            .collect();
        let shared = proved
            .first()
            .copied()
            .filter(|first| proved.iter().all(|mark| mark == first));
        let numbers: Vec<Option<Numbers<'a>>> = study
            .fields
            .iter()
            .zip(looks)
            .map(|(field, look)| match look? {
                None => Some(Numbers::Rows),
                Some(look) => self.column(field, look, shared, rows),
            })
            .collect();
        numbers.into_iter().collect()
    }

    /// Finds the column of a field. The inner `None` means that the rows are counted.
    fn look(
        &mut self,
        field: &Field,
        rows: &[usize],
        used: &mut BTreeSet<&'a ColumnRef>,
    ) -> Option<Option<Look<'a>>> {
        let mapping = self.mapping;
        let Some(link) = mapping.fields.get(&field.id) else {
            let target = field.id.clone();
            self.findings.push(Finding::NoSource { target });
            return None;
        };
        if !link.fits(field) {
            let field = field.id.clone();
            self.findings.push(Finding::ChangedField { field });
        }
        match &link.source {
            NumberSource::Rows if field.combine == Combine::Sum => Some(None),
            NumberSource::Rows => {
                // The average of a count of single rows is always one.
                let target = field.id.clone();
                self.findings.push(Finding::NoSource { target });
                None
            }
            NumberSource::Column {
                column,
                mark,
                factor,
                dash,
            } => {
                let place = self.find(column)?;
                if !used.insert(column) {
                    let column = column.clone();
                    self.findings.push(Finding::SameColumn { column });
                }
                Some(Some(Look {
                    column,
                    place,
                    chosen: *mark,
                    factor,
                    dash: *dash,
                    survey: NumberSurvey::new(self.file, rows, place),
                }))
            }
        }
    }

    fn column(
        &mut self,
        field: &Field,
        look: Look<'a>,
        shared: Option<Mark>,
        rows: &[usize],
    ) -> Option<Numbers<'a>> {
        self.units(field, &look, rows);
        if let (Some(example), None) = (&look.survey.dash, look.dash) {
            self.findings.push(Finding::Dashes {
                field: field.id.clone(),
                example: example.clone(),
            });
        }
        let mark = self.mark(field, &look, shared)?;
        let has_marks = [
            &look.survey.point,
            &look.survey.comma,
            &look.survey.ambiguous,
        ];
        if has_marks.into_iter().any(Option::is_some) {
            self.report.marks.insert(field.id.clone(), mark);
        }
        let answers = answers(&look, mark);
        self.readings.fields.insert(field.id.clone(), answers);
        let mut wrong = Counter::default();
        let mut missing = 0;
        for &row in rows {
            let cell = self.file.cell(row, look.place);
            let is_wrong = match NumberCell::read(cell) {
                NumberCell::Wrong => true,
                NumberCell::Text(number) => number.with(mark).is_none(),
                NumberCell::Missing => {
                    missing += 1;
                    false
                }
                NumberCell::Dash | NumberCell::Exact(_) => false,
            };
            if is_wrong {
                wrong.add(|| Example::new(self.file, row, cell));
            }
        }
        if let Some(rows) = wrong.rows(rows.len()) {
            let field = field.id.clone();
            self.findings.push(Finding::NotNumbers { field, rows });
        }
        if missing > 0 {
            self.findings.push(Finding::MissingValues {
                field: field.id.clone(),
                count: missing,
                of: rows.len(),
            });
        }
        Some(Numbers::Column {
            place: look.place,
            mark,
            factor: look.factor,
            dash: look.dash,
        })
    }

    /// Decides what separates the decimals. Only a proof or a person can decide it.
    fn mark(&mut self, field: &Field, look: &Look<'_>, shared: Option<Mark>) -> Option<Mark> {
        if look.chosen.is_some() {
            return look.chosen;
        }
        let survey = &look.survey;
        let field_id = || field.id.clone();
        if let (Some(point), Some(comma)) = (&survey.point, &survey.comma) {
            self.findings.push(Finding::MixedNumbers {
                field: field_id(),
                point: point.clone(),
                comma: comma.clone(),
            });
            return None;
        }
        if let Some(mark) = survey.mark() {
            return Some(mark);
        }
        let Some(example) = &survey.ambiguous else {
            return Some(shared.unwrap_or(Mark::Point));
        };
        // Another column can decide, except when it would give parts of something that the study counts in whole units.
        let is_whole = |mark| {
            let cell = crate::decimal::NumberText::read(&example.text);
            cell.and_then(|number| number.with(mark)?.whole()).is_some()
        };
        let mark = shared.filter(|&mark| field.decimals > 0 || is_whole(mark));
        if mark.is_none() {
            self.findings.push(Finding::UnclearNumbers {
                field: field_id(),
                example: example.clone(),
            });
        }
        mark
    }

    /// Compares what the file says about its unit with the unit of the study.
    fn units(&mut self, field: &Field, look: &Look<'_>, rows: &[usize]) {
        let survey = &look.survey;
        let field_id = || field.id.clone();
        if survey.tags.len() > 1 {
            let units = survey.tags.iter().map(|&tag| tag.to_owned()).collect();
            self.findings.push(Finding::MixedUnits {
                field: field_id(),
                units,
            });
        }
        if *look.factor != Factor::default() {
            // The person already changed the unit.
            return;
        }
        let name = look.column.name.as_deref().unwrap_or_default();
        let wanted = units::of(&format!("{} {}", field.unit, field.label));
        let mut found = units::of(name);
        found.extend(survey.tags.iter().filter(|&&tag| tag != "$"));
        if survey.tags.len() < 2 && !found.is_empty() && found.is_disjoint(&wanted) {
            let unit = found.iter().copied().collect::<Vec<_>>().join(", ");
            self.findings.push(Finding::OtherUnit {
                field: field_id(),
                unit,
            });
        }
        let largest = || self.largest(look, rows);
        let study_factor = units::factor(&format!("{} {}", field.unit, field.label));
        let factor = match units::factor(name) {
            Some(factor) if study_factor.is_none() => Some(factor),
            _ => {
                let is_percent = wanted.contains("%") && !survey.tags.contains("%");
                let one = 10_i64.pow(u32::from(field.decimals));
                let is_part = is_percent
                    && field.max >= 10 * one
                    && largest().is_some_and(|(_, value)| (1..=one).contains(&value));
                is_part.then_some(PERCENT)
            }
        };
        if let Some(factor) = factor {
            let largest = largest().map_or_else(String::new, |(text, _)| text);
            self.findings.push(Finding::Factor {
                field: field_id(),
                factor: factor.to_owned(),
                largest,
            });
        }
    }

    /// The largest number of a column without its sign, as a text and in units of the last digit of a percentage.
    fn largest(&self, look: &Look<'_>, rows: &[usize]) -> Option<(String, i64)> {
        let mark = look.chosen.or_else(|| look.survey.mark());
        let numbers = rows.iter().filter_map(|&row| {
            let number = match NumberCell::read(self.file.cell(row, look.place)) {
                NumberCell::Exact(number) => number,
                NumberCell::Text(number) => number.with(mark.unwrap_or(Mark::Point))?,
                _ => return None,
            };
            number.scaled(look.factor, LARGEST_DECIMALS)
        });
        let largest = numbers.map(i64::saturating_abs).max()?;
        Some((show(largest, LARGEST_DECIMALS), largest))
    }

    /// The value of a field in units of its last digit.
    pub(super) fn number(&self, numbers: &Numbers<'_>, field: &Field, row: usize) -> Option<i64> {
        let Numbers::Column {
            place,
            mark,
            factor,
            dash,
        } = numbers
        else {
            return Some(10_i64.pow(u32::from(field.decimals)));
        };
        let number: Decimal = match NumberCell::read(self.file.cell(row, *place)) {
            NumberCell::Exact(number) => number,
            NumberCell::Text(number) => number.with(*mark)?,
            NumberCell::Dash if *dash == Some(Dash::Zero) => return Some(0),
            NumberCell::Dash | NumberCell::Missing | NumberCell::Wrong => return None,
        };
        // A number that does not fit is outside every limit, so the check of the limits finds it.
        number.scaled(factor, field.decimals).or(Some(i64::MAX))
    }

    /// Compares the rows of the study with its limits. A value outside them becomes missing after the person confirms it.
    pub(super) fn check_values(&mut self, mut rows: Vec<Row>) -> Vec<Row> {
        let study = self.study;
        for (place, field) in study.fields.iter().enumerate() {
            let limits = field.min..=field.max;
            let values: Vec<i64> = rows.iter().filter_map(|row| row.values[place]).collect();
            let (Some(&smallest), Some(&largest)) = (values.iter().min(), values.iter().max())
            else {
                continue;
            };
            let outside = values
                .iter()
                .filter(|value| !limits.contains(value))
                .count();
            let factor = self.likely_factor(field, &values, outside);
            if let Some(factor) = factor {
                self.findings.push(Finding::Factor {
                    field: field.id.clone(),
                    factor: factor.to_owned(),
                    largest: show(largest, field.decimals),
                });
            }
            if outside > 0 {
                self.findings.push(Finding::OutOfBounds {
                    field: field.id.clone(),
                    count: outside,
                    of: values.len(),
                    smallest: show(smallest, field.decimals),
                    largest: show(largest, field.decimals),
                });
                for value in rows.iter_mut().map(|row| &mut row.values[place]) {
                    *value = value.filter(|value| limits.contains(value));
                }
            }
        }
        rows
    }

    /// A factor that probably repairs the unit of a field. The limits of the study are the only other numbers that this program knows.
    fn likely_factor(&self, field: &Field, values: &[i64], outside: usize) -> Option<&'static str> {
        let has_factor = self.findings.iter().any(
            |finding| matches!(finding, Finding::Factor { field: known, .. } if *known == field.id),
        );
        let link = self.mapping.fields.get(&field.id);
        let is_plain = link.is_some_and(|link| {
            matches!(&link.source, NumberSource::Column { factor, .. } if *factor == Factor::default())
        });
        if has_factor || !is_plain {
            return None;
        }
        let limits = i128::from(field.min)..=i128::from(field.max);
        if outside * 2 > values.len() {
            return FACTORS.into_iter().find(|text| {
                let (times, by): (i128, i128) = match text.split_once('.') {
                    Some((_, part)) => (1, 10_i128.pow(u32::try_from(part.len()).unwrap_or(0))),
                    None => (text.parse().unwrap_or(1), 1),
                };
                let fits = values
                    .iter()
                    .filter(|&&value| limits.contains(&(i128::from(value) * times / by)));
                fits.count() * 100 >= values.len() * FITS
            });
        }
        // Amounts in thousands are usual in reports. A single sale can be small in every study.
        let largest = values.iter().map(|value| i128::from(*value).abs()).max()?;
        let is_money = units::is_money(&field.unit);
        let is_small = largest > 0 && largest * 1000 <= i128::from(field.max);
        let is_grouped = self.study.row != RowUnit::Record;
        (is_money && is_grouped && is_small).then_some(THOUSAND)
    }
}

/// What the marks and the dashes of a column mean, for the ones that it has.
fn answers(look: &Look<'_>, mark: Mark) -> Answers {
    let role = |is_decimal| if is_decimal { "decimals" } else { "thousands" };
    let dash = look.dash.map(|dash| match dash {
        Dash::Zero => "zero",
        Dash::Missing => "missing",
    });
    let survey = &look.survey;
    let answers = [
        ("point", survey.has_point.then(|| role(mark == Mark::Point))),
        ("comma", survey.has_comma.then(|| role(mark == Mark::Comma))),
        ("dash", dash.filter(|_| survey.dash.is_some())),
    ];
    let known = answers
        .into_iter()
        .filter_map(|(doubt, answer)| Some((doubt.to_owned(), answer?.to_owned())));
    known.collect()
}

/// Decimals of a number in a message.
const LARGEST_DECIMALS: u8 = 6;

/// A value with its decimals, without zeros at the end.
fn show(value: i64, decimals: u8) -> String {
    let digits = format!(
        "{:0>width$}",
        value.unsigned_abs(),
        width = usize::from(decimals) + 1
    );
    let (whole, part) = digits.split_at(digits.len() - usize::from(decimals));
    let part = part.trim_end_matches('0');
    let sign = if value < 0 { "-" } else { "" };
    let point = if part.is_empty() { "" } else { "." };
    format!("{sign}{whole}{point}{part}")
}
