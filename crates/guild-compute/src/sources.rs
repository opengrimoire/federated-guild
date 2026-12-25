//! What a member connected to a study, to recognize the same numbers in another study.

use std::collections::{BTreeMap, BTreeSet};

use guild_study::{Field, Study};
use serde::{Deserialize, Serialize};

/// The numbers and the rows that a member connected to a study. It has no value and no name of a file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sources {
    /// Which rows of the file are used. It is equal only for the same filters.
    pub filter: String,
    /// The source of each field, by its identifier.
    pub fields: BTreeMap<String, FieldSource>,
    /// The source of each segment, by its identifier.
    pub segments: BTreeMap<String, SegmentSource>,
}

/// Where the numbers of a field come from.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldSource {
    /// A text that is equal only for the same column.
    pub column: String,
    /// The factor that changes the unit.
    pub factor: String,
}

/// Where the categories of a segment come from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SegmentSource {
    /// Every row has the same category.
    Constant {
        /// The identifier of the category.
        level: String,
    },
    /// The texts of a column. A text without a category leaves its rows out.
    Texts {
        /// The identifier of the category of each text.
        levels: BTreeMap<String, Option<String>>,
    },
}

impl SegmentSource {
    /// Whether the same row has the same category in both. A text that only one of them knows is new in the file, so it changes no earlier row.
    fn agrees(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Constant { level }, Self::Constant { level: other }) => level == other,
            (Self::Texts { levels }, Self::Texts { levels: others }) => {
                let mut shared = levels
                    .iter()
                    .filter_map(|(text, level)| Some((level, others.get(text)?)))
                    .peekable();
                shared.peek().is_some() && shared.all(|(level, other)| level == other)
            }
            _ => false,
        }
    }
}

impl Sources {
    /// Whether each field and segment of the study has a source, nothing else has one, and no column gives the numbers of two fields.
    pub fn fit(&self, study: &Study) -> bool {
        let fields: BTreeSet<&String> = study.fields.iter().map(|field| &field.id).collect();
        let segments: BTreeSet<&String> = study.segments.iter().map(|one| &one.id).collect();
        let columns: BTreeSet<&String> = self.fields.values().map(|one| &one.column).collect();
        fields == self.fields.keys().collect()
            && segments == self.segments.keys().collect()
            && columns.len() == self.fields.len()
    }
}

/// A study with the sources of this member.
#[derive(Clone, Copy)]
pub(crate) struct Connected<'a> {
    pub(crate) study: &'a Study,
    pub(crate) sources: &'a Sources,
}

impl<'a> Connected<'a> {
    pub(crate) fn column(self, field: &str) -> Option<&'a str> {
        let source = self.sources.fields.get(field)?;
        Some(source.column.as_str())
    }

    /// Pairs of fields that have the same numbers. An equal identifier is enough, because a column can have a new name.
    fn shared(self, other: Self) -> impl Iterator<Item = (&'a Field, &'a Field)> {
        let pairs = self
            .study
            .fields
            .iter()
            .flat_map(move |field| other.study.fields.iter().map(move |other| (field, other)));
        pairs.filter(move |(field, second)| self.same_numbers(&field.id, other, &second.id))
    }

    pub(crate) fn same_numbers(self, field: &str, other: Self, second: &str) -> bool {
        let column = self.column(field);
        field == second || (column.is_some() && column == other.column(second))
    }

    pub(crate) fn shares_numbers(self, other: Self) -> bool {
        self.shared(other).next().is_some()
    }

    /// Whether both studies ask for the same field and this member connected something else.
    ///
    /// The other members probably did not change. Then the difference between the two totals is the change of this member alone, and with another unit that is its complete value.
    pub(crate) fn changed_a_field(self, other: Self) -> bool {
        self.shared(other).any(|(field, second)| {
            let same_question = field.id == second.id
                && field.unit == second.unit
                && field.meaning == second.meaning;
            same_question
                && self.sources.fields.get(&field.id) != other.sources.fields.get(&second.id)
        })
    }

    /// Whether both use the same rows of the file and divide them in the same way.
    pub(crate) fn same_division(self, other: Self) -> bool {
        let (first, second) = (&self.study.segments, &other.study.segments);
        self.sources.filter == other.sources.filter
            && first.len() == second.len()
            && first.iter().zip(second).all(|(one, two)| {
                let levels = one.levels.iter().map(|level| &level.id);
                let sources = (
                    self.sources.segments.get(&one.id),
                    other.sources.segments.get(&two.id),
                );
                levels.eq(two.levels.iter().map(|level| &level.id))
                    && matches!(sources, (Some(one), Some(two)) if one.agrees(two))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(pairs: &[(&str, Option<&str>)]) -> SegmentSource {
        let pairs = pairs.iter();
        SegmentSource::Texts {
            levels: pairs
                .map(|&(text, level)| (text.to_owned(), level.map(str::to_owned)))
                .collect(),
        }
    }

    #[test]
    fn a_new_text_changes_no_earlier_row() {
        let first = texts(&[("Norte", Some("north")), ("Sur", None)]);
        let new = texts(&[
            ("Norte", Some("north")),
            ("Sur", None),
            ("Este", Some("east")),
        ]);
        assert!(first.agrees(&new) && new.agrees(&first));
        assert!(!first.agrees(&texts(&[("Norte", Some("south"))])));
        assert!(!first.agrees(&texts(&[("Sur", Some("south"))])));
        assert!(!first.agrees(&texts(&[("Este", Some("east"))])));
        let constant = |level: &str| SegmentSource::Constant {
            level: level.to_owned(),
        };
        assert!(constant("north").agrees(&constant("north")));
        assert!(!constant("north").agrees(&constant("south")));
        assert!(!constant("north").agrees(&first));
    }
}
