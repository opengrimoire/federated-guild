//! The numbers of each field.

use std::collections::BTreeSet;

use guild_compute::{Answers, Row};
use guild_study::{Combine, Field, RowUnit};

use super::{Counter, Work};
use crate::decimal::{Decimal, Factor, Mark, NumberText};
use crate::file::ColumnRef;
use crate::finding::Finding;
use crate::mapping::{Dash, FieldShape, NumberSource};
use crate::prepare::{Amount, GUARD, Record};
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
            .filter_map(|look| look.survey.mark().or(look.chosen))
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
        let mark = self.mark(field, &look, shared, rows)?;
        if look.survey.mark().is_some() || look.survey.doubtful().is_some() {
            self.report.marks.insert(field.id.clone(), mark);
        }
        let shape = FieldShape {
            doubtful: look.survey.doubtful_mark(),
            size: None,
        };
        self.shape.fields.insert(field.id.clone(), shape);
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

    /// Decides what separates the decimals. Only a proof or a person can decide it, and a person cannot decide against a proof.
    fn mark(
        &mut self,
        field: &Field,
        look: &Look<'_>,
        shared: Option<Mark>,
        rows: &[usize],
    ) -> Option<Mark> {
        let survey = &look.survey;
        let doubtful = survey.doubtful();
        let mut mixed = |point: &Example, comma: &Example| {
            self.findings.push(Finding::MixedNumbers {
                field: field.id.clone(),
                point: point.clone(),
                comma: comma.clone(),
            });
            None
        };
        match (&survey.point, &survey.comma) {
            (Some(point), Some(comma)) => return mixed(point, comma),
            (Some(point), None) => match doubtful {
                Some(other) if look.chosen == Some(Mark::Comma) => return mixed(point, other),
                _ => return Some(Mark::Point),
            },
            (None, Some(comma)) => match doubtful {
                Some(other) if look.chosen == Some(Mark::Point) => return mixed(other, comma),
                _ => return Some(Mark::Comma),
            },
            (None, None) => {}
        }
        let Some(example) = doubtful else {
            return Some(look.chosen.or(shared).unwrap_or(Mark::Point));
        };
        if look.chosen.is_some() {
            return look.chosen;
        }
        if let (Some(point), Some(comma)) = (&survey.doubtful_point, &survey.doubtful_comma) {
            return mixed(point, comma);
        }
        // Another column can decide, except when it gives this one more decimals than the study has.
        let mark = shared.filter(|&mark| self.fits_decimals(field, look, mark, rows));
        if mark.is_none() {
            self.findings.push(Finding::UnclearNumbers {
                field: field.id.clone(),
                example: example.clone(),
            });
        }
        mark
    }

    /// Whether no doubtful number of a column needs rounding with a mark.
    fn fits_decimals(&self, field: &Field, look: &Look<'_>, mark: Mark, rows: &[usize]) -> bool {
        let mut numbers = rows.iter().filter_map(|&row| {
            match NumberCell::read(self.file.cell(row, look.place)) {
                NumberCell::Text(number) if number.is_ambiguous() => Some(number),
                _ => None,
            }
        });
        let digit = 10_i128.pow(GUARD);
        numbers.all(|number: NumberText| {
            let value = number.with(mark);
            let value = value.and_then(|value| value.scaled(look.factor, precision(field)));
            value.is_some_and(|value| value % digit == 0)
        })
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
        let name = look.column.name.as_deref().unwrap_or_default();
        let of_study = format!("{} {}", field.unit, field.label);
        let wanted = units::of(&of_study);
        let mut found = units::of(name);
        found.extend(&survey.tags);
        let strange = units::strange(&found, &wanted);
        // A factor changes the size of a number and not its currency, so this question stays with a factor.
        if survey.tags.len() < 2 && !strange.is_empty() {
            self.findings.push(Finding::OtherUnit {
                field: field_id(),
                unit: strange.join(", "),
            });
        }
        if *look.factor != Factor::default() {
            // The person already changed the size.
            return;
        }
        let (largest, size) = self.largest(look, rows).unwrap_or_default();
        let power = units::power(name) - units::power(&of_study);
        let factor = if power == 0 {
            let is_percent = wanted.contains("%") && !survey.tags.contains("%");
            let has_large = field.max >= 10 * 10_i64.pow(u32::from(field.decimals));
            let is_part = is_percent && has_large && (1..=LARGEST_PART).contains(&size);
            is_part.then(|| PERCENT.to_owned())
        } else {
            Some(units::factor(power))
        };
        if let Some(factor) = factor {
            self.findings.push(Finding::Factor {
                field: field_id(),
                factor,
                largest,
            });
        }
    }

    /// The largest number of a column without its sign, as a text and in units of [`LARGEST_DECIMALS`].
    fn largest(&self, look: &Look<'_>, rows: &[usize]) -> Option<(String, i128)> {
        let mark = look.survey.mark().or(look.chosen);
        let numbers = rows.iter().filter_map(|&row| {
            let number = match NumberCell::read(self.file.cell(row, look.place)) {
                NumberCell::Exact(number) => number,
                NumberCell::Text(number) => number.with(mark.unwrap_or(Mark::Point))?,
                _ => return None,
            };
            number.scaled(look.factor, LARGEST_DECIMALS)
        });
        let largest = numbers.map(i128::abs).max()?;
        Some((show(largest, LARGEST_DECIMALS), largest))
    }

    /// The value of a field in one row.
    pub(super) fn number(
        &self,
        numbers: &Numbers<'_>,
        field: &Field,
        row: usize,
    ) -> Option<Amount> {
        let Numbers::Column {
            place,
            mark,
            factor,
            dash,
        } = numbers
        else {
            return Some(Amount::from_units(10_i64.pow(u32::from(field.decimals))));
        };
        let number: Decimal = match NumberCell::read(self.file.cell(row, *place)) {
            NumberCell::Exact(number) => number,
            NumberCell::Text(number) => number.with(*mark)?,
            NumberCell::Dash if *dash == Some(Dash::Zero) => return Some(Amount::from_units(0)),
            NumberCell::Dash | NumberCell::Missing | NumberCell::Wrong => return None,
        };
        let negative = number.is_negative();
        let value = number.scaled(factor, precision(field));
        Some(value.map_or(Amount::TooLarge { negative }, Amount::Exact))
    }

    /// Compares the size of the values with the file that the person confirmed before. A saved factor or mark is wrong when a program starts to write another unit.
    pub(super) fn check_sizes(&mut self, records: &[Record]) {
        let study = self.study;
        for (place, field) in study.fields.iter().enumerate() {
            let Some(shape) = self.shape.fields.get_mut(&field.id) else {
                continue;
            };
            let mut values: Vec<i128> = records
                .iter()
                .filter_map(|record| match record.values[place]? {
                    Amount::Exact(value) if value != 0 => Some(value.abs()),
                    _ => None,
                })
                .collect();
            values.sort_unstable();
            let Some(&usual) = values.get(values.len() / 2) else {
                continue;
            };
            let power = |number: u32| i32::try_from(number).unwrap_or(i32::MAX);
            let size = power(usual.ilog10()) - power(precision(field));
            shape.size = Some(size);
            let link = self.mapping.fields.get(&field.id);
            let earlier = self
                .earlier
                .filter(|_| link.is_some_and(|link| link.fits(field)));
            let earlier = earlier.and_then(|earlier| earlier.fields.get(&field.id)?.size);
            let (Some(earlier), Some(&largest)) = (earlier, values.last()) else {
                continue;
            };
            if size.abs_diff(earlier) >= CHANGED_SIZE {
                self.findings.push(Finding::ChangedSize {
                    field: field.id.clone(),
                    is_larger: size > earlier,
                    largest: show(largest, precision(field)),
                });
            }
        }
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
                    largest: show(largest.into(), field.decimals.into()),
                });
            }
            if outside > 0 {
                self.findings.push(Finding::OutOfBounds {
                    field: field.id.clone(),
                    count: outside,
                    of: values.len(),
                    smallest: show(smallest.into(), field.decimals.into()),
                    largest: show(largest.into(), field.decimals.into()),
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

/// Powers of ten between two files that are never normal. Cents, percentages and thousands are at least two apart.
const CHANGED_SIZE: u32 = 2;

/// The decimals of an amount of a field.
fn precision(field: &Field) -> u32 {
    u32::from(field.decimals) + GUARD
}

/// Decimals of a number in a message.
const LARGEST_DECIMALS: u32 = 6;
/// Parts of one can be a little larger than one, for example an occupancy with extra beds. A larger number is already a percentage.
const LARGEST_PART: i128 = 2 * 10_i128.pow(LARGEST_DECIMALS);

/// A value with its decimals, without zeros at the end.
fn show(value: i128, decimals: u32) -> String {
    let decimals = decimals as usize;
    let digits = format!("{:0>width$}", value.unsigned_abs(), width = decimals + 1);
    let (whole, part) = digits.split_at(digits.len() - decimals);
    let part = part.trim_end_matches('0');
    let sign = if value < 0 { "-" } else { "" };
    let point = if part.is_empty() { "" } else { "." };
    format!("{sign}{whole}{point}{part}")
}
