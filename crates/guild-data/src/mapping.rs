//! How the columns of a file answer the question of a study.
//!
//! A mapping holds what a person chose or confirmed. It has names of columns and texts of categories, and no row of the file.

use std::collections::BTreeMap;

use guild_compute::{Answers, FieldSource, SegmentSource, Sources};
use guild_study::{Combine, Field, Study};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::dates::DateOrder;
use crate::decimal::{Factor, Mark};
use crate::file::{Choices, ColumnRef, DataFile};

/// The version of the stored form.
const FORMAT: u32 = 1;
/// The largest stored connection.
const BYTES: usize = 1024 * 1024;
/// Different texts of a column that can be connected to categories or used in a filter.
pub(crate) const TEXTS: usize = 2_000;
/// Bytes of these texts together. A page shows them, so one text of a hostile file must not be as long as the file.
pub(crate) const TEXT_BYTES: usize = 128 * 1024;
/// Filters of one mapping.
const FILTERS: usize = 10;

/// The connection of a file with a study.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    /// How to read the file.
    pub choices: Choices,
    /// Where the date of a row is.
    pub date: Option<DateSource>,
    /// The source of each field, by its identifier.
    pub fields: BTreeMap<String, FieldLink>,
    /// The source of each segment, by its identifier.
    pub segments: BTreeMap<String, SegmentLink>,
    /// Which rows are used.
    pub filters: Vec<Filter>,
    /// What to do with rows that look like totals. Without a choice, a row with only the word is left out.
    pub totals: Option<Keep>,
    /// What to do with a row that is equal to an earlier one.
    pub equal_rows: Option<Keep>,
}

/// What a file looked like when a person confirmed its connection. It has names of columns and sizes, and no value of the file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    /// How many columns the file had.
    pub columns: usize,
    /// How many columns had each name that the connection uses.
    pub names: BTreeMap<String, usize>,
    /// The numbers of each field, by its identifier.
    pub fields: BTreeMap<String, FieldShape>,
}

/// What the numbers of a field looked like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldShape {
    /// The only mark of the numbers that had two meanings.
    pub doubtful: Option<Mark>,
    /// The power of ten of the usual value, in the unit of the study.
    pub size: Option<i32>,
}

impl Shape {
    /// The columns of a file that a mapping uses. The fields come later, from the values.
    pub(crate) fn of(file: &DataFile, mapping: &Mapping) -> Self {
        let names = mapping.columns().filter_map(|column| column.name.clone());
        Self {
            columns: file.columns.len(),
            names: names
                .map(|name| (name.clone(), count(file, &name)))
                .collect(),
            fields: BTreeMap::new(),
        }
    }

    /// Whether a column is still the same one. Its number can mean another column when there are more or fewer of them.
    pub(crate) fn has_same(&self, file: &DataFile, column: &ColumnRef) -> bool {
        file.column(column).is_some()
            && match &column.name {
                Some(name) => self.names.get(name) == Some(&count(file, name)),
                None => self.columns == file.columns.len(),
            }
    }
}

fn count(file: &DataFile, name: &str) -> usize {
    let names = file.columns.iter().map(|column| column.name.as_deref());
    names.filter(|&known| known == Some(name)).count()
}

/// A connection that a person confirmed, to begin with it for the next file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    format: u32,
    /// The connection.
    pub mapping: Mapping,
    /// The file that it was confirmed with.
    pub shape: Shape,
}

/// Whether some rows are used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keep {
    /// The rows are used.
    Keep,
    /// The rows are left out.
    LeaveOut,
}

/// Where the date of a row is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DateSource {
    /// One column.
    Column {
        /// The column.
        column: ColumnRef,
        /// The order of a date with only numbers, when the file does not prove it.
        order: Option<DateOrder>,
    },
    /// One column for each part.
    Parts {
        /// The year.
        year: ColumnRef,
        /// The month, as a number or a name.
        month: ColumnRef,
        /// The day.
        day: Option<ColumnRef>,
    },
}

/// The source of a field, with the words of the study that the person saw.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldLink {
    /// Where the numbers are.
    pub source: NumberSource,
    /// The unit of the field when the person connected it.
    pub unit: String,
    /// The meaning of the field when the person connected it.
    pub meaning: String,
    /// How rows were put together when the person connected it.
    pub combine: Combine,
}

impl FieldLink {
    /// Connects a field as the study describes it now.
    pub fn new(field: &Field, source: NumberSource) -> Self {
        Self {
            source,
            unit: field.unit.clone(),
            meaning: field.meaning.clone(),
            combine: field.combine,
        }
    }

    /// Whether the study still asks what the person connected.
    pub fn fits(&self, field: &Field) -> bool {
        self.unit == field.unit && self.meaning == field.meaning && self.combine == field.combine
    }
}

/// Where the numbers of a field are.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NumberSource {
    /// A column.
    Column {
        /// The column.
        column: ColumnRef,
        /// What separates the decimals, when the file does not prove it.
        mark: Option<Mark>,
        /// Changes the unit.
        factor: Factor,
        /// What a cell with only a dash means.
        dash: Option<Dash>,
    },
    /// Each row of the file counts as one.
    Rows,
}

impl NumberSource {
    /// A column that is read as the file shows it.
    pub fn column(column: ColumnRef) -> Self {
        Self::Column {
            column,
            mark: None,
            factor: Factor::default(),
            dash: None,
        }
    }
}

