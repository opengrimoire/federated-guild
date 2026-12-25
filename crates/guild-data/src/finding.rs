//! What a person must know, confirm or change before the rows of a file are used.

use guild_study::Period;
use serde::{Deserialize, Serialize};

use crate::file::ColumnRef;
use crate::survey::{Days, Example};

/// Of one hundred rows, how many can have a problem that a person only confirms. More of them mean that the connection is wrong.
const CONFIRMABLE: usize = 10;

/// What a finding needs from the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Need {
    /// The connection or the file must change.
    Change,
    /// The person must say that it is correct.
    Confirm,
    /// Nothing. It is only good to know.
    Nothing,
}

/// Rows with the same problem.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rows {
    /// How many they are.
    pub count: usize,
    /// Of how many.
    pub of: usize,
    /// The first one.
    pub first: Example,
}

impl Rows {
    fn need(&self) -> Need {
        if self.count * 100 > self.of * CONFIRMABLE {
            Need::Change
        } else {
            Need::Confirm
        }
    }
}

/// Something about a file, its connection or its rows. The texts and numbers in it are for the person at this computer only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Finding {
    /// The names of the columns are months. The table needs one row for each month.
    MonthColumns,
    /// Rows with content after the last name, for example because a decimal comma also divides the columns.
    WiderRows {
        /// The rows.
        rows: Rows,
    },
    /// Rows of a text file with more cells than the names, where the last ones are empty. A comma inside a number moves the cells after it, and then this is the only sign of it.
    ExtraCells {
        /// The rows.
        rows: Rows,
    },
    /// Rows of a text file that end too early.
    ShortRows {
        /// The rows.
        rows: Rows,
    },
    /// The workbook does not have the sheet of the connection.
    OtherSheet {
        /// The sheet of the connection.
        expected: String,
        /// The sheet that is read.
        used: String,
    },
    /// Other sheets have the same columns, and they are not read.
    SimilarSheets {
        /// Their names.
        sheets: Vec<String>,
    },
    /// The workbook has so many large sheets that the program did not look at these ones.
    UnknownSheets {
        /// Their names.
        sheets: Vec<String>,
    },
    /// Nothing says the date of a row.
    NoDate,
    /// A field or a segment has no source.
    NoSource {
        /// Its identifier.
        target: String,
    },
    /// The file does not have this column.
    MissingColumn {
        /// The column.
        column: ColumnRef,
    },
    /// Two fields use the same column.
    SameColumn {
        /// The column.
        column: ColumnRef,
    },
    /// The study changed the unit or the meaning of a field after the person connected it.
    ChangedField {
        /// The field.
        field: String,
    },
    /// The point or the comma can separate decimals or thousands.
    UnclearNumbers {
        /// The field.
        field: String,
        /// A number with two meanings.
        example: Example,
    },
    /// Some numbers use the point for the decimals and others the comma.
    MixedNumbers {
        /// The field.
        field: String,
        /// A number with a decimal point.
        point: Example,
        /// A number with a decimal comma.
        comma: Example,
    },
    /// A column has several currencies.
    MixedUnits {
        /// The field.
        field: String,
        /// The units.
        units: Vec<String>,
    },
    /// The file says another unit than the study.
    OtherUnit {
        /// The field.
        field: String,
        /// The unit of the file.
        unit: String,
    },
    /// The numbers probably need a factor.
    Factor {
        /// The field.
        field: String,
        /// The factor that probably fits.
        factor: String,
        /// The largest number of the file.
        largest: String,
    },
    /// The usual value is at least ten times larger or smaller than in the file that the person confirmed before.
    ChangedSize {
        /// The field.
        field: String,
        /// Whether the values are larger now.
        is_larger: bool,
        /// The largest value of the file, in the unit of the study.
        largest: String,
    },
    /// Cells with only a dash, which can mean zero or nothing.
    Dashes {
        /// The field.
        field: String,
        /// The first one.
        example: Example,
    },
    /// Cells that are not numbers. They become missing values.
    NotNumbers {
        /// The field.
        field: String,
        /// The rows.
        rows: Rows,
    },
    /// Cells without a value.
    MissingValues {
        /// The field.
        field: String,
        /// How many.
        count: usize,
        /// Of how many.
        of: usize,
    },
    /// Values outside the limits of the study. They become missing values.
    OutOfBounds {
        /// The field.
        field: String,
        /// How many rows of the study.
        count: usize,
        /// Of how many.
        of: usize,
        /// The smallest value of all rows.
        smallest: String,
        /// The largest value of all rows.
        largest: String,
    },
    /// The day and the month can change places.
    UnclearDates {
        /// A date with two meanings.
        example: Example,
    },
    /// Some dates start with the day and others with the month, or a program changed some of them.
    MixedDates {
        /// One date.
        one: Example,
        /// A date that does not agree with it.
        other: Example,
    },
    /// The study needs days, and the file has months.
    OnlyMonths {
        /// The first one.
        example: Example,
    },
    /// Dates that are plain numbers, as a workbook counts days.
    NumberDates {
        /// The first and the last one.
        days: Days,
    },
    /// Rows of other periods. They are left out.
    OtherPeriods {
        /// The rows.
        rows: Rows,
        /// Whether another order of the day, the month and the year puts many more rows inside the study.
        is_doubtful: bool,
    },
    /// Rows without a date. They are left out.
    WithoutDate {
        /// The rows.
        rows: Rows,
    },
    /// Rows with only the word "total" or similar are left out.
    Totals {
        /// The rows.
        rows: Rows,
        /// How many of them have a date, as a normal row.
        dated: usize,
    },
    /// Rows that start with the word "total" and have a date, or that have a month between rows with a day.
    MaybeTotals {
        /// The rows.
        rows: Rows,
    },
    /// A column that nothing uses says that some rows were cancelled.
    Cancelled {
        /// The column.
        column: ColumnRef,
        /// The rows.
        rows: Rows,
    },
    /// Rows that are equal to an earlier one.
    EqualRows {
        /// The rows.
        rows: Rows,
    },
    /// Texts that have no category.
    UnknownTexts {
        /// The segment.
        segment: String,
        /// The first texts, with their rows.
        texts: Vec<(String, usize)>,
        /// How many different texts.
        count: usize,
    },
    /// Texts that a filter does not know.
    UnknownFilterTexts {
        /// The column.
        column: ColumnRef,
        /// The first texts, with their rows.
        texts: Vec<(String, usize)>,
        /// How many different texts.
        count: usize,
    },
    /// The column has too many different texts for categories.
    TooManyTexts {
        /// The column.
        column: ColumnRef,
    },
    /// No row belongs to the periods of the study.
    NoRows {
        /// The days of the file.
        days: Option<Days>,
    },
    /// The study does not accept so many rows.
    TooManyRows {
        /// The rows.
        count: usize,
        /// The largest number.
        max: u32,
    },
    /// Periods of the study without any row.
    EmptyPeriods {
        /// The periods.
        periods: Vec<Period>,
    },
    /// A period has many days without a row, more than is usual in this file, so its totals can be too small.
    PartialPeriod {
        /// The period.
        period: Period,
        /// The most days without a row.
        empty: Days,
    },
}

