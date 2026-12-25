//! The study format: what a group asks, with its canonical bytes, hash and validation.
//!
//! A study contains no floating-point number. Bounds are integers in the smallest unit of a field, for example cents, so every device reads exactly the same definition.

mod period;
mod validate;

use std::fmt;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub use period::{Period, PeriodError, PeriodUnit};
pub use validate::{Problem, limits};

/// The version of the format that this program reads and writes.
pub const FORMAT: u32 = 1;

/// Separates the hash of a study from any other hash of the project.
const HASH_DOMAIN: &[u8] = b"federated-guild/study/1\0";

/// A complete and exact question to a group. Each organization approves its hash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Study {
    /// Version of the format.
    pub format: u32,
    /// Short name that people read.
    pub title: String,
    /// Why the group wants to know this. It stays in the history of each organization.
    pub purpose: String,
    /// What one row means after the local preparation.
    pub row: RowUnit,
    /// The first period.
    pub first_period: Period,
    /// The last period, included.
    pub last_period: Period,
    /// The numbers that each organization connects to its own columns.
    pub fields: Vec<Field>,
    /// The categories that divide the rows.
    pub segments: Vec<Segment>,
    /// What the group calculates.
    pub analysis: Analysis,
    /// The rules that limit what a result can reveal.
    pub rules: Rules,
}

/// What one row means after the local preparation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowUnit {
    /// One record of the file, for example a sale or a customer.
    Record,
    /// All records of one day together.
    Day,
    /// All records of one week together. A week belongs to the period of its Monday.
    Week,
    /// All records of one month together.
    Month,
}

/// A number that each organization connects to one of its columns.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    /// Short identifier inside the study.
    pub id: String,
    /// Name that people read.
    pub label: String,
    /// What the number means exactly, for example whether it includes taxes.
    pub meaning: String,
    /// Unit, for example `MXN` or `nights`.
    pub unit: String,
    /// Digits after the decimal point. Values are rounded to them on the device.
    pub decimals: u8,
    /// Smallest accepted value, in units of the last digit.
    pub min: i64,
    /// Largest accepted value, in units of the last digit.
    pub max: i64,
    /// How several records become one row.
    pub combine: Combine,
    /// Whether competitors could use the number to coordinate, such as a price, a cost or a capacity. It needs a delay.
    pub commercial: bool,
}

/// How several records become one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Combine {
    /// Add the records.
    Sum,
    /// Take the average of the records.
    Mean,
}

/// A list of categories, such as the sectors.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    /// Short identifier inside the study.
    pub id: String,
    /// Name that people read.
    pub label: String,
    /// The accepted categories.
    pub levels: Vec<Level>,
}

/// One category.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    /// Short identifier inside the segment.
    pub id: String,
    /// Name that people read.
    pub label: String,
}

/// What the group calculates.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Analysis {
    /// A comparison with the group, for each period and category.
    Benchmark {
        /// The numbers to compare.
        measures: Vec<Measure>,
    },
    /// A linear model from protected sums.
    Regression(Regression),
}

/// The statistics of one field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Measure {
    /// Identifier of the field.
    pub field: String,
    /// What is calculated, without repetition.
    pub statistics: Vec<Statistic>,
}

/// One statistic of a field inside a cell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Statistic {
    /// The average and spread of all rows together. Large organizations count more.
    Rows,
    /// The average and spread of the averages of the organizations. Each organization counts the same.
    Organizations,
    /// How many rows fall between each pair of edges. The first and last edges are the bounds of the field.
    Histogram {
        /// The inner edges, in units of the last digit. A value equal to an edge belongs to the bin above it.
        edges: Vec<i64>,
    },
}

/// A linear model with a penalty.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Regression {
    /// The number that the model explains.
    pub target: Term,
    /// What explains it.
    pub features: Vec<Feature>,
    /// Whether each organization subtracts its own averages first, so that the group never learns its level.
    pub organization_effects: bool,
    /// How the size of the penalty is chosen.
    pub penalty: Penalty,
    /// The number of last periods that stay out of the training.
    pub test_periods: u32,
}

/// A field, as it enters a model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Term {
    /// Identifier of the field.
    pub field: String,
    /// A change of scale before the calculation.
    pub transform: Transform,
}

/// A change of scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transform {
    /// The value as it is.
    None,
    /// The natural logarithm, so that effects are proportional. The field must be positive.
    Log,
}

/// Something that explains the target.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Feature {
    /// A number.
    Number(Term),
    /// The position of the period inside the year.
    Season,
    /// The categories of a segment.
    Segment {
        /// Identifier of the segment.
        segment: String,
    },
}

/// How the size of the penalty is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Penalty {
    /// No penalty: ordinary least squares.
    None,
    /// Generalized cross-validation, which needs only the sums that the group already has.
    Automatic,
}

