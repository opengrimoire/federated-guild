//! From a file and its mapping to the rows of a study, with everything that a person must confirm.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use guild_compute::{Row, Sources};
use guild_study::{Period, RowUnit, Segment, Study};
use jiff::ToSpan;
use jiff::civil::Date;
use serde::Serialize;

use crate::dates::DateOrder;
use crate::decimal::Mark;
use crate::file::{ColumnRef, DataFile};
use crate::finding::{Finding, Need, Rows};
use crate::grid::Cell;
use crate::mapping::{Mapping, Readings, Saved, SegmentLink, Shape};
use crate::prepare::{self, Record};
use crate::survey::{Days, Example, cell_text};

mod dates;
mod numbers;
mod table;

/// Texts without a category in one message.
const SHOWN_TEXTS: usize = 50;
/// Days without data that are usual in a period, for example a holiday.
const USUAL_PAUSE: i32 = 7;
/// Days without data that are usual at the end of a week.
const WEEKEND: i32 = 2;
/// A file with rows only on some days has longer pauses. This many usual gaps are still a normal pause.
const USUAL_GAPS: i32 = 3;

/// What happened with the rows of the file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    /// Rows with content after the names.
    pub rows: usize,
    /// Rows that the study uses.
    pub used: usize,
    /// Rows that look like totals.
    pub totals: usize,
    /// Rows that are equal to an earlier one.
    pub equal: usize,
    /// Rows without a date.
    pub without_date: usize,
    /// Rows that a filter leaves out.
    pub filtered: usize,
    /// Rows with a text that the person left out of the categories.
    pub other_categories: usize,
    /// Rows of other periods.
    pub other_periods: usize,
    /// The days of the rows with a date.
    pub days: Option<Days>,
    /// The decimal mark of each field that has one.
    pub marks: BTreeMap<String, Mark>,
    /// The order of the numbers of a date, when it matters.
    pub order: Option<DateOrder>,
}

/// The file, connected with a study. Its findings cannot be changed, because the rows need an answer to each of them.
pub struct Connection {
    report: Report,
    findings: Vec<Finding>,
    prepared: Option<Prepared>,
}

/// Rows that a person confirmed. This is the only way from a file to a study.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Prepared {
    /// The rows in the terms of the study.
    pub rows: Vec<Row>,
    /// What the history compares between studies.
    pub sources: Sources,
    /// The connection to keep for the next file.
    pub saved: Saved,
}

impl Connection {
    /// What happened with the rows.
    pub fn report(&self) -> &Report {
        &self.report
    }

    /// What the person must change, confirm or know, in this order.
    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    /// Gives the rows when the person confirmed every finding that needs it, exactly as it is now.
    ///
    /// # Errors
    ///
    /// Returns the findings that are still open.
    pub fn confirm(self, confirmed: &[Finding]) -> Result<Prepared, Vec<Finding>> {
        let open: Vec<Finding> = self
            .findings
            .into_iter()
            .filter(|finding| match finding.need() {
                Need::Change => true,
                Need::Confirm => !confirmed.contains(finding),
                Need::Nothing => false,
            })
            .collect();
        match self.prepared {
            Some(prepared) if open.is_empty() => Ok(prepared),
            _ => Err(open),
        }
    }
}

/// Connects a file with a study. It changes nothing in the file and never stops at the first problem, so that a person sees all of them.
///
/// `earlier` is the file of the saved connection that the mapping comes from.
pub fn connect(
    file: &DataFile,
    study: &Study,
    mapping: &Mapping,
    earlier: Option<&Shape>,
) -> Connection {
    let mut work = Work {
        file,
        study,
        mapping,
        report: Report::default(),
        readings: Readings::default(),
        findings: Vec::new(),
        has_better_order: false,
        shape: Shape::of(file, mapping),
        earlier,
    };
    let prepared = work.run();
    work.findings.sort_by_key(Finding::need);
    let blocked = work
        .findings
        .iter()
        .any(|finding| finding.need() == Need::Change);
    Connection {
        report: work.report,
        findings: work.findings,
        prepared: prepared.filter(|_| !blocked),
    }
}

struct Work<'a> {
    file: &'a DataFile,
    study: &'a Study,
    mapping: &'a Mapping,
    report: Report,
    readings: Readings,
    findings: Vec<Finding>,
    /// Whether another order of the dates puts many more rows inside the study.
    has_better_order: bool,
    /// What this file looks like.
    shape: Shape,
    earlier: Option<&'a Shape>,
}

