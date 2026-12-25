//! What the cells of a column say about how to read them.

use std::collections::BTreeSet;

use guild_study::is_visible_text;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::dates::{DateOrder, DateText};
use crate::decimal::{Decimal, Mark, NumberText, untagged};
use crate::file::DataFile;
use crate::grid::Cell;
use crate::{units, words};

/// Letters of a text of the file in a message.
const EXAMPLE: usize = 60;

/// A cell to show in a message. It stays on this computer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Example {
    /// The line of the file, counted from 1.
    pub line: u32,
    /// The start of its text.
    pub text: String,
}

impl Example {
    pub(crate) fn new(file: &DataFile, row: usize, cell: Cell<'_>) -> Self {
        let text: String = cell_text(cell).chars().take(EXAMPLE).collect();
        let is_visible = is_visible_text(&text, EXAMPLE);
        Self {
            line: file.line(row),
            text: if is_visible { text } else { String::new() },
        }
    }
}

/// The text of a cell for a category or a message, with single spaces.
pub(crate) fn cell_text(cell: Cell<'_>) -> String {
    match cell {
        Cell::Empty => String::new(),
        Cell::Text(text) => text.split_whitespace().collect::<Vec<_>>().join(" "),
        Cell::Number(number) => number.to_string(),
        Cell::Date(date) => date.to_string(),
        Cell::Error => "#".to_owned(),
    }
}

/// A cell of a column of numbers.
pub(crate) enum NumberCell {
    Missing,
    Dash,
    Exact(Decimal),
    Text(NumberText),
    Wrong,
}

impl NumberCell {
    pub(crate) fn read(cell: Cell<'_>) -> Self {
        match cell {
            Cell::Empty => Self::Missing,
            Cell::Number(number) => Decimal::from_float(number).map_or(Self::Wrong, Self::Exact),
            Cell::Text(text) => match NumberText::read(text) {
                Some(number) => Self::Text(number),
                // Programs of accountants write zero as "$ -".
                None if words::is_dash(untagged(text)) => Self::Dash,
                None if words::is_missing(text) => Self::Missing,
                None => Self::Wrong,
            },
            Cell::Date(_) | Cell::Error => Self::Wrong,
        }
    }
}

/// What a column of numbers shows.
#[derive(Clone, Debug, Default)]
pub(crate) struct NumberSurvey {
    pub(crate) numbers: usize,
    pub(crate) missing: usize,
    pub(crate) wrong: usize,
    pub(crate) dashes: usize,
    pub(crate) dash: Option<Example>,
    pub(crate) point: Option<Example>,
    pub(crate) comma: Option<Example>,
    /// A number whose point can separate decimals or thousands.
    pub(crate) doubtful_point: Option<Example>,
    /// A number whose comma can separate decimals or thousands.
    pub(crate) doubtful_comma: Option<Example>,
    pub(crate) tags: BTreeSet<&'static str>,
    /// Whether a number has a point, for decimals or for thousands.
    pub(crate) has_point: bool,
    /// Whether a number has a comma, for decimals or for thousands.
    pub(crate) has_comma: bool,
}

impl NumberSurvey {
    pub(crate) fn new(file: &DataFile, rows: &[usize], column: usize) -> Self {
        let mut survey = Self::default();
        for &row in rows {
            let cell = file.cell(row, column);
            let example = || Example::new(file, row, cell);
            match NumberCell::read(cell) {
                NumberCell::Missing => survey.missing += 1,
                NumberCell::Wrong => survey.wrong += 1,
                NumberCell::Dash => {
                    survey.dashes += 1;
                    survey.dash.get_or_insert_with(example);
                }
                NumberCell::Exact(_) => survey.numbers += 1,
                NumberCell::Text(number) => {
                    survey.numbers += 1;
                    survey.tags.extend(number.tag);
                    survey.has_point |= number.has_point;
                    survey.has_comma |= number.has_comma;
                    let evidence = match number.proves() {
                        Some(Mark::Point) => &mut survey.point,
                        Some(Mark::Comma) => &mut survey.comma,
                        None if number.is_ambiguous() && number.has_point => {
                            &mut survey.doubtful_point
                        }
                        None if number.is_ambiguous() => &mut survey.doubtful_comma,
                        None => continue,
                    };
                    evidence.get_or_insert_with(example);
                }
            }
        }
        // The sign alone agrees with the code of a currency. Next to dollars of the United States it is probably another one.
        let mut others = survey.tags.iter().filter(|&&tag| tag != "$");
        if others.clone().count() > 0
            && others.all(|tag| *tag != "USD" && units::DOLLARS.contains(tag))
        {
            survey.tags.remove("$");
        }
        survey
    }