impl Finding {
    /// What the person must do.
    pub fn need(&self) -> Need {
        match self {
            Self::MonthColumns
            | Self::WiderRows { .. }
            | Self::NoDate
            | Self::NoSource { .. }
            | Self::MissingColumn { .. }
            | Self::SameColumn { .. }
            | Self::UnclearNumbers { .. }
            | Self::MixedNumbers { .. }
            | Self::MixedUnits { .. }
            | Self::Dashes { .. }
            | Self::UnclearDates { .. }
            | Self::MixedDates { .. }
            | Self::OnlyMonths { .. }
            | Self::MaybeTotals { .. }
            | Self::EqualRows { .. }
            | Self::UnknownTexts { .. }
            | Self::UnknownFilterTexts { .. }
            | Self::TooManyTexts { .. }
            | Self::NoRows { .. }
            | Self::TooManyRows { .. } => Need::Change,
            // Some programs end each line with a separator, and not the line of the names.
            Self::ExtraCells { rows } if rows.count == rows.of => Need::Confirm,
            Self::ExtraCells { rows }
            | Self::ShortRows { rows }
            | Self::NotNumbers { rows, .. }
            | Self::WithoutDate { rows } => rows.need(),
            // Then the field would have almost no value.
            Self::OutOfBounds { count, of, .. } if count * 2 > *of => Need::Change,
            Self::OtherSheet { .. }
            | Self::SimilarSheets { .. }
            | Self::UnknownSheets { .. }
            | Self::Cancelled { .. }
            | Self::ChangedField { .. }
            | Self::OtherUnit { .. }
            | Self::Factor { .. }
            | Self::ChangedSize { .. }
            | Self::OutOfBounds { .. }
            | Self::NumberDates { .. }
            | Self::EmptyPeriods { .. }
            | Self::PartialPeriod { .. } => Need::Confirm,
            Self::Totals { dated, .. } if *dated > 0 => Need::Confirm,
            Self::OtherPeriods { is_doubtful, .. } if *is_doubtful => Need::Confirm,
            Self::Totals { .. } | Self::MissingValues { .. } | Self::OtherPeriods { .. } => {
                Need::Nothing
            }
        }
    }
}
