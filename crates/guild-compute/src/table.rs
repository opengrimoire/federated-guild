//! The local rows of one organization, already in the terms of a study.

use guild_study::{Period, Study};
use serde::{Deserialize, Serialize};

/// One row after the local preparation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// The period of the row.
    pub period: Period,
    /// The position of the category in each segment of the study.
    pub levels: Vec<usize>,
    /// The value of each field of the study, in units of its last digit. A missing value is `None`.
    pub values: Vec<Option<i64>>,
}

/// Rows that were checked against a study. They never leave the device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    rows: Vec<Row>,
}

/// Why some rows do not fit a study.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TableError {
    /// More rows than the study declares.
    #[error("there are {count} rows, and the study accepts {max}")]
    TooManyRows {
        /// Rows given.
        count: usize,
        /// Rows accepted.
        max: u32,
    },
    /// A row outside the periods or categories, or with another number of values.
    #[error("row {row} does not have the periods, categories and fields of the study")]
    Shape {
        /// Position of the row, from zero.
        row: usize,
    },
    /// A value outside the declared bounds. It is never cut to fit.
    #[error("row {row} has a value of `{field}` outside its bounds")]
    OutOfBounds {
        /// Position of the row, from zero.
        row: usize,
        /// Identifier of the field.
        field: String,
    },
}

impl Table {
    /// Checks every row against the study.
    ///
    /// # Errors
    ///
    /// Returns the first row that does not fit. No value is changed to make it fit.
    pub fn new(study: &Study, rows: Vec<Row>) -> Result<Self, TableError> {
        let max = study.rules.max_rows;
        if usize::try_from(max).is_ok_and(|max| rows.len() > max) {
            return Err(TableError::TooManyRows {
                count: rows.len(),
                max,
            });
        }
        for (position, row) in rows.iter().enumerate() {
            let known_cell = study.cell_index(row.period, &row.levels).is_some();
            if !known_cell || row.values.len() != study.fields.len() {
                return Err(TableError::Shape { row: position });
            }
            for (field, value) in study.fields.iter().zip(&row.values) {
                if value.is_some_and(|value| value < field.min || value > field.max) {
                    return Err(TableError::OutOfBounds {
                        row: position,
                        field: field.id.clone(),
                    });
                }
            }
        }
        Ok(Self { rows })
    }

    /// The checked rows.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
}