    /// The first number whose mark can separate decimals or thousands.
    pub(crate) fn doubtful(&self) -> Option<&Example> {
        self.doubtful_point
            .as_ref()
            .or(self.doubtful_comma.as_ref())
    }

    /// The mark of the doubtful numbers, when all of them have the same one.
    pub(crate) fn doubtful_mark(&self) -> Option<Mark> {
        match (&self.doubtful_point, &self.doubtful_comma) {
            (Some(_), None) => Some(Mark::Point),
            (None, Some(_)) => Some(Mark::Comma),
            _ => None,
        }
    }

    /// The mark that the texts prove, when they agree.
    pub(crate) fn mark(&self) -> Option<Mark> {
        match (&self.point, &self.comma) {
            (Some(_), None) => Some(Mark::Point),
            (None, Some(_)) => Some(Mark::Comma),
            _ => None,
        }
    }
}

/// What a column of dates shows.
#[derive(Clone, Debug, Default)]
pub(crate) struct DateSurvey {
    pub(crate) dates: usize,
    pub(crate) empty: usize,
    pub(crate) wrong: usize,
    /// Dates that a workbook stores as dates.
    pub(crate) typed: Option<Example>,
    /// Months without a day.
    pub(crate) month: Option<Example>,
    /// Numbers that are a day only when somebody says so.
    pub(crate) number: Option<Example>,
    pub(crate) day_first: Option<Example>,
    pub(crate) month_first: Option<Example>,
    pub(crate) ambiguous: Option<Example>,
    /// Dates that exist only when their first number is the year.
    pub(crate) year_first: Option<Example>,
}

/// The digits of the days from 1927 to 2173 in a workbook.
const SERIAL_DIGITS: usize = 5;

/// A cell of a column of dates, with whether it is a plain number.
pub(crate) fn read_date(cell: Cell<'_>) -> Option<(DateText, bool)> {
    match cell {
        Cell::Date(date) => Some((DateText::Day(date), false)),
        // A text file can hold the number of a day too. A number of five digits is never a date in another form.
        Cell::Text(text) => match text.parse() {
            Ok(days) if text.len() == SERIAL_DIGITS => Some((DateText::read_number(days)?, true)),
            _ => Some((DateText::read(text)?, false)),
        },
        Cell::Number(number) => {
            // A workbook writes the time of a day after the point.
            let days = Decimal::from_float(number.floor())?.whole()?;
            let date = DateText::read_number(days)?;
            Some((date, true))
        }
        Cell::Empty | Cell::Error => None,
    }
}

impl DateSurvey {
    pub(crate) fn new(file: &DataFile, rows: &[usize], column: usize) -> Self {
        let mut survey = Self::default();
        for &row in rows {
            let cell = file.cell(row, column);
            let Some((date, is_number)) = read_date(cell) else {
                match cell {
                    Cell::Empty => survey.empty += 1,
                    _ => survey.wrong += 1,
                }
                continue;
            };
            survey.dates += 1;
            let evidence = match (date, date.proves()) {
                (DateText::Month(_), _) => &mut survey.month,
                (_, Some(DateOrder::DayFirst)) => &mut survey.day_first,
                (_, Some(DateOrder::MonthFirst)) => &mut survey.month_first,
                _ if date.is_ambiguous() => &mut survey.ambiguous,
                (
                    DateText::Numbers {
                        day_first: None,
                        month_first: None,
                        ..
                    },
                    _,
                ) => &mut survey.year_first,
                _ if is_number => &mut survey.number,
                _ if matches!(cell, Cell::Date(_)) => &mut survey.typed,
                _ => continue,
            };
            evidence.get_or_insert_with(|| Example::new(file, row, cell));
        }
        survey
    }

    /// The order that the texts prove, when they agree.
    pub(crate) fn order(&self) -> Option<DateOrder> {
        match (&self.day_first, &self.month_first) {
            (Some(_), None) => Some(DateOrder::DayFirst),
            (None, Some(_)) => Some(DateOrder::MonthFirst),
            _ => None,
        }
    }
}

/// The first and the last day of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Days {
    /// The first day.
    pub first: Date,
    /// The last day.
    pub last: Date,
}

impl Days {
    pub(crate) fn of(dates: impl Iterator<Item = Date>) -> Option<Self> {
        dates.fold(None, |days: Option<Self>, date| {
            Some(days.map_or(
                Self {
                    first: date,
                    last: date,
                },
                |days| Self {
                    first: days.first.min(date),
                    last: days.last.max(date),
                },
            ))
        })
    }
}
