//! From dated records to the rows that a study counts.

use std::collections::BTreeMap;

use guild_compute::Row;
use guild_study::{Combine, Period, RowUnit, Study};
use jiff::ToSpan;
use jiff::civil::Date;

/// One line of a file after the mapping.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// The day of the record.
    pub date: Date,
    /// The position of the category in each segment of the study.
    pub levels: Vec<usize>,
    /// The value of each field of the study, in units of its last digit. A missing value is `None`.
    pub values: Vec<Option<i64>>,
}

/// The records of one field that become one value.
#[derive(Clone, Copy, Default)]
struct Group {
    sum: i128,
    known: i128,
    missing: bool,
}

impl Group {
    fn add(&mut self, value: Option<i64>) {
        match value {
            Some(value) => {
                self.sum += i128::from(value);
                self.known += 1;
            }
            None => self.missing = true,
        }
    }

    /// A sum with a missing part would be too small, so it is missing too. An average uses the known values.
    fn combine(self, combine: Combine) -> Option<i64> {
        let total = match combine {
            Combine::Sum if self.missing => return None,
            Combine::Sum => self.sum,
            Combine::Mean if self.known == 0 => return None,
            Combine::Mean => {
                let doubled = 2 * self.sum + self.sum.signum() * self.known;
                doubled / (2 * self.known)
            }
        };
        // A number that does not fit is outside every bound, so the table rejects it.
        Some(i64::try_from(total).unwrap_or(if total < 0 { i64::MIN } else { i64::MAX }))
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

/// Puts the records of the periods of a study together into rows. Records of other periods are left out.
pub fn rows(study: &Study, records: &[Record]) -> Vec<Row> {
    let period_of = |day| {
        let period = Period::containing(study.first_period.unit(), day);
        (study.first_period..=study.last_period)
            .contains(&period)
            .then_some(period)
    };
    if study.row == RowUnit::Record {
        let rows = records.iter().filter_map(|record| {
            Some(Row {
                period: period_of(record.date)?,
                levels: record.levels.clone(),
                values: record.values.clone(),
            })
        });
        return rows.collect();
    }
    let mut groups: BTreeMap<(Date, &[usize]), Vec<Group>> = BTreeMap::new();
    for record in records {
        let day = start(study.row, record.date);
        if period_of(day).is_none() {
            continue;
        }
        let groups = groups
            .entry((day, &record.levels))
            .or_insert_with(|| vec![Group::default(); study.fields.len()]);
        for (group, &value) in groups.iter_mut().zip(&record.values) {
            group.add(value);
        }
    }
    let rows = groups.into_iter().filter_map(|((day, levels), groups)| {
        let values = study.fields.iter().zip(groups);
        Some(Row {
            period: period_of(day)?,
            levels: levels.to_vec(),
            values: values
                .map(|(field, group)| group.combine(field.combine))
                .collect(),
        })
    });
    rows.collect()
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
            values: vec![sales, price],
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
