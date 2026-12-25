//! Protection against subtraction between studies.
//!
//! Two totals that differ by one member show the value of that member. The server could ask for them on purpose, or say that a sum failed and ask again without somebody. So each member keeps its own list of the totals that it helped to open, and refuses a new one that would isolate a few members.

use std::collections::{BTreeMap, BTreeSet};

use guild_study::{Analysis, Feature, Measure, PeriodUnit, Statistic, Study};
use serde::{Deserialize, Serialize};

use crate::{ComputeError, Selection, organizations, training_periods};

/// The span of the groups is calculated modulo this prime, `2^61 - 1`.
const PRIME: u128 = (1 << 61) - 1;

/// Above this number of combinations, the check refuses instead of searching.
const MAX_COMBINATIONS: usize = 100_000;

/// The total of one second sum that a member helped to open, or is about to open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    /// The study.
    pub study: Study,
    /// What this member connects to each field and segment of the study: a text that is equal only for the same column and the same categories.
    pub sources: BTreeMap<String, String>,
    /// The members inside the total.
    pub contributors: BTreeSet<String>,
    /// The total of the first sum.
    pub counts: Vec<i128>,
    /// The parts of the result that the total contains.
    pub selection: Selection,
}

/// Why a total must stay closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The difference between two totals would describe a few members.
    #[error("the group changed by too few members since an earlier result")]
    FewMembersDiffer,
    /// Several earlier totals together with this one would describe a few members.
    #[error("together with earlier results, this one would describe a few members")]
    Combination,
    /// The same numbers with other categories, periods or fields. The difference could show a part that was hidden.
    #[error("an earlier result has the same data divided in another way")]
    OtherDivision,
    /// A release that contradicts itself.
    #[error("the earlier result cannot be read")]
    Unreadable,
}

/// The first and last month of a study, counted from the year zero.
fn months(study: &Study, first: usize, count: usize) -> Option<(i64, i64)> {
    let length = 12 / i64::from(study.first_period.unit().per_year());
    let start = i64::from(study.first_period.year()) * 12
        + (i64::try_from(study.first_period.position()).ok()? + i64::try_from(first).ok()?)
            * length;
    Some((start, start + i64::try_from(count).ok()? * length))
}

/// The months whose rows are in the total.
fn released_months(study: &Study) -> Option<(i64, i64)> {
    match &study.analysis {
        Analysis::Benchmark { .. } => months(study, 0, study.period_count()),
        Analysis::Regression(model) => months(study, 0, training_periods(study, model).len()),
    }
}

/// Sums around the average of each organization mix with other sums only through a term of all organizations together, so they do not show the difference of one member with them.
fn within_organizations(study: &Study) -> bool {
    matches!(&study.analysis, Analysis::Regression(model) if model.organization_effects)
}

impl Release {
    fn source(&self, id: &str) -> Option<&str> {
        self.sources.get(id).map(String::as_str)
    }

    fn field_sources(&self) -> BTreeSet<Option<&str>> {
        self.study
            .fields
            .iter()
            .map(|field| self.source(&field.id))
            .collect()
    }

    /// The categories with their meaning for this member.
    fn division(&self) -> Vec<(Vec<&str>, Option<&str>)> {
        let segments = self.study.segments.iter();
        segments
            .map(|segment| {
                (
                    segment
                        .levels
                        .iter()
                        .map(|level| level.id.as_str())
                        .collect(),
                    self.source(&segment.id),
                )
            })
            .collect()
    }

    fn overlaps(&self, other: &Self) -> Result<bool, Refusal> {
        let (first, second) = (
            released_months(&self.study).ok_or(Refusal::Unreadable)?,
            released_months(&other.study).ok_or(Refusal::Unreadable)?,
        );
        let same_numbers = self
            .field_sources()
            .intersection(&other.field_sources())
            .next()
            .is_some();
        let same_kind = within_organizations(&self.study) == within_organizations(&other.study);
        Ok(same_numbers && same_kind && first.0 < second.1 && second.0 < first.1)
    }
}

