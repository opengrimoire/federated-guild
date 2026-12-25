//! The sums of a linear model.
//!
//! The first sum counts organizations for each pair of columns. The second one adds products of columns. Everything that a model needs is in those products, so the shared model is equal to one that sees all rows, except for the rounding of the fixed-point numbers.

use std::ops::Range;

use guild_study::{Feature, Field, Regression, Study, Term, Transform};
use serde::{Deserialize, Serialize};

use crate::{ComputeError, Row, Table, check_length, organizations};

/// Every column is scaled to values from -1 to 1 and stored with this many fraction bits.
pub(crate) const FRACTION_BITS: u32 = 40;
const ONE: i64 = 1 << FRACTION_BITS;

/// An organization with one row has no variation that a model could use.
const MIN_ROWS: usize = 2;

/// How a field becomes a number from -1 to 1. The bounds of the study define it, so every member uses the same.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Scale {
    transform: Transform,
    unit: f64,
    center: f64,
    /// The size of one scaled unit, in the scale of the model.
    pub half_range: f64,
}

impl Scale {
    fn new(field: &Field, transform: Transform) -> Self {
        let mut scale = Self {
            transform,
            unit: 10_f64.powi(i32::from(field.decimals)),
            center: 0.0,
            half_range: 1.0,
        };
        let (low, high) = (scale.transformed(field.min), scale.transformed(field.max));
        scale.center = f64::midpoint(low, high);
        scale.half_range = (high - low) / 2.0;
        scale
    }

    fn transformed(&self, value: i64) -> f64 {
        let value = value as f64 / self.unit;
        match self.transform {
            Transform::None => value,
            Transform::Log => value.ln(),
        }
    }

    fn fixed(&self, value: i64) -> i64 {
        let scaled = (self.transformed(value) - self.center) / self.half_range;
        // The table already rejected values outside the bounds. This only removes the rounding of the last digit.
        (scaled.clamp(-1.0, 1.0) * ONE as f64).round() as i64
    }
}

/// One complete row of the model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Sample {
    /// Scaled values of the number features.
    numbers: Vec<i64>,
    /// Position of the category in each category feature.
    categories: Vec<usize>,
    /// Scaled value of the target.
    pub target: i64,
    /// Position of the period inside the year.
    pub season: usize,
    /// Position of the row in the table.
    pub row: usize,
}

/// A feature with categories.
struct Categories {
    /// Position among the segments of the study, or nothing for the season.
    segment: Option<usize>,
    /// Its columns before the selection.
    columns: Range<usize>,
}

/// The features of a study, divided by kind.
///
/// Before the selection, the columns are all numbers, then all categories, then the target.
pub(crate) struct Design<'a> {
    study: &'a Study,
    model: &'a Regression,
    target: (usize, Scale),
    numbers: Vec<(usize, Scale)>,
    categories: Vec<Categories>,
}

/// The parts of a model that enough organizations share.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegressionSelection {
    /// Number features that stay, as positions among the number features.
    pub numbers: Vec<usize>,
    /// Categories that stay for each category feature. `None` means that the whole feature leaves the model and its rows stay.
    pub categories: Vec<Option<Vec<usize>>>,
}

/// What a column of the model is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Column {
    /// The value of a field.
    Number {
        /// The field and its change of scale.
        term: Term,
    },
    /// Whether the row is in this position of the year. The effect is relative to the first position that stays.
    Season {
        /// Position inside the year, from zero.
        position: usize,
    },
    /// Whether the row has this category. The effect is relative to the first category that stays.
    Level {
        /// Identifier of the segment.
        segment: String,
        /// Identifier of the category.
        level: String,
    },
}

/// The periods that train the model. The others are only for tests.
pub fn training_periods(study: &Study, model: &Regression) -> Range<usize> {
    let test = usize::try_from(model.test_periods).unwrap_or(usize::MAX);
    0..study.period_count().saturating_sub(test)
}

/// The position of a pair of columns in the upper triangle, row by row.
fn pair_index(first: usize, second: usize, columns: usize) -> usize {
    first * (2 * columns - first + 1) / 2 + (second - first)
}

