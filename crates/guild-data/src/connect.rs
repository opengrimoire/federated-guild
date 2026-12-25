//! From a file and its mapping to the rows of a study, with everything that a person must confirm.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use guild_compute::{Row, Sources};
use guild_study::{Period, Segment, Study};
use jiff::civil::Date;
use serde::Serialize;

use crate::dates::DateOrder;
use crate::decimal::Mark;
use crate::file::{ColumnRef, DataFile};
use crate::finding::{Finding, Need, Rows};
use crate::mapping::{Mapping, Readings, SegmentLink};
use crate::prepare::{self, Record};
use crate::survey::{Days, Example, cell_text};

mod dates;
mod numbers;
mod table;

/// Texts without a category in one message.
const SHOWN_TEXTS: usize = 50;
/// Days without data at the start or the end of a period that are usual, for example a holiday.
const USUAL_PAUSE: i32 = 7;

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

/// The file, connected with a study.
pub struct Connection {
    /// What happened with the rows.
    pub report: Report,
    /// What the person must change, confirm or know, in this order.
    pub findings: Vec<Finding>,
    prepared: Option<Prepared>,
}

/// Rows that a person confirmed. This is the only way from a file to a study.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared {
    /// The rows in the terms of the study.
    pub rows: Vec<Row>,
    /// What the history compares between studies.
    pub sources: Sources,
}

impl Connection {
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
pub fn connect(file: &DataFile, study: &Study, mapping: &Mapping) -> Connection {
    let mut work = Work {
        file,
        study,
        mapping,
        report: Report::default(),
        readings: Readings::default(),
        findings: Vec::new(),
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
        for (&row, date) in rows.iter().zip(dates) {
            let Some(date) = date else { continue };
            let levels: Option<Vec<usize>> = categories
                .iter()
                .map(|segment| self.category(segment, row))
                .collect();
            match levels {
                None => self.report.other_categories += 1,
                Some(levels) => records.push(Record {
                    date,
                    levels,
                    values: numbers
                        .iter()
                        .zip(&self.study.fields)
                        .map(|(numbers, field)| self.number(numbers, field, row))
                        .collect(),
                }),
            }
        }
        self.report.days = Days::of(records.iter().map(|record| record.date));
        self.periods(&records);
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
        Some(Prepared { rows, sources })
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

    /// Compares the days of the file with the periods of the study.
    fn periods(&mut self, records: &[Record]) {
        let (first, last) = (self.study.first_period, self.study.last_period);
        let period = |date| Period::containing(first.unit(), date);
        let mut found: BTreeSet<Period> = BTreeSet::new();
        let mut months: BTreeMap<(i16, i8), BTreeSet<Date>> = BTreeMap::new();
        for record in records {
            let period = period(record.date);
            if (first..=last).contains(&period) {
                found.insert(period);
            } else {
                self.report.other_periods += 1;
            }
            let month = (record.date.year(), record.date.month());
            months.entry(month).or_default().insert(record.date);
        }
        let (Some(days), false) = (self.report.days, found.is_empty()) else {
            return;
        };
        let count = i32::try_from(self.study.period_count()).unwrap_or(i32::MAX);
        let periods: Vec<Period> = (0..count)
            .map(|place| first.plus(place))
            .filter(|period| !found.contains(period))
            .collect();
        if !periods.is_empty() {
            self.findings.push(Finding::EmptyPeriods { periods });
        }
        // One date for each month says nothing about its days.
        if months.values().all(|days| days.len() == 1) {
            return;
        }
        let length = |from: Date, to: Date| from.until(to).map_or(0, |span| span.get_days());
        let starts = period(days.first);
        let before = starts.plus(-1).end();
        let ends = period(days.last);
        let late = before.is_some_and(|before| length(before, days.first) > USUAL_PAUSE);
        let early = ends
            .end()
            .is_some_and(|end| length(days.last, end) > USUAL_PAUSE);
        let partial = [(starts, late), (ends, early)];
        let partial: BTreeSet<Period> = partial
            .into_iter()
            .filter(|(period, partial)| *partial && found.contains(period))
            .map(|(period, _)| period)
            .collect();
        for period in partial {
            self.findings.push(Finding::PartialPeriod { period, days });
        }
    }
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
