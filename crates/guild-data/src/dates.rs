//! Dates as people and programs write them.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::words;

/// Years that a file can have. Other numbers are not years.
const YEARS: std::ops::RangeInclusive<i64> = 1900..=2100;
/// Days since the end of 1899 that a workbook writes when a date has lost its format. These are the years 1954 to 2119.
const SERIALS: std::ops::RangeInclusive<i64> = 20_000..=80_000;
/// Two digits of a year from here on belong to the last century.
const LAST_CENTURY: i64 = 80;

/// The order of a date that has only numbers and does not start with a year of four digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateOrder {
    /// `31/12/2024`, usual in Spanish.
    DayFirst,
    /// `12/31/2024`, usual in the United States.
    MonthFirst,
    /// `24-12-31`. It looks like a date that starts with its day, so only a person can choose it.
    YearFirst,
}

/// A text or a number that is a date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DateText {
    /// Only one day is possible.
    Day(Date),
    /// A month without a day. It holds the first day.
    Month(Date),
    /// Numbers that are a date in one order or in both.
    Numbers {
        day_first: Option<Date>,
        month_first: Option<Date>,
        year_first: Option<Date>,
    },
}

impl DateText {
    pub(crate) fn read(text: &str) -> Option<Self> {
        let text = without_time(text.trim());
        if text.bytes().all(|byte| byte.is_ascii_digit()) {
            return (text.len() == 8 || text.len() == 6)
                .then(|| Self::read_number(text.parse().ok()?))?;
        }
        if text.chars().any(char::is_alphabetic) {
            return named(&words::plain(text));
        }
        let separator = text
            .chars()
            .find(|letter| matches!(letter, '/' | '-' | '.'))?;
        let parts: Option<Vec<Part>> = text.split(separator).map(Part::read).collect();
        numeric(&parts?)
    }

    /// Reads `20241231`, `202412` or the number of a day in a workbook.
    pub(crate) fn read_number(number: i64) -> Option<Self> {
        if SERIALS.contains(&number) {
            let first = Date::constant(1899, 12, 30);
            let day = first.checked_add(jiff::Span::new().days(number)).ok()?;
            return Some(Self::Day(day));
        }
        if YEARS.contains(&(number / 10_000)) {
            return day(number / 10_000, number / 100 % 100, number % 100).map(Self::Day);
        }
        day(number / 100, number % 100, 1).map(Self::Month)
    }

    /// The order that this text proves. `None` when it says nothing or when both fit.
    pub(crate) fn proves(self) -> Option<DateOrder> {
        match self {
            Self::Numbers {
                day_first: Some(_),
                month_first: None,
                ..
            } => Some(DateOrder::DayFirst),
            Self::Numbers {
                day_first: None,
                month_first: Some(_),
                ..
            } => Some(DateOrder::MonthFirst),
            _ => None,
        }
    }

    /// Whether the day and the month can change places.
    pub(crate) fn is_ambiguous(self) -> bool {
        match self {
            Self::Numbers {
                day_first: Some(one),
                month_first: Some(other),
                ..
            } => one != other,
            _ => false,
        }
    }

    pub(crate) fn with(self, order: DateOrder) -> Option<Date> {
        match (self, order) {
            (Self::Day(day) | Self::Month(day), _) => Some(day),
            (Self::Numbers { day_first, .. }, DateOrder::DayFirst) => day_first,
            (Self::Numbers { month_first, .. }, DateOrder::MonthFirst) => month_first,
            (Self::Numbers { year_first, .. }, DateOrder::YearFirst) => year_first,
        }
    }
}

/// A day from its numbers, when the calendar has it.
pub(crate) fn day(year: i64, month: i64, day: i64) -> Option<Date> {
    if !YEARS.contains(&year) {
        return None;
    }
    let (year, month) = (i16::try_from(year).ok()?, i8::try_from(month).ok()?);
    Date::new(year, month, i8::try_from(day).ok()?).ok()
}

/// A year with four or two digits.
pub(crate) fn year(number: i64, digits: usize) -> Option<i64> {
    match digits {
        4 => YEARS.contains(&number).then_some(number),
        2 if number >= LAST_CENTURY => Some(1900 + number),
        2 => Some(2000 + number),
        _ => None,
    }
}

/// Takes the time of the day away: `2024-01-31T10:00:00Z` or `31/01/2024 10:00 p. m.`
fn without_time(text: &str) -> &str {
    let Some(colon) = text.find(':') else {
        return text;
    };
    let before = &text[..colon];
    let hour = before.trim_end_matches(|letter: char| letter.is_ascii_digit());
    match hour.strip_suffix(['T', ' ', ',', '\u{a0}']) {
        Some(date) if hour.len() < before.len() => date.trim_end_matches([',', ' ']),
        _ => text,
    }
}

/// A number with the digits that it had.
#[derive(Clone, Copy)]
struct Part {
    number: i64,
    digits: usize,
}

impl Part {
    fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        let valid = (1..=4).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit());
        valid.then_some(Self {
            number: text.parse().ok()?,
            digits: text.len(),
        })
    }

    fn year(self) -> Option<i64> {
        year(self.number, self.digits)
    }
}