impl<'a> Design<'a> {
    pub fn new(study: &'a Study, model: &'a Regression) -> Result<Self, ComputeError> {
        let term = |term: &Term| {
            let position = study.fields.iter().position(|field| field.id == term.field);
            position
                .map(|index| (index, Scale::new(&study.fields[index], term.transform)))
                .ok_or(ComputeError::InvalidStudy)
        };
        let mut numbers = Vec::new();
        let mut kinds = Vec::new();
        for kind in &model.features {
            match kind {
                Feature::Number(number) => numbers.push(term(number)?),
                Feature::Season => {
                    let count = usize::try_from(study.first_period.unit().per_year())
                        .map_err(|_| ComputeError::InvalidStudy)?;
                    kinds.push((None, count));
                }
                Feature::Segment { segment } => {
                    let position = study
                        .segments
                        .iter()
                        .position(|known| known.id == *segment)
                        .ok_or(ComputeError::InvalidStudy)?;
                    kinds.push((Some(position), study.segments[position].levels.len()));
                }
            }
        }
        let mut next = numbers.len();
        let categories = kinds
            .into_iter()
            .map(|(segment, count)| {
                let columns = next..next + count;
                next = columns.end;
                Categories { segment, columns }
            })
            .collect();
        Ok(Self {
            study,
            model,
            target: term(&model.target)?,
            numbers,
            categories,
        })
    }

    /// The scale of the target.
    pub fn target_scale(&self) -> Scale {
        self.target.1
    }

    /// Fewest rows of an organization that takes part.
    fn min_rows(&self) -> usize {
        usize::try_from(self.study.rules.min_rows)
            .unwrap_or(usize::MAX)
            .max(MIN_ROWS)
    }

    /// Columns before the selection, with the target.
    fn all_columns(&self) -> usize {
        self.numbers.len()
            + self
                .categories
                .iter()
                .map(|feature| feature.columns.len())
                .sum::<usize>()
            + 1
    }

    fn feature_of(&self, column: usize) -> Option<usize> {
        self.categories
            .iter()
            .position(|feature| feature.columns.contains(&column))
    }

    fn sample(&self, position: usize, row: &Row) -> Option<Sample> {
        let fixed =
            |&(field, scale): &(usize, Scale)| Some(scale.fixed((*row.values.get(field)?)?));
        let category = |feature: &Categories| match feature.segment {
            Some(segment) => row.levels.get(segment).copied(),
            None => Some(row.period.position()),
        };
        Some(Sample {
            numbers: self.numbers.iter().map(fixed).collect::<Option<_>>()?,
            categories: self
                .categories
                .iter()
                .map(category)
                .collect::<Option<_>>()?,
            target: fixed(&self.target)?,
            season: row.period.position(),
            row: position,
        })
    }

    /// The complete rows inside a range of periods. A row with a missing value does not take part.
    pub fn samples(&self, table: &Table, periods: &Range<usize>) -> Vec<Sample> {
        let inside = |row: &Row| {
            usize::try_from(row.period.since(self.study.first_period))
                .is_ok_and(|period| periods.contains(&period))
        };
        let rows = table
            .rows()
            .iter()
            .enumerate()
            .filter(|(_, row)| inside(row));
        rows.filter_map(|(position, row)| self.sample(position, row))
            .collect()
    }

    /// The rows for the training. An organization with too few of them does not take part.
    pub fn training(&self, table: &Table) -> Vec<Sample> {
        let samples = self.samples(table, &training_periods(self.study, self.model));
        if samples.len() < self.min_rows() {
            Vec::new()
        } else {
            samples
        }
    }

    /// The number of values in the first sum.
    pub fn count_length(&self) -> usize {
        let columns = self.all_columns();
        columns - self.numbers.len() + columns * (columns + 1) / 2
    }

