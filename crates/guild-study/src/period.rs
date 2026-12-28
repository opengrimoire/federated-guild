//! Calendar periods, such as one month or one quarter.

use std::fmt;
use std::str::FromStr;

use jiff::civil::{Date, date};
use serde::{Deserialize, Serialize};

/// Years outside this range are almost always a mistake in a file.
const YEARS: std::ops::RangeInclusive<i16> = 1990..=2100;

/// The length of one period.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeriodUnit {
    /// One calendar month.
    Month,
    /// Three calendar months.
    Quarter,
    /// One calendar year.
    Year,
}

impl PeriodUnit {
    /// How many of these periods one year has.
    pub fn per_year(self) -> i32 {
        match self {
            Self::Month => 12,
            Self::Quarter => 4,
            Self::Year => 1,
        }
    }
}

/// One calendar period, written as `2025-03`, `2025-Q1` or `2025`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Period {
    unit: PeriodUnit,
    /// Periods of this unit since the year zero, so that a difference is a subtraction.
    ordinal: i32,
}

/// A text that is not a period.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not a period such as 2025-03, 2025-Q1 or 2025")]
pub struct PeriodError(String);

impl Period {
    /// The period of the given unit that contains a day.
    pub fn containing(unit: PeriodUnit, day: Date) -> Self {
        let month = i32::from(day.month()) - 1;
        let position = month * unit.per_year() / 12;
        Self {
            unit,
            ordinal: i32::from(day.year()) * unit.per_year() + position,
        }
    }

    /// The length of this period.
    pub fn unit(self) -> PeriodUnit {
        self.unit
    }

    /// The calendar year.
    pub fn year(self) -> i32 {
        self.ordinal.div_euclid(self.unit.per_year())
    }

    /// The position inside the year, from zero. January is 0, and so is the first quarter.
    pub fn position(self) -> usize {
        usize::try_from(self.ordinal.rem_euclid(self.unit.per_year())).unwrap_or(0)
    }

    /// The number of periods from `first` to this one. It is negative when this one is earlier.
    pub fn since(self, first: Self) -> i32 {
        self.ordinal - first.ordinal
    }

    /// The period that comes `count` periods later.
    #[must_use]
    pub fn plus(self, count: i32) -> Self {
        Self {
            unit: self.unit,
            ordinal: self.ordinal + count,
        }
    }

    /// The period of another unit that has the first month of this one.
    #[must_use]
    pub fn first_as(self, unit: PeriodUnit) -> Self {
        self.month_as(0, unit)
    }

    /// The period of another unit that has the last month of this one.
    #[must_use]
    pub fn last_as(self, unit: PeriodUnit) -> Self {
        self.month_as(12 / self.unit.per_year() - 1, unit)
    }

    /// The period of another unit that has one month of this one, counted from its first month.
    fn month_as(self, month: i32, unit: PeriodUnit) -> Self {
        let months = self.ordinal * (12 / self.unit.per_year()) + month;
        Self {
            unit,
            ordinal: months.div_euclid(12 / unit.per_year()),
        }
    }

    /// The first day after this period, or nothing outside the calendar.
    pub fn end(self) -> Option<Date> {
        let next = self.plus(1);
        let month = next.position() * 12 / usize::try_from(self.unit.per_year()).ok()? + 1;
        let year = i16::try_from(next.year()).ok()?;
        YEARS
            .contains(&year)
            .then(|| date(year, i8::try_from(month).unwrap_or(1), 1))
    }
}

impl fmt::Display for Period {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let position = self.position() + 1;
        match self.unit {
            PeriodUnit::Month => write!(formatter, "{:04}-{position:02}", self.year()),
            PeriodUnit::Quarter => write!(formatter, "{:04}-Q{position}", self.year()),
            PeriodUnit::Year => write!(formatter, "{:04}", self.year()),
        }
    }
}

impl From<Period> for String {
    fn from(period: Period) -> Self {
        period.to_string()
    }
}

impl TryFrom<String> for Period {
    type Error = PeriodError;

    fn try_from(text: String) -> Result<Self, PeriodError> {
        text.parse()
    }
}

impl FromStr for Period {
    type Err = PeriodError;

    fn from_str(text: &str) -> Result<Self, PeriodError> {
        let parsed = (|| {
            let (year, rest) = text.split_at_checked(4)?;
            let year: i16 = year.parse().ok()?;
            let (unit, position) = match rest {
                "" => (PeriodUnit::Year, 1),
                _ if rest.starts_with("-Q") => (PeriodUnit::Quarter, rest[2..].parse().ok()?),
                _ => (
                    PeriodUnit::Month,
                    rest.strip_prefix('-')?.parse::<i32>().ok()?,
                ),
            };
            let valid = YEARS.contains(&year) && (1..=unit.per_year()).contains(&position);
            valid.then(|| Self {
                unit,
                ordinal: i32::from(year) * unit.per_year() + position - 1,
            })
        })();
        // Only one way to write each period is accepted, because the text is part of a hash.
        parsed
            .filter(|period| period.to_string() == text)
            .ok_or_else(|| PeriodError(text.chars().take(20).collect()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_the_same_text() {
        for text in ["2025-01", "2025-12", "2024-Q4", "2023"] {
            assert_eq!(text.parse::<Period>().unwrap().to_string(), text);
        }
    }

    #[test]
    fn rejects_other_ways_to_write_a_period() {
        for text in [
            "2025-1", "2025-13", "2025-00", "2025-Q5", "2025-Q01", "1200", "+025", "2025-+1", "",
            "é25-01",
        ] {
            assert!(text.parse::<Period>().is_err(), "{text}");
        }
    }

    #[test]
    fn finds_the_period_of_a_day() {
        let day = date(2025, 11, 30);
        assert_eq!(
            Period::containing(PeriodUnit::Month, day).to_string(),
            "2025-11"
        );
        assert_eq!(
            Period::containing(PeriodUnit::Quarter, day).to_string(),
            "2025-Q4"
        );
        assert_eq!(
            Period::containing(PeriodUnit::Year, day).to_string(),
            "2025"
        );
    }

    #[test]
    fn another_unit_keeps_the_first_or_the_last_month() {
        let period = |text: &str| text.parse::<Period>().unwrap();
        let first = |text: &str, unit| period(text).first_as(unit).to_string();
        let last = |text: &str, unit| period(text).last_as(unit).to_string();
        assert_eq!(first("2025-Q2", PeriodUnit::Month), "2025-04");
        assert_eq!(last("2025-Q2", PeriodUnit::Month), "2025-06");
        assert_eq!(first("2025", PeriodUnit::Quarter), "2025-Q1");
        assert_eq!(last("2025", PeriodUnit::Month), "2025-12");
        assert_eq!(first("2025-11", PeriodUnit::Quarter), "2025-Q4");
        assert_eq!(last("2025-11", PeriodUnit::Year), "2025");
        assert_eq!(last("2025-11", PeriodUnit::Month), "2025-11");
    }

    #[test]
    fn ends_on_the_first_day_of_the_next_period() {
        let end = |text: &str| text.parse::<Period>().unwrap().end().unwrap();
        assert_eq!(end("2025-12"), date(2026, 1, 1));
        assert_eq!(end("2025-Q2"), date(2025, 7, 1));
        assert_eq!(end("2025"), date(2026, 1, 1));
    }

    #[test]
    fn counts_periods_across_years() {
        let first: Period = "2024-11".parse().unwrap();
        assert_eq!("2025-02".parse::<Period>().unwrap().since(first), 3);
        assert_eq!(first.plus(3).to_string(), "2025-02");
    }
}