/// Checks a total against the earlier ones of this member.
///
/// # Errors
///
/// Returns the first reason to keep the total closed.
pub fn refusal(earlier: &[Release], new: &Release) -> Result<(), Refusal> {
    let mut related = Vec::new();
    for release in earlier {
        if release.overlaps(new)? {
            related.push(release);
        }
    }
    let minimum = |release: &Release| release.study.rules.min_organizations;
    let strictest = related
        .iter()
        .map(|release| minimum(release))
        .chain([minimum(new)])
        .max()
        .unwrap_or(0);
    for release in &related {
        compare(release, new, strictest)?;
    }
    let groups: BTreeSet<_> = related
        .iter()
        .map(|release| &release.contributors)
        .chain([&new.contributors])
        .collect();
    if isolates_few(&groups.into_iter().collect::<Vec<_>>(), strictest) {
        Err(Refusal::Combination)
    } else {
        Ok(())
    }
}

/// Compares two totals about the same numbers.
fn compare(earlier: &Release, new: &Release, minimum: u32) -> Result<(), Refusal> {
    let same_group = earlier.contributors == new.contributors;
    match (&earlier.study.analysis, &new.study.analysis) {
        (Analysis::Regression(first), Analysis::Regression(second)) => {
            // A row with a missing value leaves the model, so other fields or periods mean other rows.
            let same_rows = first.features == second.features
                && first.target == second.target
                && earlier.field_sources() == new.field_sources()
                && earlier.study.fields.len() == new.study.fields.len()
                && released_months(&earlier.study) == released_months(&new.study)
                && earlier.study.rules.min_rows == new.study.rules.min_rows
                && earlier.division() == new.division();
            let uses_season =
                |model: &guild_study::Regression| model.features.contains(&Feature::Season);
            let same_season = !uses_season(first)
                || earlier.study.first_period.unit() == new.study.first_period.unit();
            if !same_rows || !same_season || earlier.counts.len() != new.counts.len() {
                return Err(Refusal::OtherDivision);
            }
            let mut pairs = earlier.counts.iter().zip(&new.counts);
            pairs.try_for_each(|(&first, &second)| few_differ(first, second, same_group, minimum))
        }
        (Analysis::Benchmark { measures: first }, Analysis::Benchmark { measures: second }) => {
            for measure in first {
                let source = earlier.source(&measure.field);
                for (position, other) in second.iter().enumerate() {
                    if source.is_some() && source == new.source(&other.field) {
                        let first_position =
                            first.iter().position(|known| known.field == measure.field);
                        let pair = (first_position.ok_or(Refusal::Unreadable)?, position);
                        compare_measures((earlier, first), (new, second), pair, minimum)?;
                    }
                }
            }
            Ok(())
        }
        _ => Err(Refusal::OtherDivision),
    }
}

/// Two counts are safe together when they are equal for the same group, or when many organizations are in the difference.
fn few_differ(first: i128, second: i128, same_group: bool, minimum: u32) -> Result<(), Refusal> {
    let difference = (first - second).unsigned_abs();
    let safe = difference >= u128::from(minimum)
        || (same_group && difference == 0)
        || (first == 0 && second == 0);
    if safe {
        Ok(())
    } else {
        Err(Refusal::FewMembersDiffer)
    }
}

/// A benchmark and its measures.
type Side<'a> = (&'a Release, &'a [Measure]);

fn edges(measure: &Measure) -> Option<&Vec<i64>> {
    measure
        .statistics
        .iter()
        .find_map(|statistic| match statistic {
            Statistic::Histogram { edges } => Some(edges),
            Statistic::Rows | Statistic::Organizations => None,
        })
}

