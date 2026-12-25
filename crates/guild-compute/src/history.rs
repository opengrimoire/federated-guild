//! Protection against subtraction between studies.
//!
//! Two totals that differ by one member show the value of that member. The server could ask for them on purpose, or say that a sum failed and ask again without somebody. So each member keeps its own list of the totals that it helped to open, and refuses a new one that would isolate a few members.
//!
//! A member knows only the totals that it took part in. Totals of other groups can complete a combination that it cannot see. The runtime makes this impossible inside one study, and `docs/privacy.md` states the limit between studies.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use guild_study::{Analysis, Feature, Measure, PeriodUnit, Study};
use serde::{Deserialize, Serialize};

use crate::sources::{Connected, Sources, same_name};
use crate::{ComputeError, Selection, organizations, still_enough, training_periods};

/// The total of one second sum that a member helped to open, or is about to open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    /// The study.
    pub study: Study,
    /// What this member connected to the study.
    pub sources: Sources,
    /// The members inside the total.
    pub contributors: BTreeSet<String>,
    /// Members that are in the counts and not in the total. Nobody knows in which counts they are.
    pub lost: u32,
    /// The loss that the selection was chosen for. The second attempt of a sum uses the loss that the first one showed, and hides more.
    pub assumed_lost: u32,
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
    /// Three or more groups about the same numbers, where one does not contain the other. Some combination of them can describe a few members.
    #[error("together with earlier results, this one could describe a few members")]
    Combination,
    /// The same numbers with other categories, periods or fields. The difference could show a part that was hidden.
    #[error("an earlier result has the same data divided in another way")]
    OtherDivision,
    /// The same question with another column, another unit, other limits or another reading of the file. The difference could show the change of a few members.
    #[error("an earlier result used other numbers for the same field")]
    OtherNumbers,
    /// This member took part in a study about the same months, and its record is not here.
    #[error("the record of an earlier study about the same months is not here")]
    MissingRecord,
    /// A release that contradicts itself.
    #[error("the record of a result contradicts itself")]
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
    /// The study and what this member connected to it.
    pub fn origin(&self) -> (&Study, &Sources) {
        (&self.study, &self.sources)
    }

    /// The members inside the total, for [`members_refusal`].
    pub fn group(&self) -> EarlierGroup<'_> {
        EarlierGroup {
            study: &self.study,
            sources: Some(&self.sources),
            contributors: &self.contributors,
        }
    }

    fn connected(&self) -> Connected<'_> {
        Connected {
            study: &self.study,
            sources: &self.sources,
        }
    }
}

/// Whether two studies have rows of the same month.
fn share_months(one: &Study, other: &Study) -> Result<bool, Refusal> {
    let (first, second) = (
        released_months(one).ok_or(Refusal::Unreadable)?,
        released_months(other).ok_or(Refusal::Unreadable)?,
    );
    Ok(first.0 < second.1 && second.0 < first.1)
}

/// Whether two studies can ask about the same numbers, for somebody that does not know the columns. An equal name or label of a field is enough.
fn overlap_by_name(one: &Study, other: &Study) -> Result<bool, Refusal> {
    let same_field = one
        .fields
        .iter()
        .any(|field| other.fields.iter().any(|other| same_name(field, other)));
    Ok(same_field && share_months(one, other)?)
}

/// Whether two studies of this member ask about the same numbers in some month.
fn overlap(one: Connected<'_>, other: Connected<'_>) -> Result<bool, Refusal> {
    let same_kind = within_organizations(one.study) == within_organizations(other.study);
    Ok(one.shares_numbers(other) && same_kind && share_months(one.study, other.study)?)
}

