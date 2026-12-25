//! What a member connected to a study, to recognize the same numbers in another study.

use std::collections::{BTreeMap, BTreeSet};

use guild_study::{Field, Study};
use serde::{Deserialize, Serialize};

/// How a doubt of a file was solved, such as what a dash means. The keys are words of the program that read the file. An answer is there only when the file had the doubt.
pub type Answers = BTreeMap<String, String>;

/// Whether the doubts that both files had were solved in the same way.
fn agree<Answer: PartialEq>(
    one: &BTreeMap<String, Answer>,
    other: &BTreeMap<String, Answer>,
) -> bool {
    one.iter()
        .all(|(key, answer)| other.get(key).is_none_or(|other| answer == other))
}

/// Whether two maps of texts agree and know at least one common text. Without a common text, nothing shows that both speak about the same column.
fn share<Answer: PartialEq>(
    one: &BTreeMap<String, Answer>,
    other: &BTreeMap<String, Answer>,
) -> bool {
    one.keys().any(|text| other.contains_key(text)) && agree(one, other)
}

/// The numbers and the rows that a member connected to a study. It has no value and no name of a file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sources {
    /// A text that is equal only for the same columns with the date of a row.
    pub date: String,
    /// Which rows are used: for each column with a filter, whether the rows with a text stay.
    pub filters: BTreeMap<String, BTreeMap<String, bool>>,
    /// How the doubts about the rows were solved.
    pub answers: Answers,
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
    /// How the doubts about the numbers were solved.
    pub answers: Answers,
}

impl FieldSource {
    /// Whether the same cell gives the same number in both.
    fn agrees(&self, other: &Self) -> bool {
        self.column == other.column
            && self.factor == other.factor
            && agree(&self.answers, &other.answers)
    }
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
        /// A text that is equal only for the same column.
        column: String,
        /// The identifier of the category of each text.
        levels: BTreeMap<String, Option<String>>,
    },
}

impl SegmentSource {
    /// Whether the same row has the same category in both. A text that only one of them knows is new in the file, so it changes no earlier row.
    fn agrees(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Constant { level }, Self::Constant { level: other }) => level == other,
            (
                Self::Texts { column, levels },
                Self::Texts {
                    column: other,
                    levels: others,
                },
            ) => column == other && share(levels, others),
            _ => false,
        }
    }
}

impl Sources {
    /// Whether both use the same rows of the file. A text that only one filter knows is new in the file, so it changes no earlier row.
    fn same_rows(&self, other: &Self) -> bool {
        self.date == other.date
            && self.filters.keys().eq(other.filters.keys())
            && self
                .filters
                .values()
                .zip(other.filters.values())
                .all(|(one, other)| share(one, other))
            && agree(&self.answers, &other.answers)
    }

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

/// Whether two fields ask for the same numbers, as far as their names say it. The unit and the meaning do not count: an administrator can change a word of them, and the other members would give the same numbers again.
pub(crate) fn same_name(one: &Field, other: &Field) -> bool {
    one.id == other.id || one.label.to_lowercase() == other.label.to_lowercase()
}

/// A study with the sources of this member.
#[derive(Clone, Copy)]
pub(crate) struct Connected<'a> {
    pub(crate) study: &'a Study,
    pub(crate) sources: &'a Sources,
}

impl<'a> Connected<'a> {
    fn source(self, field: &Field) -> Option<&'a FieldSource> {
        self.sources.fields.get(&field.id)
    }

    /// Pairs of fields that have the same numbers. An equal name is enough, because a column can have a new name.
    fn shared(self, other: Self) -> impl Iterator<Item = (&'a Field, &'a Field)> {
        let pairs = self
            .study
            .fields
            .iter()
            .flat_map(move |field| other.study.fields.iter().map(move |other| (field, other)));
        pairs.filter(move |(field, second)| {
            let columns = (self.source(field), other.source(second));
            same_name(field, second)
                || matches!(columns, (Some(one), Some(two)) if one.column == two.column)
        })
    }

    /// Whether two fields of both studies, by their identifiers, have the same numbers.
    pub(crate) fn same_numbers(self, field: &str, other: Self, second: &str) -> bool {
        self.shared(other)
            .any(|(one, two)| one.id == field && two.id == second)
    }

    pub(crate) fn shares_numbers(self, other: Self) -> bool {
        self.shared(other).next().is_some()
    }

    /// Whether both studies read the same numbers with other limits or decimals, or combine them in another way.
    pub(crate) fn changed_a_definition(self, other: Self) -> bool {
        let rules = |field: &Field| (field.min, field.max, field.decimals, field.combine as u8);
        self.shared(other)
            .any(|(field, second)| rules(field) != rules(second))
    }

    /// Whether both studies ask for the same numbers and this member would give others.
    ///
    /// The other members probably did not change. Then the difference between the two totals is the change of this member alone, and with another unit that is its complete value.
    pub(crate) fn changed_a_field(self, other: Self) -> bool {
        self.shared(other).any(|(field, second)| {
            let sources = (self.source(field), other.source(second));
            !matches!(sources, (Some(one), Some(two)) if one.agrees(two))
        })
    }

    /// Whether both use the same rows of the file and divide them in the same way.
    pub(crate) fn same_division(self, other: Self) -> bool {
        let (first, second) = (&self.study.segments, &other.study.segments);
        self.sources.same_rows(other.sources)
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
            column: "zone".to_owned(),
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
        let SegmentSource::Texts { levels, .. } = first.clone() else {
            unreachable!()
        };
        let column = "zone of the customer".to_owned();
        assert!(!first.agrees(&SegmentSource::Texts { column, levels }));
    }

    #[test]
    fn only_a_doubt_that_both_files_had_can_have_two_answers() {
        let source = |answers: &[(&str, &str)]| {
            let answers = answers.iter();
            FieldSource {
                column: "income".to_owned(),
                factor: "1".to_owned(),
                answers: answers
                    .map(|&(doubt, answer)| (doubt.to_owned(), answer.to_owned()))
                    .collect(),
            }
        };
        let zero = source(&[("dash", "zero")]);
        assert!(zero.agrees(&source(&[])) && source(&[]).agrees(&zero));
        assert!(zero.agrees(&source(&[("dash", "zero"), ("comma", "decimals")])));
        assert!(!zero.agrees(&source(&[("dash", "missing")])));
    }
}