/// The counts of each cell of one measure, with nothing for the hidden ones. The first count is for the whole cell, and the others are for the bins of its histogram.
fn visible_counts<'a>(side: Side<'a>, measure: usize) -> Result<Vec<Option<&'a [i128]>>, Refusal> {
    let (release, measures) = side;
    let Selection::Benchmark(selection) = &release.selection else {
        return Err(Refusal::Unreadable);
    };
    let lengths: Vec<usize> = measures
        .iter()
        .map(|measure| 1 + edges(measure).map_or(0, |edges| edges.len() + 1))
        .collect();
    let (stride, offset) = (
        lengths.iter().sum::<usize>(),
        lengths[..measure].iter().sum::<usize>(),
    );
    let mut cells = vec![None; release.study.cell_count()];
    for visible in selection
        .visible
        .iter()
        .filter(|visible| visible.measure == measure)
    {
        let start = visible.cell * stride + offset;
        let counts = release.counts.get(start..start + lengths[measure]);
        *cells.get_mut(visible.cell).ok_or(Refusal::Unreadable)? =
            Some(counts.ok_or(Refusal::Unreadable)?);
    }
    Ok(cells)
}

fn compare_measures(
    earlier: Side<'_>,
    new: Side<'_>,
    pair: (usize, usize),
    minimum: u32,
) -> Result<(), Refusal> {
    let (first, second) = (&earlier.0.study, &new.0.study);
    // A row without a known category leaves the study, so other categories mean other rows.
    if earlier.0.division() != new.0.division()
        || first.rules.min_rows != second.rules.min_rows
        || first.row != second.row
    {
        return Err(Refusal::OtherDivision);
    }
    let same_group = earlier.0.contributors == new.0.contributors;
    if let (Some(first), Some(second)) = (edges(&earlier.1[pair.0]), edges(&new.1[pair.1]))
        && first != second
    {
        return Err(Refusal::OtherDivision);
    }
    let (first_cells, second_cells) = (
        visible_counts(earlier, pair.0)?,
        visible_counts(new, pair.1)?,
    );
    let (first_unit, second_unit) = (first.first_period.unit(), second.first_period.unit());
    if first_unit == second_unit {
        for (cell, counts) in first_cells.iter().enumerate() {
            let (period, levels) = first.cell_at(cell).ok_or(Refusal::Unreadable)?;
            let other = second
                .cell_index(period, &levels)
                .and_then(|cell| second_cells[cell]);
            if let (Some(counts), Some(other)) = (counts, other) {
                let mut pairs = counts.iter().zip(other);
                pairs.try_for_each(|(&first, &second)| {
                    few_differ(first, second, same_group, minimum)
                })?;
            }
        }
        return Ok(());
    }
    // Months and quarters: the parts of a longer period add up to it. That is safe only when both contain exactly the same rows.
    let (long, short) = if first_unit > second_unit {
        (first, second)
    } else {
        (second, first)
    };
    let complete = |cells: &[Option<&[i128]>]| cells.iter().all(Option::is_some);
    let covers = {
        let (long, short) = (released_months(long), released_months(short));
        long.zip(short)
            .is_some_and(|(long, short)| short.0 <= long.0 && long.1 <= short.1)
    };
    let every_row = first.rules.min_rows == 1;
    if same_group && covers && every_row && complete(&first_cells) && complete(&second_cells) {
        Ok(())
    } else {
        Err(Refusal::OtherDivision)
    }
}