/// Whether the definitions of two studies select or divide the same rows in another way. Only equal divisions can be compared cell by cell.
fn divides_differently(one: &Study, other: &Study) -> bool {
    let covers = |long: &Study, short: &Study| {
        released_months(long)
            .zip(released_months(short))
            .is_some_and(|(long, short)| short.0 <= long.0 && long.1 <= short.1)
    };
    let (first, second) = (one.first_period.unit(), other.first_period.unit());
    let same_periods = match first.cmp(&second) {
        Ordering::Equal => true,
        // The parts of a longer period add up to it only when both contain exactly the same rows.
        Ordering::Greater => one.rules.min_rows == 1 && covers(one, other),
        Ordering::Less => one.rules.min_rows == 1 && covers(other, one),
    };
    one.row != other.row || one.rules.min_rows != other.rules.min_rows || !same_periods
}

/// Checks the definition of the numbers against every study that got numbers of this member, also when it ended after its counts.
///
/// A value outside the limits of a field becomes missing. So another limit moves only the organizations with values between both limits, and the difference shows them. The answer depends only on the definitions and never on the values of this member.
///
/// # Errors
///
/// Fails when the same numbers have other limits, other decimals or another way to combine them.
pub fn definition_refusal<'a>(
    earlier: impl IntoIterator<Item = (&'a Study, &'a Sources)>,
    study: &Study,
    sources: &Sources,
) -> Result<(), Refusal> {
    let new = Connected { study, sources };
    for (study, sources) in earlier {
        let earlier = Connected { study, sources };
        if overlap(earlier, new)? && earlier.changed_a_definition(new) {
            return Err(Refusal::OtherNumbers);
        }
    }
    Ok(())
}

/// Checks what a member connects to a study against what it connected to earlier ones, before it approves and before it sends numbers. After that the others can open the total without its help.
///
/// # Errors
///
/// Fails when the same field has other numbers or limits, or when the same numbers have other rows, periods or categories. The total would stay closed later for the same reason.
pub fn sources_refusal<'a>(
    earlier: impl IntoIterator<Item = (&'a Study, &'a Sources)>,
    study: &Study,
    sources: &Sources,
) -> Result<(), Refusal> {
    let new = Connected { study, sources };
    for (study, sources) in earlier {
        let earlier = Connected { study, sources };
        if !overlap(earlier, new)? {
            continue;
        }
        if earlier.changed_a_definition(new) || earlier.changed_a_field(new) {
            return Err(Refusal::OtherNumbers);
        }
        if divides_differently(earlier.study, new.study) || !earlier.same_division(new) {
            return Err(Refusal::OtherDivision);
        }
    }
    Ok(())
}

/// Checks a study against the ones that this member took part in without a record here, for example after it came back from an old copy.
///
/// Nobody here knows which columns and which members those studies had. So every study about the same months could have the same numbers.
///
/// # Errors
///
/// Fails when a month is in both studies.
pub fn missing_refusal<'a>(
    missing: impl IntoIterator<Item = &'a Study>,
    study: &Study,
) -> Result<(), Refusal> {
    let new = released_months(study).ok_or(Refusal::Unreadable)?;
    for study in missing {
        let earlier = released_months(study).ok_or(Refusal::Unreadable)?;
        if earlier.0 < new.1 && new.0 < earlier.1 {
            return Err(Refusal::MissingRecord);
        }
    }
    Ok(())
}

/// Checks a total against the earlier ones of this member.
///
/// # Errors
///
/// Returns the first reason to keep the total closed.
pub fn refusal(earlier: &[Release], new: &Release) -> Result<(), Refusal> {
    new.check().map_err(|_| Refusal::Unreadable)?;
    let mut related = Vec::new();
    for release in earlier {
        release.check().map_err(|_| Refusal::Unreadable)?;
        if overlap(release.connected(), new.connected())? {
            related.push(release);
        }
    }
    sources_refusal(
        earlier.iter().map(Release::origin),
        &new.study,
        &new.sources,
    )?;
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
    allowed_together(groups)
}

/// A group in counts or in a result that this member knows.
#[derive(Clone, Copy, Debug)]
pub struct EarlierGroup<'a> {
    /// The study.
    pub study: &'a Study,
    /// What this member connected to it, or nothing when it sent no numbers.
    pub sources: Option<&'a Sources>,
    /// The members inside.
    pub contributors: &'a BTreeSet<String>,
}