/// Counts rows with the same problem and keeps the first one.
#[derive(Default)]
struct Counter {
    count: usize,
    first: Option<Example>,
}

impl Counter {
    fn add(&mut self, example: impl FnOnce() -> Example) {
        self.count += 1;
        self.first.get_or_insert_with(example);
    }

    fn rows(self, of: usize) -> Option<Rows> {
        Some(Rows {
            count: self.count,
            of,
            first: self.first?,
        })
    }
}

/// How to read the category of one segment.
enum Categories<'a> {
    Constant(usize),
    Column {
        place: usize,
        /// The position of the category of each text.
        levels: HashMap<&'a str, Option<usize>>,
    },
}

impl<'a> Work<'a> {
    fn find(&mut self, column: &ColumnRef) -> Option<usize> {
        let place = self.file.column(column);
        if place.is_none() {
            let column = column.clone();
            self.findings.push(Finding::MissingColumn { column });
        }
        place
    }

    fn run(&mut self) -> Option<Prepared> {
        self.shape();
        let all: Vec<usize> = self
            .file
            .rows()
            .filter(|&row| !self.file.is_blank(row))
            .collect();
        self.report.rows = all.len();
        let rows = self.without_totals(all);
        let rows = self.without_equal(rows);
        let rows = self.filtered(rows);
        self.cancelled(&rows);
        // Every part looks at the file even when another one failed, so that all problems show at once.
        let dates = self.dates(&rows);
        let numbers = self.numbers(&rows);
        let categories = self.categories(&rows);
        let (dates, numbers, categories) = (dates?, numbers?, categories?);

        let mut records = Vec::with_capacity(rows.len());
        let mut others = Counter::default();
        for (&row, date) in rows.iter().zip(dates) {
            let Some(date) = date else { continue };
            let levels: Option<Vec<usize>> = categories
                .iter()
                .map(|segment| self.category(segment, row))
                .collect();
            match levels {
                None => self.report.other_categories += 1,
                Some(levels) => {
                    if prepare::period(self.study, date).is_none() {
                        others.add(|| Example::new(self.file, row, Cell::Date(date)));
                    }
                    records.push(Record {
                        date,
                        levels,
                        values: numbers
                            .iter()
                            .zip(&self.study.fields)
                            .map(|(numbers, field)| self.number(numbers, field, row))
                            .collect(),
                    });
                }
            }
        }
        self.report.other_periods = others.count;
        if let Some(rows) = others.rows(records.len()) {
            let is_doubtful = self.has_better_order;
            self.findings
                .push(Finding::OtherPeriods { rows, is_doubtful });
        }
        self.report.days = Days::of(records.iter().map(|record| record.date));
        self.periods(&records);
        self.check_sizes(&records);
        let rows = self.check_values(prepare::rows(self.study, &records));
        self.report.used = records.len() - self.report.other_periods;
        if rows.is_empty() {
            let days = self.report.days;
            self.findings.push(Finding::NoRows { days });
        }
        let max = self.study.rules.max_rows;
        if rows.len() > max as usize {
            let count = rows.len();
            self.findings.push(Finding::TooManyRows { count, max });
        }
        let readings = std::mem::take(&mut self.readings);
        let sources = self.mapping.sources(self.study, readings)?;
        let saved = Saved::new(self.mapping.clone(), std::mem::take(&mut self.shape));
        Some(Prepared {
            rows,
            sources,
            saved,
        })
    }