    /// The part of one organization in the first sum: whether it takes part, whether it has rows of each category, and whether each product of two columns contains something of it.
    pub fn counts(&self, table: &Table) -> Vec<i128> {
        let samples = self.training(table);
        let columns = self.all_columns();
        // One column of zeros and ones or scaled values for each sample.
        let value = |sample: &Sample, column: usize| {
            if column < self.numbers.len() {
                sample.numbers[column]
            } else {
                self.feature_of(column).map_or(sample.target, |feature| {
                    i64::from(
                        sample.categories[feature]
                            == column - self.categories[feature].columns.start,
                    )
                })
            }
        };
        let is_level = |column: usize| self.feature_of(column).is_some();
        let has_rows = |column: usize| samples.iter().any(|sample| value(sample, column) != 0);
        let active: Vec<bool> = (0..columns)
            .map(|column| {
                if self.model.organization_effects {
                    samples
                        .iter()
                        .any(|sample| value(sample, column) != value(&samples[0], column))
                } else if is_level(column) {
                    has_rows(column)
                } else {
                    !samples.is_empty()
                }
            })
            .collect();

        let mut vector = vec![i128::from(!samples.is_empty())];
        vector.extend((self.numbers.len()..columns - 1).map(|column| i128::from(has_rows(column))));
        for first in 0..columns {
            for second in first..columns {
                let together = active[first] && active[second];
                let shares_rows = || {
                    self.model.organization_effects
                        || !is_level(first)
                        || !is_level(second)
                        || samples
                            .iter()
                            .any(|sample| value(sample, first) != 0 && value(sample, second) != 0)
                };
                vector.push(i128::from(together && shares_rows()));
            }
        }
        vector
    }

    /// Chooses the parts of the model that at least `minimum` organizations share.
    ///
    /// The rows of a hidden category leave the model, as a hidden cell leaves a total. Without this, the difference between the total and the visible categories would show it. Organizations that can leave with those rows count against everything else, because nobody knows where else they were.
    pub fn select(
        &self,
        counts: &[i128],
        minimum: u32,
    ) -> Result<RegressionSelection, ComputeError> {
        check_length(counts, self.count_length())?;
        let counts = counts
            .iter()
            .map(|&count| organizations(count))
            .collect::<Result<Vec<_>, _>>()?;
        let columns = self.all_columns();
        let (head, pairs) = counts.split_at(columns - self.numbers.len());
        let mut state = Hiding {
            design: self,
            minimum,
            columns,
            presence: &head[1..],
            pairs,
            hidden: vec![false; columns],
            removed: vec![false; self.categories.len()],
        };
        state.settle();

        let target = columns - 1;
        if head[0] < state.needed(None, None)
            || state.count(target, target) < state.needed(None, None)
        {
            return Err(ComputeError::TooFewOrganizations);
        }
        let visible = |columns: &Range<usize>| -> Vec<usize> {
            columns
                .clone()
                .filter(|&column| !state.hidden[column])
                .map(|column| column - columns.start)
                .collect()
        };
        Ok(RegressionSelection {
            numbers: visible(&(0..self.numbers.len())),
            categories: self
                .categories
                .iter()
                .zip(&state.removed)
                .map(|(feature, removed)| (!removed).then(|| visible(&feature.columns)))
                .collect(),
        })
    }

    /// The columns of the model, in the order of the second sum.
    pub fn columns(&self, selection: &RegressionSelection) -> Result<Vec<Column>, ComputeError> {
        let terms: Vec<&Term> = self
            .model
            .features
            .iter()
            .filter_map(|feature| match feature {
                Feature::Number(term) => Some(term),
                Feature::Season | Feature::Segment { .. } => None,
            })
            .collect();
        if selection.categories.len() != self.categories.len() {
            return Err(ComputeError::InvalidStudy);
        }
        let mut columns = Vec::new();
        for &number in &selection.numbers {
            let term = *terms.get(number).ok_or(ComputeError::InvalidStudy)?;
            columns.push(Column::Number { term: term.clone() });
        }
        for (feature, levels) in self.categories.iter().zip(&selection.categories) {
            for &position in levels.iter().flatten().skip(1) {
                if position >= feature.columns.len() {
                    return Err(ComputeError::InvalidStudy);
                }
                columns.push(
                    feature
                        .segment
                        .map_or(Column::Season { position }, |segment| {
                            let segment = &self.study.segments[segment];
                            Column::Level {
                                segment: segment.id.clone(),
                                level: segment.levels[position].id.clone(),
                            }
                        }),
                );
            }
        }
        Ok(columns)
    }