/// Checks the members of a new study against the earlier groups that this member knows: at the start with the complete group, before any number leaves, and again with the members inside each sum, before the signature that opens it.
///
/// Every sum says who has data. So two groups that differ by one member show in which cells that member has data, even if the later sums never happen. Members that left and members that joined count apart, because the numbers of some do not cover the numbers of others: a difference has nobody or many members on each side.
///
/// [`refusal`] compares the results cell by cell after this.
///
/// # Errors
///
/// Returns the first reason to stop.
pub fn members_refusal<'a>(
    earlier: impl IntoIterator<Item = EarlierGroup<'a>>,
    study: &Study,
    sources: &Sources,
    members: &BTreeSet<String>,
) -> Result<(), Refusal> {
    let new = Connected { study, sources };
    let mut groups = BTreeSet::from([members]);
    let mut minimum = study.rules.min_organizations;
    for group in earlier {
        // The counts say who has data in every kind of study, so the kind does not matter here.
        let is_related = match group.sources {
            Some(sources) => {
                let earlier = Connected {
                    study: group.study,
                    sources,
                };
                earlier.shares_numbers(new) && share_months(group.study, study)?
            }
            None => overlap_by_name(group.study, study)?,
        };
        if is_related {
            groups.insert(group.contributors);
            minimum = minimum.max(group.study.rules.min_organizations);
        }
    }
    let minimum = usize::try_from(minimum).unwrap_or(usize::MAX);
    let is_safe = |one: &BTreeSet<String>, other: &BTreeSet<String>| {
        let alone = one.difference(other).count();
        alone == 0 || alone >= minimum
    };
    if groups
        .iter()
        .any(|group| !is_safe(group, members) || !is_safe(members, group))
    {
        return Err(Refusal::FewMembersDiffer);
    }
    allowed_together(groups)
}

/// A study with a signed group, or one that is about to get it.
#[derive(Clone, Debug)]
pub struct FrozenStudy<'a, T> {
    /// The study.
    pub study: &'a Study,
    /// Its group.
    pub members: BTreeSet<T>,
}

impl<T: Ord> FrozenStudy<'_, T> {
    /// Whether both studies can ask about the same numbers. Only the members know their columns, so an equal name or label of a field is enough.
    fn overlaps(&self, other: &Self) -> Result<bool, Refusal> {
        overlap_by_name(self.study, other.study)
    }
}

/// Checks the group of a new study against the earlier groups of the same administrator, before a signature freezes it.
///
/// A member cannot see the totals of a group that it was not in. The server says who approved, so it could hide approvals to get two separate groups, and then both of them together with one more member. The administrator signed every group, so its program sees all three.
///
/// # Errors
///
/// Fails when three or more groups about the same numbers do not contain each other.
pub fn group_refusal<T: Ord>(
    earlier: &[FrozenStudy<'_, T>],
    new: &FrozenStudy<'_, T>,
) -> Result<(), Refusal> {
    let mut groups = BTreeSet::from([&new.members]);
    for frozen in earlier {
        if frozen.overlaps(new)? {
            groups.insert(&frozen.members);
        }
    }
    allowed_together(groups)
}

/// Two groups are the work of the comparison of pairs. More of them must only grow.
fn allowed_together<T: Ord>(groups: BTreeSet<&BTreeSet<T>>) -> Result<(), Refusal> {
    if groups.len() < 3 || each_contains_the_smaller_ones(groups) {
        Ok(())
    } else {
        Err(Refusal::Combination)
    }
}

/// Whether the groups only grow, from the smallest to the largest.
///
/// Then every combination of their totals is a combination of the first group and of the members that each step adds. The comparison of pairs already requires that each step adds enough members in every cell. For other groups, the counts of the cells do not say how many members a combination isolates.
fn each_contains_the_smaller_ones<T: Ord>(groups: BTreeSet<&BTreeSet<T>>) -> bool {
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|group| group.len());
    groups.windows(2).all(|pair| pair[0].is_subset(pair[1]))
}