fn numeric(parts: &[Part]) -> Option<DateText> {
    match parts {
        [year, month, date] if year.digits == 4 => {
            day(year.number, month.number, date.number).map(DateText::Day)
        }
        [one, two, three] => {
            let last = three.year();
            let day_first = last.and_then(|year| day(year, two.number, one.number));
            let month_first = last.and_then(|year| day(year, one.number, two.number));
            let is_short = parts.iter().all(|part| part.digits == 2);
            let first = one.year().filter(|_| is_short);
            let year_first = first.and_then(|year| day(year, two.number, three.number));
            let is_date = [day_first, month_first, year_first]
                .iter()
                .any(Option::is_some);
            is_date.then_some(DateText::Numbers {
                day_first,
                month_first,
                year_first,
            })
        }
        [year, month] if year.digits == 4 => day(year.number, month.number, 1).map(DateText::Month),
        [month, year] if year.digits == 4 => day(year.number, month.number, 1).map(DateText::Month),
        _ => None,
    }
}

/// A date with the name of its month, such as `5 de enero de 2024`, `Jan 5, 2024` or `ene-24`.
fn named(text: &str) -> Option<DateText> {
    let mut month = None;
    let mut numbers = Vec::new();
    let mut before_month = 0;
    // "05ene2024" has no spaces, so the change between letters and digits also divides.
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let is_digit = first.is_ascii_digit();
        let end = rest.find(|letter: char| letter == ' ' || letter.is_ascii_digit() != is_digit);
        let (word, after) = rest.split_at(end.unwrap_or(rest.len()));
        rest = after.trim_start();
        if is_digit {
            numbers.push(Part::read(word)?);
        } else if let Some(found) = words::month(word) {
            if month.replace(found).is_some() {
                return None;
            }
            before_month = numbers.len();
        } else if !words::is_date_filler(word) {
            return None;
        }
    }
    let month = i64::from(month?);
    match numbers[..] {
        // "25-ene" is a day without its year.
        [year] if year.digits == 2 && before_month == 1 => None,
        [year] if year.digits != 1 => day(year.year()?, month, 1).map(DateText::Month),
        [year, date] if year.digits == 4 => day(year.number, month, date.number).map(DateText::Day),
        [date, year] => day(year.year()?, month, date.number).map(DateText::Day),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn date(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn reads_days_that_have_one_meaning() {
        let texts = [
            "2024-01-05",
            "2024/1/5",
            "20240105",
            "2024-01-05T23:59:00Z",
            "2024-01-05 10:00",
            "5 de enero de 2024",
            "viernes, 5 de enero de 2024",
            "Jan 5, 2024",
            "5-ene-24",
            "05ENE2024",
            "5 January 2024 10:30 pm",
            "2024 enero 5",
            "05.Ene.2024",
        ];
        for text in texts {
            let day = DateText::read(text);
            assert_eq!(day, Some(DateText::Day(date("2024-01-05"))), "{text}");
        }
        assert_eq!(
            DateText::read_number(45_296),
            Some(DateText::Day(date("2024-01-05")))
        );
    }

    #[test]
    fn reads_months_without_a_day() {
        for text in [
            "2024-01",
            "01/2024",
            "ene-24",
            "Enero 2024",
            "2024 january",
            "202401",
        ] {
            let month = DateText::read(text);
            assert_eq!(month, Some(DateText::Month(date("2024-01-01"))), "{text}");
        }
    }

    #[test]
    fn numbers_alone_show_what_they_prove() {
        let both = DateText::read("05/01/2024 10:00:00").unwrap();
        assert!(both.is_ambiguous() && both.proves().is_none());
        assert_eq!(both.with(DateOrder::DayFirst), Some(date("2024-01-05")));
        assert_eq!(both.with(DateOrder::MonthFirst), Some(date("2024-05-01")));
        let day = DateText::read("31.12.24").unwrap();
        assert_eq!(day.proves(), Some(DateOrder::DayFirst));
        assert_eq!(day.with(DateOrder::MonthFirst), None);
        let month = DateText::read("12-31-2024").unwrap();
        assert_eq!(month.proves(), Some(DateOrder::MonthFirst));
        let same = DateText::read("5/5/2024").unwrap();
        assert!(!same.is_ambiguous() && same.proves().is_none());
        let year = DateText::read("24-01-05").unwrap();
        assert_eq!(year.with(DateOrder::YearFirst), Some(date("2024-01-05")));
        assert_eq!(month.with(DateOrder::YearFirst), None);
    }

    #[test]
    fn rejects_what_is_not_a_date() {
        let texts = [
            "",
            "2024",
            "enero",
            "25-ene",
            "31/02/2024",
            "2024-13-01",
            "1.5",
            "12:30",
            "Mayo Hotel",
            "5 enero marzo 2024",
            "1/2/3",
            "20241301",
            "123456",
            "5/2024/1",
            "12345678",
        ];
        for text in texts {
            assert_eq!(DateText::read(text), None, "{text}");
        }
        for number in [0, -5, 2024, 19_999, 80_001, i64::MAX, i64::MIN] {
            assert_eq!(DateText::read_number(number), None, "{number}");
        }
    }

    proptest! {
        #[test]
        fn any_text_is_safe(text in ".{0,40}", number in any::<i64>()) {
            let _ = DateText::read(&text);
            let _ = DateText::read_number(number);
        }
    }
}