    /// The size of one scaled unit of each column, in the scale of the model.
    pub fn column_sizes(&self, selection: &RegressionSelection) -> Result<Vec<f64>, ComputeError> {
        let indicators = self.columns(selection)?.len() - selection.numbers.len();
        let numbers = selection
            .numbers
            .iter()
            .map(|&number| self.numbers[number].1.half_range);
        Ok(numbers
            .chain(std::iter::repeat_n(1.0, indicators))
            .collect())
    }

    /// The scaled columns of one row, or nothing when the row has a hidden category.
    pub fn features(&self, selection: &RegressionSelection, sample: &Sample) -> Option<Vec<i64>> {
        let mut columns: Vec<i64> = selection
            .numbers
            .iter()
            .map(|&number| sample.numbers[number])
            .collect();
        for (levels, category) in selection.categories.iter().zip(&sample.categories) {
            let Some(levels) = levels else { continue };
            if !levels.contains(category) {
                return None;
            }
            columns.extend(
                levels
                    .iter()
                    .skip(1)
                    .map(|level| if level == category { ONE } else { 0 }),
            );
        }
        Some(columns)
    }

    /// The number of values in the second sum, for a number of columns that includes the target.
    fn value_length(&self, columns: usize) -> usize {
        let averages = if self.model.organization_effects {
            0
        } else {
            columns
        };
        2 + averages + columns * (columns + 1) / 2
    }

    /// The largest absolute value of one member in each position of the second sum.
    pub fn value_bounds(&self, selection: &RegressionSelection) -> Result<Vec<u128>, ComputeError> {
        let columns = self.columns(selection)?.len() + 1;
        let rows = u128::from(self.study.rules.max_rows);
        let one = u128::from(ONE.unsigned_abs());
        let averages = if self.model.organization_effects {
            0
        } else {
            columns
        };
        // The sum of squares around the average is never larger than the one around zero.
        let mut bounds = vec![1, rows];
        bounds.extend(std::iter::repeat_n(rows * one, averages));
        bounds.resize(self.value_length(columns), rows * one * one);
        Ok(bounds)
    }

    /// The part of one organization in the second sum.
    pub fn values(
        &self,
        table: &Table,
        selection: &RegressionSelection,
    ) -> Result<Vec<i128>, ComputeError> {
        let columns = self.columns(selection)?.len() + 1;
        let rows: Vec<Vec<i64>> = self
            .training(table)
            .iter()
            .filter_map(|sample| {
                let mut row = self.features(selection, sample)?;
                row.push(sample.target);
                Some(row)
            })
            .collect();
        if rows.len() < self.min_rows() {
            return Ok(vec![0; self.value_length(columns)]);
        }
        let count = i128::try_from(rows.len()).map_err(|_| ComputeError::TooLarge)?;
        let sums: Vec<i128> = (0..columns)
            .map(|column| rows.iter().map(|row| i128::from(row[column])).sum())
            .collect();
        let mut vector = vec![1, count];
        let effects = self.model.organization_effects;
        if !effects {
            vector.extend(&sums);
        }
        // The products use distances to a rounded average, and then correct the rounding.
        let centers: Vec<i128> = sums
            .iter()
            .map(|sum| if effects { sum.div_euclid(count) } else { 0 })
            .collect();
        let rests: Vec<i128> = sums
            .iter()
            .zip(&centers)
            .map(|(sum, center)| sum - center * count)
            .collect();
        for first in 0..columns {
            for second in first..columns {
                let products: i128 = rows
                    .iter()
                    .map(|row| {
                        (i128::from(row[first]) - centers[first])
                            * (i128::from(row[second]) - centers[second])
                    })
                    .sum();
                let correction = if effects {
                    rests[first] * rests[second] / count
                } else {
                    0
                };
                vector.push(products - correction);
            }
        }
        Ok(vector)
    }
}