/// What two releases have in common, to compare their counts.
#[derive(Clone, Copy)]
struct Pair {
    same_group: bool,
    lost: (i128, i128),
    minimum: i128,
}

impl Pair {
    fn new(earlier: &Release, new: &Release, minimum: u32) -> Self {
        Self {
            same_group: earlier.contributors == new.contributors,
            lost: (earlier.lost.into(), new.lost.into()),
            minimum: minimum.into(),
        }
    }

    /// Two counts are safe together when the same members are in both, or when many organizations are in the difference.
    ///
    /// A lost member can be in a count and not in its total. So the real difference can be smaller than the one of the counts, by as many members as both releases lost.
    fn check(self, first: i128, second: i128) -> Result<(), Refusal> {
        let difference = first - second;
        let explained = (-self.lost.1..=self.lost.0).contains(&difference);
        let safe = difference.abs() >= self.minimum + self.lost.0 + self.lost.1
            || (self.same_group && explained)
            || (first == 0 && second == 0);
        if safe {
            Ok(())
        } else {
            Err(Refusal::FewMembersDiffer)
        }
    }
}

/// Whether two models use exactly the same rows. A row with a missing value or a hidden category leaves a model, so other fields, periods or categories mean other rows.
fn same_rows(earlier: &Release, new: &Release) -> bool {
    let (Analysis::Regression(first), Analysis::Regression(second)) =
        (&earlier.study.analysis, &new.study.analysis)
    else {
        return false;
    };
    let combined = |release: &Release| -> BTreeSet<_> {
        let fields = release.study.fields.iter();
        fields
            .map(|field| {
                let source = release.sources.fields.get(&field.id);
                (source.cloned(), field.combine as u8)
            })
            .collect()
    };
    let seasonal = first.features.contains(&Feature::Season);
    first.features == second.features
        && first.target == second.target
        && combined(earlier) == combined(new)
        && earlier.study.fields.len() == new.study.fields.len()
        && earlier.study.row == new.study.row
        && earlier.study.rules.min_rows == new.study.rules.min_rows
        && released_months(&earlier.study) == released_months(&new.study)
        && (!seasonal || earlier.study.first_period.unit() == new.study.first_period.unit())
        && earlier.connected().same_division(new.connected())
        && earlier.selection == new.selection
}

/// Compares two totals about the same numbers.
fn compare(earlier: &Release, new: &Release, minimum: u32) -> Result<(), Refusal> {
    match (&earlier.study.analysis, &new.study.analysis) {
        (Analysis::Regression(_), Analysis::Regression(_)) => {
            if !same_rows(earlier, new) || earlier.counts.len() != new.counts.len() {
                return Err(Refusal::OtherDivision);
            }
            let pair = Pair::new(earlier, new, minimum);
            let mut counts = earlier.counts.iter().zip(&new.counts);
            counts.try_for_each(|(&first, &second)| pair.check(first, second))
        }
        (Analysis::Benchmark { measures: first }, Analysis::Benchmark { measures: second }) => {
            let same_numbers = |first: &str, second: &str| {
                let earlier = earlier.connected();
                earlier.same_numbers(first, new.connected(), second)
            };
            for (position, measure) in first.iter().enumerate() {
                for (other_position, other) in second.iter().enumerate() {
                    if same_numbers(&measure.field, &other.field) {
                        compare_measures(
                            (earlier, first, position),
                            (new, second, other_position),
                            minimum,
                        )?;
                    }
                }
            }
            Ok(())
        }
        _ => Err(Refusal::OtherDivision),
    }
}

/// A benchmark, its measures and the position of one of them.
type Side<'a> = (&'a Release, &'a [Measure], usize);

