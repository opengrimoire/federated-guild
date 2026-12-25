//! From dated records to the rows that a study counts.

use std::collections::BTreeMap;

use guild_compute::Row;
use guild_study::{Combine, Period, RowUnit, Study};
use jiff::ToSpan;
use jiff::civil::Date;

use crate::decimal::divide_round;

/// Decimals that an amount keeps after the last digit of its field, so that only the final value of a row is rounded.
pub(crate) const GUARD: u32 = 9;
/// The last digit of a field in the units of an amount.
const DIGIT: i128 = 10_i128.pow(GUARD);

/// The number of one record, before the numbers of a row are put together and rounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amount {
    /// The number in billionths of the last digit of its field.
    Exact(i128),
    /// The number does not fit in the program, so it is outside every bound.
    TooLarge {
        /// Whether the number is below zero.
        negative: bool,
    },
}

impl Amount {
    /// A number in units of the last digit of its field.
    pub fn from_units(units: i64) -> Self {
        Self::Exact(i128::from(units) * DIGIT)
    }

    /// Adds two numbers. A sum that was too large stays too large.
    fn plus(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(one), Self::Exact(two)) => one
                .checked_add(two)
                .map_or(Self::TooLarge { negative: two < 0 }, Self::Exact),
            (Self::Exact(_), large) => large,
            (large, _) => large,
        }
    }
}

/// One line of a file after the mapping.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// The day of the record.
    pub date: Date,
    /// The position of the category in each segment of the study.
    pub levels: Vec<usize>,
    /// The value of each field of the study. A missing value is `None`.
    pub values: Vec<Option<Amount>>,
}

/// The records of one field that become one value.
#[derive(Clone, Copy)]
struct Group {
    sum: Amount,
    known: i128,
    missing: bool,
}

impl Group {
    const EMPTY: Self = Self {
        sum: Amount::Exact(0),
        known: 0,
        missing: false,
    };

    fn add(&mut self, value: Option<Amount>) {
        match value {
            Some(value) => {
                self.sum = self.sum.plus(value);
                self.known += 1;
            }
            None => self.missing = true,
        }
    }

    /// A sum with a missing part would be too small, so it is missing too. An average uses the known values.
    fn combine(self, combine: Combine) -> Option<i64> {
        let parts = match combine {
            Combine::Sum if self.missing => return None,
            Combine::Sum => 1,
            Combine::Mean if self.known == 0 => return None,
            Combine::Mean => self.known,
        };
        let outside = |negative| if negative { i64::MIN } else { i64::MAX };
        // A number that does not fit is outside every bound, so the table rejects it.
        Some(match self.sum {
            Amount::Exact(sum) => {
                i64::try_from(divide_round(sum, parts * DIGIT)).unwrap_or(outside(sum < 0))
            }
            Amount::TooLarge { negative } => outside(negative),
        })
    }
}

/// The first day of the row that contains a day.
fn start(row: RowUnit, day: Date) -> Date {
    let back = match row {
        RowUnit::Record | RowUnit::Day => 0,
        RowUnit::Week => day.weekday().to_monday_zero_offset(),
        RowUnit::Month => day.day() - 1,
    };
    day.saturating_sub(i64::from(back).days())
}

/// The period of a study that counts a day. A week belongs to the period of its Monday.
pub(crate) fn period(study: &Study, day: Date) -> Option<Period> {
    let period = Period::containing(study.first_period.unit(), start(study.row, day));
    (study.first_period..=study.last_period)
        .contains(&period)
        .then_some(period)
}

