//! The table of the file: its shape, totals, equal rows and filters.

use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};

use super::{Counter, Work, unknown};
use crate::file::{DataFile, Format, Header};
use crate::finding::Finding;
use crate::grid::Cell;
use crate::mapping::{Filter, Keep, SegmentLink, TEXTS};
use crate::survey::{Example, cell_text};
use crate::words::{self, Total};

impl Work<'_> {
    /// Problems of the whole table.
    pub(super) fn shape(&mut self) {
        if self.file.has_month_columns() {
            self.findings.push(Finding::MonthColumns);
        }
        match &self.file.format {
            Format::Workbook {
                sheet,
                sheets,
                missing,
            } => {
                if let Some(expected) = missing {
                    self.findings.push(Finding::OtherSheet {
                        expected: expected.clone(),
                        used: sheet.clone(),
                    });
                }
                let similar = sheets.iter().filter(|sheet| sheet.same_columns);
                let sheets: Vec<String> = similar.map(|sheet| sheet.name.clone()).collect();
                if !sheets.is_empty() {
                    let answer = sheet.clone();
                    self.readings.rows.insert("sheet".to_owned(), answer);
                    self.findings.push(Finding::SimilarSheets { sheets });
                }
            }
            Format::Text { .. } => {
                let Some(names) = self.file.names_width() else {
                    return;
                };
                let (mut short, mut total) = (Counter::default(), 0);
                for row in self.file.rows().filter(|&row| !self.file.is_blank(row)) {
                    total += 1;
                    if self.file.width(row) < names {
                        short.add(|| Example::new(self.file, row, self.file.cell(row, 0)));
                    }
                }
                if let Some(rows) = short.rows(total) {
                    self.findings.push(Finding::ShortRows { rows });
                }
            }
        }
        // Content under a column without a name, after the last name.
        if let (Header::Line { .. }, Some(names)) = (self.file.header, self.file.names_width()) {
            let (mut wider, mut total) = (Counter::default(), 0);
            for row in self.file.rows().filter(|&row| !self.file.is_blank(row)) {
                total += 1;
                let extra = (names..self.file.width(row))
                    .map(|column| self.file.cell(row, column))
                    .find(|cell| !cell.is_empty());
                if let Some(cell) = extra {
                    wider.add(|| Example::new(self.file, row, cell));
                }
            }
            let is_text = matches!(self.file.format, Format::Text { .. });
            if let Some(rows) = wider.rows(total).filter(|_| is_text) {
                self.findings.push(Finding::WiderRows { rows });
            }
        }
    }

    pub(super) fn without_totals(&mut self, all: Vec<usize>) -> Vec<usize> {
        let (mut certain, mut possible) = (Counter::default(), Counter::default());
        let (mut dated, mut has_totals) = (0, false);
        let mut kept = Vec::with_capacity(all.len());
        let count = all.len();
        for row in all {
            let mut found: Option<(Total, Cell<'_>)> = None;
            for cell in self.file.cells(row) {
                let Cell::Text(text) = cell else { continue };
                match words::total(text) {
                    Some(Total::Certain) => {
                        found = Some((Total::Certain, cell));
                        break;
                    }
                    Some(Total::Possible) => found = found.or(Some((Total::Possible, cell))),
                    None => {}
                }
            }
            let has_date = found.is_some() && self.has_date(row);
            let is_total = match (found, self.mapping.totals) {
                (None, _) | (_, Some(Keep::Keep)) => false,
                (Some(_), Some(Keep::LeaveOut)) | (Some((Total::Certain, _)), None) => true,
                // The label of a total is usually in the place of the date.
                (Some((Total::Possible, _)), None) => !has_date,
            };
            has_totals |= found.is_some();
            match found {
                Some((_, cell)) if is_total => {
                    dated += usize::from(has_date);
                    certain.add(|| Example::new(self.file, row, cell));
                }
                Some((_, cell)) if self.mapping.totals.is_none() => {
                    possible.add(|| Example::new(self.file, row, cell));
                }
                _ => {}
            }
            if !is_total {
                kept.push(row);
            }
        }
        if has_totals {
            self.answer_rows("totals", self.mapping.totals.unwrap_or(Keep::LeaveOut));
        }
        self.report.totals = certain.count;
        if let Some(rows) = certain.rows(count) {
            self.findings.push(Finding::Totals { rows, dated });
        }
        if let Some(rows) = possible.rows(count) {
            self.findings.push(Finding::MaybeTotals { rows });
        }
        kept
    }

    pub(super) fn without_equal(&mut self, rows: Vec<usize>) -> Vec<usize> {
        let count = rows.len();
        let mut equal = Counter::default();
        let mut known: HashMap<u64, usize> = HashMap::with_capacity(count);
        let mut kept = Vec::with_capacity(count);
        for row in rows {
            let first = *known.entry(hash(self.file, row)).or_insert(row);
            let is_equal = first != row && self.file.cells(first).eq(self.file.cells(row));
            if is_equal {
                equal.add(|| Example::new(self.file, row, self.file.cell(row, 0)));
            }
            if !is_equal || self.mapping.equal_rows != Some(Keep::LeaveOut) {
                kept.push(row);
            }
        }
        match (self.mapping.equal_rows, equal.rows(count)) {
            (_, None) => {}
            (None, Some(rows)) => self.findings.push(Finding::EqualRows { rows }),
            (Some(answer), Some(rows)) => {
                self.answer_rows("equal rows", answer);
                if answer == Keep::LeaveOut {
                    self.report.equal = rows.count;
                }
            }
        }
        kept
    }

    fn answer_rows(&mut self, doubt: &str, answer: Keep) {
        let answer = match answer {
            Keep::Keep => "keep",
            Keep::LeaveOut => "leave out",
        };
        let answers = &mut self.readings.rows;
        answers.insert(doubt.to_owned(), answer.to_owned());
    }

    pub(super) fn filtered(&mut self, rows: Vec<usize>) -> Vec<usize> {
        let before = rows.len();
        let mapping = self.mapping;
        let kept = mapping
            .filters
            .iter()
            .fold(rows, |rows, filter| self.filter(rows, filter));
        self.report.filtered = before - kept.len();
        kept
    }

    pub(super) fn filter(&mut self, mut rows: Vec<usize>, filter: &Filter) -> Vec<usize> {
        let Some(place) = self.find(&filter.column) else {
            return rows;
        };
        let texts = self.texts(&rows, place);
        let Some(texts) = texts else {
            let column = filter.column.clone();
            self.findings.push(Finding::TooManyTexts { column });
            return rows;
        };
        let (texts, count) = unknown(texts, |text| filter.texts.contains_key(text));
        if count > 0 {
            self.findings.push(Finding::UnknownFilterTexts {
                column: filter.column.clone(),
                texts,
                count,
            });
        }
        rows.retain(|&row| {
            let text = cell_text(self.file.cell(row, place));
            filter.texts.get(&text) != Some(&Keep::LeaveOut)
        });
        rows
    }

    /// Finds cancelled rows that would count as normal ones.
    pub(super) fn cancelled(&mut self, rows: &[usize]) {
        let mapping = self.mapping;
        for (place, column) in self.file.columns.iter().enumerate() {
            let has_filter = mapping.filters.iter().any(|it| it.column == *column);
            let has_segment = mapping.segments.values().any(
                |link| matches!(link, SegmentLink::Column { column: used, .. } if used == column),
            );
            if has_filter || has_segment {
                continue;
            }
            let mut cancelled = Counter::default();
            for &row in rows {
                let cell = self.file.cell(row, place);
                if matches!(cell, Cell::Text(text) if words::is_cancelled(text)) {
                    cancelled.add(|| Example::new(self.file, row, cell));
                }
            }
            if let Some(rows) = cancelled.rows(rows.len()) {
                let column = column.clone();
                self.findings.push(Finding::Cancelled { column, rows });
            }
        }
    }

    /// The different texts of a column with their rows. `None` when there are too many.
    pub(super) fn texts(&self, rows: &[usize], place: usize) -> Option<BTreeMap<String, usize>> {
        let mut texts = BTreeMap::new();
        for &row in rows {
            *texts
                .entry(cell_text(self.file.cell(row, place)))
                .or_default() += 1;
            if texts.len() > TEXTS {
                return None;
            }
        }
        Some(texts)
    }
}

/// A number that is equal for equal rows.
fn hash(file: &DataFile, row: usize) -> u64 {
    let mut hasher = DefaultHasher::new();
    for cell in file.cells(row) {
        match cell {
            Cell::Empty => 0_u8.hash(&mut hasher),
            Cell::Text(text) => text.hash(&mut hasher),
            Cell::Number(number) => number.to_bits().hash(&mut hasher),
            Cell::Date(date) => date.hash(&mut hasher),
            Cell::Error => 1_u8.hash(&mut hasher),
        }
    }
    hasher.finish()
}