/// The count of each cell of one measure, with nothing for the hidden ones.
fn visible_counts(side: Side<'_>) -> Result<Vec<Option<i128>>, Refusal> {
    let (release, measures, measure) = side;
    let Selection::Benchmark(selection) = &release.selection else {
        return Err(Refusal::Unreadable);
    };
    let mut cells = vec![None; release.study.cell_count()];
    for visible in selection
        .visible
        .iter()
        .filter(|visible| visible.measure == measure)
    {
        let count = release.counts.get(visible.cell * measures.len() + measure);
        *cells.get_mut(visible.cell).ok_or(Refusal::Unreadable)? =
            Some(*count.ok_or(Refusal::Unreadable)?);
    }
    Ok(cells)
}

fn compare_measures(earlier: Side<'_>, new: Side<'_>, minimum: u32) -> Result<(), Refusal> {
    let (first, second) = (&earlier.0.study, &new.0.study);
    // A row without a known category leaves the study, so other categories mean other rows.
    if divides_differently(first, second) || !earlier.0.connected().same_division(new.0.connected())
    {
        return Err(Refusal::OtherDivision);
    }
    let pair = Pair::new(earlier.0, new.0, minimum);
    let (first_cells, second_cells) = (visible_counts(earlier)?, visible_counts(new)?);
    let (first_unit, second_unit) = (first.first_period.unit(), second.first_period.unit());
    if first_unit == second_unit {
        for (cell, count) in first_cells.iter().enumerate() {
            let (period, levels) = first.cell_at(cell).ok_or(Refusal::Unreadable)?;
            let other = second
                .cell_index(period, &levels)
                .and_then(|cell| second_cells[cell]);
            if let (Some(count), Some(other)) = (*count, other) {
                pair.check(count, other)?;
            }
        }
        return Ok(());
    }
    // Months and quarters with the same rows: a hidden part of one could still show through the other.
    let complete = |cells: &[Option<i128>]| cells.iter().all(Option::is_some);
    if pair.same_group && complete(&first_cells) && complete(&second_cells) {
        Ok(())
    } else {
        Err(Refusal::OtherDivision)
    }
}

impl Release {
    /// Checks that the parts of the record belong together.
    ///
    /// # Errors
    ///
    /// Fails when a count is impossible, when the counts do not give this selection, or when a field has no source or the source of another field.
    pub fn check(&self) -> Result<(), ComputeError> {
        crate::check_length(&self.counts, crate::count_length(&self.study)?)?;
        self.counts
            .iter()
            .try_for_each(|&count| organizations(count).map(|_| ()))?;
        if !self.sources.fit(&self.study)
            || !still_enough(
                &self.study,
                &self.counts,
                self.lost.max(self.assumed_lost),
                &self.selection,
            )
        {
            return Err(ComputeError::InvalidStudy);
        }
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

    fn pair(same_group: bool, lost: (i128, i128)) -> Pair {
        Pair {
            same_group,
            lost,
            minimum: 5,
        }
    }

    #[test]
    fn knows_groups_that_only_grow() {
        let (small, middle, large) = (group(0..5), group(0..10), group(0..15));
        assert!(each_contains_the_smaller_ones(BTreeSet::from([
            &large, &small, &middle
        ])));
        let other = group(5..10);
        assert!(!each_contains_the_smaller_ones(BTreeSet::from([
            &large, &small, &other
        ])));
    }

    #[test]
    fn lost_members_count_against_a_difference() {
        assert_eq!(pair(false, (0, 0)).check(20, 15), Ok(()));
        // Four of the twenty members left, so the totals can differ by one.
        assert_eq!(
            pair(false, (4, 0)).check(20, 15),
            Err(Refusal::FewMembersDiffer)
        );
        assert_eq!(pair(false, (4, 0)).check(20, 11), Ok(()));
    }

    #[test]
    fn lost_members_explain_a_difference_in_the_same_group() {
        assert_eq!(pair(true, (1, 0)).check(20, 19), Ok(()));
        assert_eq!(
            pair(true, (1, 0)).check(19, 20),
            Err(Refusal::FewMembersDiffer)
        );
        assert_eq!(
            pair(true, (0, 0)).check(20, 19),
            Err(Refusal::FewMembersDiffer)
        );
    }
}