/// Puts the records of the periods of a study together into rows. Records of other periods are left out. Each value is rounded once, after its parts are together.
pub fn rows(study: &Study, records: &[Record]) -> Vec<Row> {
    let finish = |period, levels: &[usize], groups: Vec<Group>| Row {
        period,
        levels: levels.to_vec(),
        values: (study.fields.iter().zip(groups))
            .map(|(field, group)| group.combine(field.combine))
            .collect(),
    };
    let empty = || vec![Group::EMPTY; study.fields.len()];
    let add = |groups: &mut Vec<Group>, record: &Record| {
        for (group, &value) in groups.iter_mut().zip(&record.values) {
            group.add(value);
        }
    };
    if study.row == RowUnit::Record {
        let rows = records.iter().filter_map(|record| {
            let mut groups = empty();
            add(&mut groups, record);
            Some(finish(period(study, record.date)?, &record.levels, groups))
        });
        return rows.collect();
    }
    let mut groups: BTreeMap<(Period, Date, &[usize]), Vec<Group>> = BTreeMap::new();
    for record in records {
        if let Some(period) = period(study, record.date) {
            let key = (period, start(study.row, record.date), &record.levels[..]);
            add(groups.entry(key).or_insert_with(empty), record);
        }
    }
    let rows = groups.into_iter();
    rows.map(|((period, _, levels), groups)| finish(period, levels, groups))
        .collect()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn study(row: &str) -> Study {
        let field = |id: &str, combine: &str| {
            format!(
                r#"{{"id":"{id}","label":"x","meaning":"x","unit":"x","decimals":0,"min":0,"max":100,"combine":"{combine}","commercial":false}}"#
            )
        };
        let text = format!(
            r#"{{"format":1,"title":"x","purpose":"x","row":"{row}","first_period":"2024-01","last_period":"2024-02",
            "fields":[{},{}],"segments":[],"analysis":{{"kind":"benchmark","measures":[]}},
            "rules":{{"min_organizations":3,"min_rows":1,"min_group":3,"max_rows":100}}}}"#,
            field("sales", "sum"),
            field("price", "mean")
        );
        serde_json::from_str(&text).unwrap()
    }

    fn record(date: Date, sales: Option<i64>, price: Option<i64>) -> Record {
        Record {
            date,
            levels: Vec::new(),
            values: [sales, price]
                .map(|value| value.map(Amount::from_units))
                .to_vec(),
        }
    }

    fn values(row: &str, records: &[Record]) -> Vec<(String, Vec<Option<i64>>)> {
        rows(&study(row), records)
            .into_iter()
            .map(|row| (row.period.to_string(), row.values))
            .collect()
    }

    #[test]
    fn a_week_belongs_to_the_period_of_its_monday() {
        let records = [
            record(date(2024, 1, 29), Some(1), Some(10)),
            record(date(2024, 2, 4), Some(2), Some(20)),
            record(date(2024, 2, 5), Some(4), Some(30)),
        ];
        let january = ("2024-01".to_owned(), vec![Some(3), Some(15)]);
        let february = ("2024-02".to_owned(), vec![Some(4), Some(30)]);
        assert_eq!(values("week", &records), [january, february]);
    }

    #[test]
    fn a_sum_with_a_missing_part_is_missing() {
        let day = date(2024, 1, 8);
        let records = [record(day, Some(1), None), record(day, None, Some(7))];
        assert_eq!(values("day", &records)[0].1, [None, Some(7)]);
        assert_eq!(
            values("record", &records),
            [
                ("2024-01".to_owned(), vec![Some(1), None]),
                ("2024-01".to_owned(), vec![None, Some(7)]),
            ]
        );
    }

    #[test]
    fn an_average_rounds_to_the_nearest_digit() {
        let day = date(2024, 1, 8);
        let averages = [([1, 2], 2), ([-1, -2], -2), ([1, 1], 1), ([-1, 0], -1)];
        for (parts, expected) in averages {
            let records = parts.map(|price| record(day, Some(0), Some(price)));
            assert_eq!(values("month", &records)[0].1[1], Some(expected));
        }
    }

    #[test]
    fn small_parts_are_not_lost_before_the_sum() {
        let day = date(2024, 1, 8);
        let part = Some(Amount::Exact(DIGIT * 4 / 10));
        let small = Record {
            date: day,
            levels: Vec::new(),
            values: vec![part, part],
        };
        let records = vec![small; 5];
        assert_eq!(values("day", &records)[0].1, [Some(2), Some(0)]);
        assert_eq!(values("record", &records)[4].1, [Some(0), Some(0)]);
    }

    #[test]
    fn a_number_that_was_too_large_stays_outside_the_bounds() {
        let day = date(2024, 1, 8);
        let large = |amount| Record {
            date: day,
            levels: Vec::new(),
            values: vec![Some(amount), Some(amount)],
        };
        let limit = large(Amount::Exact(i128::MAX));
        let negative = large(Amount::TooLarge { negative: true });
        let opposite = large(Amount::from_units(i64::MIN));
        let over = [limit.clone(), limit, opposite.clone(), opposite];
        assert_eq!(values("day", &over)[0].1, [Some(i64::MAX); 2]);
        let under = [negative, record(day, Some(5), Some(5))];
        assert_eq!(values("day", &under)[0].1, [Some(i64::MIN); 2]);
    }

    #[test]
    fn records_of_other_periods_are_left_out() {
        let records = [
            record(date(2023, 12, 31), Some(1), Some(1)),
            record(date(2024, 3, 4), Some(1), Some(1)),
        ];
        for row in ["record", "day", "week", "month"] {
            assert_eq!(values(row, &records), []);
        }
    }
}
