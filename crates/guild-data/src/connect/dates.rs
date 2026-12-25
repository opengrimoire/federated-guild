//! The date of each row.

use guild_study::RowUnit;
use jiff::civil::Date;

use super::{Counter, Work};
use crate::dates::{self, DateOrder};
use crate::decimal::Mark;
use crate::file::ColumnRef;
use crate::finding::Finding;
use crate::grid::Cell;
use crate::mapping::DateSource;
use crate::survey::{DateSurvey, Days, Example, NumberCell, read_date};
use crate::words;

impl Work<'_> {
    /// The date of each row.
    pub(super) fn dates(&mut self, rows: &[usize]) -> Option<Vec<Option<Date>>> {
        let mapping = self.mapping;
        let Some(source) = &mapping.date else {
            self.findings.push(Finding::NoDate);
            return None;
        };
        let needs_days = matches!(self.study.row, RowUnit::Day | RowUnit::Week);
        let (dates, place): (Vec<Option<Date>>, usize) = match source {
            DateSource::Column { column, order } => {
                let place = self.find(column)?;
                let survey = DateSurvey::new(self.file, rows, place);
                let order = self.order(&survey, *order)?;
                if let Some(example) = survey.month.clone().filter(|_| needs_days) {
                    self.findings.push(Finding::OnlyMonths { example });
                }
                let date = |&row: &usize| read_date(self.file.cell(row, place))?.0.with(order);
                let dates: Vec<_> = rows.iter().map(date).collect();
                let days = Days::of(dates.iter().copied().flatten());
                if let (Some(_), Some(days)) = (&survey.number, days) {
                    self.findings.push(Finding::NumberDates { days });
                }
                (dates, place)
            }
            DateSource::Parts { year, month, day } => {
                let (year, month) = (self.find(year), self.find(month));
                let day = match day {
                    Some(day) => Some(self.find(day)?),
                    None => None,
                };
                let (year, month) = (year?, month?);
                if let (Some(&row), None, true) = (rows.first(), day, needs_days) {
                    let example = Example::new(self.file, row, self.file.cell(row, month));
                    self.findings.push(Finding::OnlyMonths { example });
                }
                let date = |&row: &usize| self.date_from_parts(row, year, month, day);
                (rows.iter().map(date).collect(), month)
            }
        };
        let mut without = Counter::default();
        for (&row, date) in rows.iter().zip(&dates) {
            if date.is_none() {
                without.add(|| Example::new(self.file, row, self.file.cell(row, place)));
            }
        }
        self.report.without_date = without.count;
        if let Some(rows) = without.rows(rows.len()) {
            self.findings.push(Finding::WithoutDate { rows });
        }
        Some(dates)
    }

    /// The order of the numbers of a date. A program that opens a file with the wrong order changes some dates and leaves the others as texts, so stored dates next to texts are not safe.
    pub(super) fn order(
        &mut self,
        survey: &DateSurvey,
        chosen: Option<DateOrder>,
    ) -> Option<DateOrder> {
        let numeric = [&survey.day_first, &survey.month_first, &survey.ambiguous];
        let text = numeric.into_iter().flatten().next();
        let conflict = match (&survey.typed, text) {
            (Some(typed), Some(text)) => Some((typed, text)),
            _ if chosen.is_none() => survey.day_first.as_ref().zip(survey.month_first.as_ref()),
            _ => None,
        };
        if let Some((one, other)) = conflict {
            self.findings.push(Finding::MixedDates {
                one: one.clone(),
                other: other.clone(),
            });
            return None;
        }
        let order = chosen.or_else(|| survey.order());
        self.report.order = order.filter(|_| text.is_some());
        if let Some(order) = self.report.order {
            let answer = match order {
                DateOrder::DayFirst => "day first",
                DateOrder::MonthFirst => "month first",
            };
            let answers = &mut self.readings.rows;
            answers.insert("date order".to_owned(), answer.to_owned());
        }
        match (&survey.ambiguous, order) {
            (Some(example), None) => {
                let example = example.clone();
                self.findings.push(Finding::UnclearDates { example });
                None
            }
            // Without a date that depends on it, the order changes nothing.
            _ => Some(order.unwrap_or(DateOrder::DayFirst)),
        }
    }

    pub(super) fn date_from_parts(
        &self,
        row: usize,
        year: usize,
        month: usize,
        day: Option<usize>,
    ) -> Option<Date> {
        let whole = |place: usize| match NumberCell::read(self.file.cell(row, place)) {
            NumberCell::Exact(number) => number.whole(),
            NumberCell::Text(number) => number.with(Mark::Point)?.whole(),
            _ => None,
        };
        let year = whole(year)?;
        let digits = year.to_string().len();
        let month = match self.file.cell(row, month) {
            Cell::Text(text) => match words::month(&words::plain(text)) {
                Some(month) => i64::from(month),
                None => whole(month)?,
            },
            _ => whole(month)?,
        };
        let day = match day {
            Some(day) => whole(day)?,
            None => 1,
        };
        dates::day(dates::year(year, digits)?, month, day)
    }

    pub(super) fn has_date(&self, row: usize) -> bool {
        let place = |column: &ColumnRef| self.file.column(column);
        match &self.mapping.date {
            Some(DateSource::Column { column, .. }) => {
                place(column).is_some_and(|place| read_date(self.file.cell(row, place)).is_some())
            }
            Some(DateSource::Parts { year, month, day }) => {
                let (Some(year), Some(month)) = (place(year), place(month)) else {
                    return false;
                };
                let day = day.as_ref().and_then(place);
                self.date_from_parts(row, year, month, day).is_some()
            }
            None => false,
        }
    }
}