    fn categories(&mut self, rows: &[usize]) -> Option<Vec<Categories<'a>>> {
        let study = self.study;
        let segments = study.segments.iter();
        // Look at every segment before the first failure stops the work.
        let categories: Vec<_> = segments
            .map(|segment| self.segment(segment, rows))
            .collect();
        categories.into_iter().collect()
    }

    fn segment(&mut self, segment: &Segment, rows: &[usize]) -> Option<Categories<'a>> {
        let position = |id: &str| segment.levels.iter().position(|level| level.id == id);
        let mapping = self.mapping;
        let (column, texts) = match mapping.segments.get(&segment.id) {
            Some(SegmentLink::Column { column, texts }) => (column, texts),
            Some(SegmentLink::Constant { level }) if position(level).is_some() => {
                return position(level).map(Categories::Constant);
            }
            _ => {
                let target = segment.id.clone();
                self.findings.push(Finding::NoSource { target });
                return None;
            }
        };
        let place = self.find(column)?;
        let Some(found) = self.texts(rows, place) else {
            let column = column.clone();
            self.findings.push(Finding::TooManyTexts { column });
            return None;
        };
        // A category that the study does not have any more is as unknown as a new text.
        let levels: HashMap<&str, Option<usize>> = texts
            .iter()
            .filter_map(|(text, level)| {
                let level = match level {
                    Some(id) => Some(position(id)?),
                    None => None,
                };
                Some((text.as_str(), level))
            })
            .collect();
        let (texts, count) = unknown(found, |text| levels.contains_key(text));
        if count > 0 {
            self.findings.push(Finding::UnknownTexts {
                segment: segment.id.clone(),
                texts,
                count,
            });
        }
        Some(Categories::Column { place, levels })
    }

    fn category(&self, segment: &Categories<'_>, row: usize) -> Option<usize> {
        match segment {
            Categories::Constant(level) => Some(*level),
            Categories::Column { place, levels } => {
                let text = cell_text(self.file.cell(row, *place));
                *levels.get(text.as_str())?
            }
        }
    }

    /// Looks for periods of the study without rows, or with too many days without a row.
    fn periods(&mut self, records: &[Record]) {
        let days: BTreeSet<Date> = records.iter().map(|record| record.date).collect();
        let mut found: BTreeMap<Period, Vec<Date>> = BTreeMap::new();
        for &day in &days {
            if let Some(period) = prepare::period(self.study, day) {
                found.entry(period).or_default().push(day);
            }
        }
        if found.is_empty() {
            return;
        }
        let count = i32::try_from(self.study.period_count()).unwrap_or(i32::MAX);
        let periods: Vec<Period> = (0..count)
            .map(|place| self.study.first_period.plus(place))
            .filter(|period| !found.contains_key(period))
            .collect();
        if !periods.is_empty() {
            self.findings.push(Finding::EmptyPeriods { periods });
        }
        let mut gaps: Vec<i32> = days
            .iter()
            .zip(days.iter().skip(1))
            .map(|(&one, &next)| days_between(one, next))
            .collect();
        gaps.sort_unstable();
        // One day says nothing about how often the file has rows.
        let Some(&usual) = gaps.get(gaps.len() / 2) else {
            return;
        };
        let last = days.last().copied();
        for (period, days) in found {
            let Some(empty) = self.longest_pause(period, &days, usual * USUAL_GAPS, last) else {
                continue;
            };
            self.findings.push(Finding::PartialPeriod { period, empty });
        }
    }

    /// The most days without a row in a period, when they are more than a usual pause.
    fn longest_pause(
        &self,
        period: Period,
        days: &[Date],
        usual: i32,
        last: Option<Date>,
    ) -> Option<Days> {
        let is_week = self.study.row == RowUnit::Week;
        // A week belongs to the period of its Monday, so the period also starts and ends with one.
        let border = |day: Date| {
            let forward = if is_week {
                (7 - day.weekday().to_monday_zero_offset()) % 7
            } else {
                0
            };
            day.saturating_add(i64::from(forward).days())
        };
        let start = border(period.plus(-1).end()?);
        let end = border(period.end()?);
        let before = start.saturating_sub(1.days());
        let borders = [before]
            .into_iter()
            .chain(days.iter().copied())
            .chain([end]);
        let nexts = days.iter().copied().chain([end]);
        let pauses = borders.zip(nexts).filter(|&(from, to)| {
            // A file that ends inside a week makes its last row too small.
            let ends_file = is_week && to == end && Some(from) == last;
            let pause = if ends_file { WEEKEND } else { USUAL_PAUSE };
            days_between(from, to) - 1 > pause.max(usual)
        });
        let (from, to) = pauses.max_by_key(|&(from, to)| days_between(from, to))?;
        Some(Days {
            first: from.saturating_add(1.days()),
            last: to.saturating_sub(1.days()),
        })
    }
}

fn days_between(from: Date, to: Date) -> i32 {
    from.until(to).map_or(0, |span| span.get_days())
}

/// The texts that are not known, the ones with more rows first, and how many they are.
fn unknown(
    texts: BTreeMap<String, usize>,
    is_known: impl Fn(&str) -> bool,
) -> (Vec<(String, usize)>, usize) {
    let mut texts: Vec<_> = texts
        .into_iter()
        .filter(|(text, _)| !is_known(text))
        .collect();
    let count = texts.len();
    texts.sort_by_key(|(_, rows)| std::cmp::Reverse(*rows));
    texts.truncate(SHOWN_TEXTS);
    (texts, count)
}

#[cfg(test)]
mod tests;