/// The search for the parts of a model that must stay hidden.
struct Hiding<'a> {
    design: &'a Design<'a>,
    minimum: u32,
    columns: usize,
    /// Organizations with rows of each category.
    presence: &'a [u32],
    /// Organizations inside each product of two columns.
    pairs: &'a [u32],
    hidden: Vec<bool>,
    /// Category features that leave the model completely, so that their rows stay.
    removed: Vec<bool>,
}

impl Hiding<'_> {
    fn count(&self, first: usize, second: usize) -> u32 {
        self.pairs[pair_index(first.min(second), first.max(second), self.columns)]
    }

    /// How many organizations a product needs. Those that can leave with the rows of a hidden category do not count.
    fn needed(&self, first: Option<usize>, second: Option<usize>) -> u32 {
        // Without organization effects, a row that leaves does not change the other categories of its feature.
        let own = |feature: usize| {
            !self.design.model.organization_effects
                && [first, second]
                    .into_iter()
                    .flatten()
                    .any(|column| self.design.feature_of(column) == Some(feature))
        };
        let numbers = self.design.numbers.len();
        let mut needed = self.minimum;
        for (position, feature) in self.design.categories.iter().enumerate() {
            if !self.removed[position] && !own(position) {
                for column in feature
                    .columns
                    .clone()
                    .filter(|&column| self.hidden[column])
                {
                    needed = needed.saturating_add(self.presence[column - numbers]);
                }
            }
        }
        needed
    }

    /// The columns that are still in the model, without the target.
    fn candidates(&self) -> Vec<usize> {
        let removed = |column: usize| {
            self.design
                .feature_of(column)
                .is_some_and(|feature| self.removed[feature])
        };
        (0..self.columns - 1)
            .filter(|&column| !self.hidden[column] && !removed(column))
            .collect()
    }

    /// Hides columns until every product that stays has enough organizations.
    fn settle(&mut self) {
        loop {
            let weak: Vec<usize> = self
                .candidates()
                .into_iter()
                .filter(|&column| self.count(column, column) < self.needed(Some(column), None))
                .collect();
            let weak = if weak.is_empty() {
                self.weak_pair().into_iter().collect()
            } else {
                weak
            };
            if weak.is_empty() {
                return;
            }
            for column in weak {
                self.hidden[column] = true;
            }
            self.remove_empty_features();
        }
    }

    /// The weaker column of the first product with too few organizations. A product without organizations is zero and shows nothing.
    fn weak_pair(&self) -> Option<usize> {
        let target = self.columns - 1;
        let columns = self.candidates();
        for (position, &first) in columns.iter().enumerate() {
            for &second in columns[position + 1..].iter().chain([&target]) {
                let count = self.count(first, second);
                if count > 0 && count < self.needed(Some(first), Some(second)) {
                    let first_is_weaker = self.count(first, first) < self.count(second, second);
                    return Some(if second == target || first_is_weaker {
                        first
                    } else {
                        second
                    });
                }
            }
        }
        None
    }

    /// A feature without any category would remove every row, so it leaves the model alone. The search starts again, because its rows are back.
    fn remove_empty_features(&mut self) {
        let mut changed = false;
        for (position, feature) in self.design.categories.iter().enumerate() {
            if !self.removed[position] && feature.columns.clone().all(|column| self.hidden[column])
            {
                self.removed[position] = true;
                changed = true;
            }
        }
        if changed {
            self.hidden.fill(false);
        }
    }
}

/// A value of the second sum as a normal number.
pub(crate) fn from_fixed(value: i128, factors: i32) -> f64 {
    value as f64 * 2_f64.powi(-FRACTION_BITS.cast_signed() * factors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_each_pair_in_order() {
        let mut expected = 0;
        for first in 0..5 {
            for second in first..5 {
                assert_eq!(pair_index(first, second, 5), expected);
                expected += 1;
            }
        }
    }
}