/// What a cell with only a dash means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dash {
    /// The number zero, as accountants write it.
    Zero,
    /// No value.
    Missing,
}

/// The source of a segment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SegmentLink {
    /// Every row has the same category.
    Constant {
        /// The identifier of the category.
        level: String,
    },
    /// The texts of a column.
    Column {
        /// The column.
        column: ColumnRef,
        /// The identifier of the category of each text. `None` leaves its rows out.
        texts: BTreeMap<String, Option<String>>,
    },
}

/// Uses only the rows with some texts in a column.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    /// The column.
    pub column: ColumnRef,
    /// What to do with each text.
    pub texts: BTreeMap<String, Keep>,
}

/// The stored mapping cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("the stored connection of the file is damaged or from another version")]
pub struct MappingError;

impl Saved {
    pub(crate) fn new(mapping: Mapping, shape: Shape) -> Self {
        Self {
            format: FORMAT,
            mapping,
            shape,
        }
    }

    /// The stored form.
    pub fn to_json(&self) -> Result<String, MappingError> {
        serde_json::to_string(self).map_err(|_| MappingError)
    }

    /// Reads the stored form.
    ///
    /// # Errors
    ///
    /// Fails for another version, or when something is larger than its limit.
    pub fn from_json(text: &str) -> Result<Self, MappingError> {
        if text.len() > BYTES {
            return Err(MappingError);
        }
        let saved: Self = serde_json::from_str(text).map_err(|_| MappingError)?;
        let mapping = &saved.mapping;
        let texts = mapping
            .segments
            .values()
            .map(|link| match link {
                SegmentLink::Constant { .. } => 0,
                SegmentLink::Column { texts, .. } => texts.len(),
            })
            .chain(mapping.filters.iter().map(|filter| filter.texts.len()))
            .max();
        let is_small = texts.unwrap_or(0) <= TEXTS && mapping.filters.len() <= FILTERS;
        if saved.format == FORMAT && is_small {
            Ok(saved)
        } else {
            Err(MappingError)
        }
    }
}

impl DateSource {
    /// The columns of the date.
    pub(crate) fn columns(&self) -> impl Iterator<Item = &ColumnRef> {
        let columns = match self {
            Self::Column { column, .. } => [Some(column), None, None],
            Self::Parts { year, month, day } => [Some(year), Some(month), day.as_ref()],
        };
        columns.into_iter().flatten()
    }
}

impl Mapping {
    /// Every column that it uses.
    fn columns(&self) -> impl Iterator<Item = &ColumnRef> {
        let fields = self.fields.values().filter_map(|link| match &link.source {
            NumberSource::Column { column, .. } => Some(column),
            NumberSource::Rows => None,
        });
        let segments = self.segments.values().filter_map(|link| match link {
            SegmentLink::Column { column, .. } => Some(column),
            SegmentLink::Constant { .. } => None,
        });
        let filters = self.filters.iter().map(|filter| &filter.column);
        let date = self.date.iter().flat_map(DateSource::columns);
        date.chain(fields).chain(segments).chain(filters)
    }

    /// What the history of the member compares between studies. The columns, the factors and the filters come from the person, and the readings from the file.
    pub(crate) fn sources(&self, study: &Study, readings: Readings) -> Option<Sources> {
        let Readings { rows, mut fields } = readings;
        let fields = study.fields.iter().map(|field| {
            let (column, factor) = match &self.fields.get(&field.id)?.source {
                NumberSource::Rows => ("rows".to_owned(), Factor::default().to_string()),
                NumberSource::Column { column, factor, .. } => {
                    (column_text(column), factor.to_string())
                }
            };
            let source = FieldSource {
                column,
                factor,
                answers: fields.remove(&field.id).unwrap_or_default(),
            };
            Some((field.id.clone(), source))
        });
        let segments = study.segments.iter().map(|segment| {
            let source = match self.segments.get(&segment.id)? {
                SegmentLink::Constant { level } => SegmentSource::Constant {
                    level: level.clone(),
                },
                SegmentLink::Column { column, texts } => SegmentSource::Texts {
                    column: column_text(column),
                    levels: texts.clone(),
                },
            };
            Some((segment.id.clone(), source))
        });
        let date = self.date.as_ref()?.columns().map(column_text).collect();
        let mut filters: BTreeMap<String, BTreeMap<String, bool>> = BTreeMap::new();
        for filter in &self.filters {
            let texts = filters.entry(column_text(&filter.column)).or_default();
            for (text, keep) in &filter.texts {
                // Two filters of one column keep only the rows that both keep.
                *texts.entry(text.clone()).or_insert(true) &= *keep == Keep::Keep;
            }
        }
        Some(Sources {
            date,
            filters,
            answers: rows,
            fields: fields.collect::<Option<_>>()?,
            segments: segments.collect::<Option<_>>()?,
        })
    }
}

/// How the doubts of a file were solved, by the person or by the file itself. A doubt that the file does not have is not here.
#[derive(Clone, Debug, Default)]
pub(crate) struct Readings {
    /// The doubts about the rows.
    pub(crate) rows: Answers,
    /// The doubts about the numbers of each field, by its identifier.
    pub(crate) fields: BTreeMap<String, Answers>,
}

/// A text that is equal only for the same column. The quotes keep names with digits and brackets apart.
fn column_text(column: &ColumnRef) -> String {
    match &column.name {
        Some(name) => format!("{name:?}[{}]", column.number),
        None => format!("[{}]", column.number),
    }
}