/// The rules that limit what a result can reveal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// Different organizations that each published cell needs.
    pub min_organizations: u32,
    /// Rows that an organization needs in a cell before it takes part in it.
    pub min_rows: u32,
    /// Members that must approve before the study starts.
    pub min_group: u32,
    /// Most rows of one organization in the whole study. The sums are proven to fit with this number.
    pub max_rows: u32,
}

/// The hash that an organization approves.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StudyHash(pub [u8; 32]);

impl fmt::Display for StudyHash {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|byte| write!(formatter, "{byte:02x}"))
    }
}

impl fmt::Debug for StudyHash {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "StudyHash({self})")
    }
}

/// Why some bytes are not a study.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    /// More bytes than any valid study needs.
    #[error("the study has {0} bytes, and the limit is {max}", max = limits::BYTES)]
    TooLarge(usize),
    /// Another version of the format.
    #[error("the study uses format {0}, and this program reads format {FORMAT}")]
    UnknownFormat(u32),
    /// Not the expected structure.
    #[error("the study cannot be read: {0}")]
    Syntax(#[from] serde_json::Error),
    /// The same content, written in another way. It would have another hash.
    #[error("the study is not written in its canonical form")]
    NotCanonical,
    /// A definition that contradicts itself or misses something.
    #[error("the study is not valid: {}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))]
    Invalid(Vec<Problem>),
}

/// Reads only the version, because another version can have any other content.
#[derive(Deserialize)]
struct FormatOnly {
    format: u32,
}

impl Study {
    /// Returns the only accepted bytes of this study: compact JSON, with the order of the definition.
    ///
    /// # Panics
    ///
    /// Never in practice: every part of a study has a JSON form.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("every part of a study has a JSON form")
    }

    /// Returns the hash that an organization approves.
    pub fn hash(&self) -> StudyHash {
        let mut hasher = Sha256::new();
        hasher.update(HASH_DOMAIN);
        hasher.update(self.canonical_bytes());
        StudyHash(hasher.finalize().into())
    }

    /// Reads a study that came from outside, and accepts only valid and canonical bytes.
    ///
    /// # Errors
    ///
    /// Returns the first reason that makes the bytes unacceptable.
    pub fn from_canonical_bytes(bytes: &[u8]) -> Result<Self, ReadError> {
        if bytes.len() > limits::BYTES {
            return Err(ReadError::TooLarge(bytes.len()));
        }
        let FormatOnly { format } = serde_json::from_slice(bytes)?;
        if format != FORMAT {
            return Err(ReadError::UnknownFormat(format));
        }
        let study: Self = serde_json::from_slice(bytes)?;
        if study.canonical_bytes() != bytes {
            return Err(ReadError::NotCanonical);
        }
        let problems = study.problems();
        if problems.is_empty() {
            Ok(study)
        } else {
            Err(ReadError::Invalid(problems))
        }
    }

    /// Finds a field by its identifier.
    pub fn field(&self, id: &str) -> Option<&Field> {
        self.fields.iter().find(|field| field.id == id)
    }

    /// Finds a segment by its identifier.
    pub fn segment(&self, id: &str) -> Option<&Segment> {
        self.segments.iter().find(|segment| segment.id == id)
    }

    /// The number of periods. It is zero when the last one comes before the first one.
    pub fn period_count(&self) -> usize {
        usize::try_from(self.last_period.since(self.first_period) + 1).unwrap_or(0)
    }

    /// The number of combinations of categories. It is one without segments.
    pub fn group_count(&self) -> usize {
        self.segments
            .iter()
            .map(|segment| segment.levels.len())
            .fold(1, usize::saturating_mul)
    }

    /// The number of cells: each combination of categories in each period.
    pub fn cell_count(&self) -> usize {
        self.period_count().saturating_mul(self.group_count())
    }

    /// The cell of a period and one category for each segment, or nothing when they are not part of the study.
    pub fn cell_index(&self, period: Period, levels: &[usize]) -> Option<usize> {
        if period.unit() != self.first_period.unit() || levels.len() != self.segments.len() {
            return None;
        }
        let position = usize::try_from(period.since(self.first_period)).ok()?;
        if position >= self.period_count() {
            return None;
        }
        self.segments
            .iter()
            .zip(levels)
            .try_fold(position, |index, (segment, &level)| {
                (level < segment.levels.len()).then(|| index * segment.levels.len() + level)
            })
    }

    /// The period and categories of a cell. It is the opposite of [`Study::cell_index`].
    pub fn cell_at(&self, index: usize) -> Option<(Period, Vec<usize>)> {
        if index >= self.cell_count() {
            return None;
        }
        let mut rest = index;
        let mut levels: Vec<usize> = Vec::with_capacity(self.segments.len());
        for segment in self.segments.iter().rev() {
            levels.push(rest % segment.levels.len());
            rest /= segment.levels.len();
        }
        levels.reverse();
        Some((self.first_period.plus(i32::try_from(rest).ok()?), levels))
    }
}

#[cfg(test)]
mod tests;
