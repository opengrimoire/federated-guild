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
use crate::prepare;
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
                let chosen = *order;
                let order = self.order(&survey, chosen)?;
                if self.report.order.is_some()
                    && let Some(other) = self.better_order(rows, place, order)
                {
                    if chosen.is_none() {
                        let example = self.first_change(rows, place, [order, other])?;
                        self.findings.push(Finding::UnclearDates { example });
                        return None;
                    }
                    self.has_better_order = true;
                }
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

    /// Another order that reads as many dates and puts more than twice as many inside the periods of the study. Then a proof is not enough: `24-01-05` can start with its year.
    fn better_order(&self, rows: &[usize], place: usize, order: DateOrder) -> Option<DateOrder> {
        let count = |order| {
            let dates = rows
                .iter()
                .filter_map(|&row| read_date(self.file.cell(row, place))?.0.with(order));
            dates.fold((0_usize, 0_usize), |(all, inside), date| {
                let is_inside = prepare::period(self.study, date).is_some();
                (all + 1, inside + usize::from(is_inside))
            })
        };
        let (all, inside) = count(order);
        let orders = [
            DateOrder::DayFirst,
            DateOrder::MonthFirst,
            DateOrder::YearFirst,
        ];
        orders
            .into_iter()
            .filter(|&other| other != order)
            .find(|&other| {
                let (other_all, other_inside) = count(other);
                other_all >= all && other_inside > inside * 2
            })
    }

    /// The first date that two orders read differently.
    fn first_change(
        &self,
        rows: &[usize],
        place: usize,
        [one, other]: [DateOrder; 2],
    ) -> Option<Example> {
        rows.iter().find_map(|&row| {
            let cell = self.file.cell(row, place);
            let (date, _) = read_date(cell)?;
            (date.with(one) != date.with(other)).then(|| Example::new(self.file, row, cell))
        })
    }

    /// The order of the numbers of a date. A program that opens a file with the wrong order changes some dates and leaves the others as texts, so stored dates next to texts are not safe.
    pub(super) fn order(
        &mut self,
        survey: &DateSurvey,
        chosen: Option<DateOrder>,
    ) -> Option<DateOrder> {
        let numeric = [
            &survey.day_first,
            &survey.month_first,
            &survey.ambiguous,
            &survey.year_first,
        ];
        let text = numeric.into_iter().flatten().next();
        let proof = numeric[..2].iter().find_map(|proof| proof.as_ref());
        let (proved, is_day) = (survey.order(), chosen != Some(DateOrder::YearFirst));
        let conflict = match (&survey.typed, text) {
            (Some(typed), Some(text)) => Some((typed, text)),
            _ if is_day && survey.day_first.is_some() && survey.month_first.is_some() => {
                survey.day_first.as_ref().zip(survey.month_first.as_ref())
            }
            // The person chose an order that the file disproves, so the other dates can have both.
            _ if is_day && proved.is_some() && chosen.is_some() && proved != chosen => {
                proof.zip(survey.ambiguous.as_ref())
            }
            _ => None,
        };
        if let Some((one, other)) = conflict {
            self.findings.push(Finding::MixedDates {
                one: one.clone(),
                other: other.clone(),
            });
            return None;
        }
        let order = if is_day { proved.or(chosen) } else { chosen };
        self.report.order = order.filter(|_| text.is_some());
        if let Some(order) = self.report.order {
            let answer = match order {
                DateOrder::DayFirst => "day first",
                DateOrder::MonthFirst => "month first",
                DateOrder::YearFirst => "year first",
            };
            let answers = &mut self.readings.rows;
            answers.insert("date order".to_owned(), answer.to_owned());
        }
        let open = survey.ambiguous.as_ref().or(survey.year_first.as_ref());
        match (open, order) {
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