/// Whether some combination of the totals of these groups contains only a few members.
///
/// Members in exactly the same groups always appear together, so they form one class. A combination that contains only some classes exists when the groups lose rank without those classes.
fn isolates_few(groups: &[&BTreeSet<String>], minimum: u32) -> bool {
    let minimum = usize::try_from(minimum).unwrap_or(usize::MAX);
    let mut classes: BTreeMap<Vec<bool>, usize> = BTreeMap::new();
    for member in groups
        .iter()
        .flat_map(|group| group.iter())
        .collect::<BTreeSet<_>>()
    {
        *classes
            .entry(groups.iter().map(|group| group.contains(member)).collect())
            .or_default() += 1;
    }
    let classes: Vec<(Vec<bool>, usize)> = classes.into_iter().collect();
    let rank_without = |excluded: &[usize]| {
        let kept = classes
            .iter()
            .enumerate()
            .filter(|(index, _)| !excluded.contains(index));
        rank(
            kept.map(|(_, (class, _))| class.iter().map(|&inside| u128::from(inside)).collect())
                .collect(),
        )
    };
    let full = rank_without(&[]);
    // Depth first over the sets of classes with fewer members than the minimum.
    let mut pending: Vec<(Vec<usize>, usize)> = vec![(Vec::new(), 0)];
    let mut visited = 0;
    while let Some((chosen, size)) = pending.pop() {
        visited += 1;
        if visited > MAX_COMBINATIONS {
            return true;
        }
        if !chosen.is_empty() && rank_without(&chosen) < full {
            return true;
        }
        let next = chosen.last().map_or(0, |last| last + 1);
        for (index, (_, members)) in classes.iter().enumerate().skip(next) {
            if size + members < minimum {
                let mut larger = chosen.clone();
                larger.push(index);
                pending.push((larger, size + members));
            }
        }
    }
    false
}

/// The rank of a small matrix, by elimination modulo a large prime.
fn rank(mut rows: Vec<Vec<u128>>) -> usize {
    let width = rows.first().map_or(0, Vec::len);
    let mut rank = 0;
    for column in 0..width {
        let Some(pivot) = (rank..rows.len()).find(|&row| rows[row][column] != 0) else {
            continue;
        };
        rows.swap(rank, pivot);
        let (done, rest) = rows.split_at_mut(rank + 1);
        let pivot = &done[rank];
        for row in rest {
            let (factor, own) = (row[column], pivot[column]);
            for (value, &above) in row.iter_mut().zip(pivot) {
                // Multiplying the row by the pivot avoids a division.
                *value = (*value * own + (PRIME - factor) * above) % PRIME;
            }
        }
        rank += 1;
    }
    rank
}

impl Release {
    /// Checks that the counts and the selection belong to the study.
    ///
    /// # Errors
    ///
    /// Fails when a count is impossible or the lengths do not fit.
    pub fn check(&self) -> Result<(), ComputeError> {
        crate::check_length(&self.counts, crate::count_length(&self.study)?)?;
        self.counts
            .iter()
            .try_for_each(|&count| organizations(count).map(|_| ()))?;
        crate::value_bounds(&self.study, &self.selection).map(|_| ())
    }
}

/// Periods are ordered by their length.
const _: () = assert!((PeriodUnit::Month as u8) < (PeriodUnit::Quarter as u8));

#[cfg(test)]
mod tests {
    use super::*;

    fn group(members: std::ops::Range<u32>) -> BTreeSet<String> {
        members.map(|member| format!("m{member:03}")).collect()
    }

    #[test]
    fn finds_the_member_that_three_groups_isolate() {
        let (first, second, all) = (group(0..5), group(5..10), group(0..11));
        assert!(!isolates_few(&[&first, &second], 5));
        assert!(!isolates_few(&[&first, &all], 5));
        assert!(isolates_few(&[&first, &second, &all], 5));
    }

    #[test]
    fn accepts_groups_that_grow_by_many_members() {
        let groups: Vec<_> = (1..5).map(|size| group(0..size * 6)).collect();
        assert!(!isolates_few(&groups.iter().collect::<Vec<_>>(), 5));
    }

    #[test]
    fn finds_one_member_more_or_less() {
        assert!(isolates_few(&[&group(0..10), &group(0..9)], 3));
        assert!(!isolates_few(&[&group(0..10), &group(0..10)], 3));
    }

    #[test]
    fn calculates_the_rank() {
        assert_eq!(rank(vec![vec![1, 1, 0], vec![0, 1, 1], vec![1, 2, 1]]), 2);
        assert_eq!(rank(vec![vec![0, 1], vec![1, 0]]), 2);
        assert_eq!(rank(Vec::new()), 0);
    }
}
