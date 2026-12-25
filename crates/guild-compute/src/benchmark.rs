//! A comparison with the group. The first sum counts organizations, and the second one adds values only for the cells that enough organizations share.

use std::ops::Range;

use guild_study::{Field, Measure, Period, Statistic, Study};
use serde::{Deserialize, Serialize};

use crate::{ComputeError, Table, check_length, organizations};

/// Members times the largest value of one member must stay below this many bits.
const CAPACITY_BITS: u32 = 126;
/// Enough bits for the largest group of the format.
const GROUP_BITS: u32 = 10;
/// More fraction bits than this add nothing to the precision of a result.
const MAX_FRACTION_BITS: u32 = 40;

/// A cell with enough organizations for one measure.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisibleCell {
    /// Position of the cell in the study.
    pub cell: usize,
    /// Position of the measure in the study.
    pub measure: usize,
    /// Groups of neighbouring histogram bins. Each group has a bin with enough organizations. It is empty when the histogram stays hidden.
    pub bins: Vec<Range<usize>>,
}

/// A cell that stays hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HiddenCell {
    /// Position of the cell in the study.
    pub cell: usize,
    /// Position of the measure in the study.
    pub measure: usize,
    /// Organizations with data. Zero means that the cell is empty.
    pub organizations: u32,
}

/// The cells that the second sum may contain. Every member calculates the same one from the same counts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchmarkSelection {
    /// Cells that enough organizations share.
    pub visible: Vec<VisibleCell>,
    /// All the others.
    pub hidden: Vec<HiddenCell>,
}

/// Average and spread of a group of numbers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spread {
    /// The average.
    pub mean: f64,
    /// The sample standard deviation. It is missing with one number.
    pub deviation: Option<f64>,
}

/// One bar of a histogram, in the unit of the field.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bar {
    /// Lower edge, included.
    pub from: f64,
    /// Upper edge. Only the last bar includes it.
    pub to: f64,
    /// Rows of all organizations.
    pub rows: u64,
}

/// The published numbers of one cell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellResult {
    /// The period.
    pub period: Period,
    /// The position of the category in each segment.
    pub levels: Vec<usize>,
    /// The position of the measure in the study.
    pub measure: usize,
    /// Organizations inside the numbers.
    pub organizations: u32,
    /// Rows of all organizations.
    pub rows: u64,
    /// All rows together, if the study asks for them.
    pub all_rows: Option<Spread>,
    /// The averages of the organizations, if the study asks for them.
    pub by_organization: Option<Spread>,
    /// The distribution of the rows, if the study asks for it and enough organizations share it.
    pub histogram: Vec<Bar>,
}

fn inner_edges(measure: &Measure) -> Option<&[i64]> {
    measure
        .statistics
        .iter()
        .find_map(|statistic| match statistic {
            Statistic::Histogram { edges } => Some(edges.as_slice()),
            Statistic::Rows | Statistic::Organizations => None,
        })
}

fn bin_count(measure: &Measure) -> usize {
    inner_edges(measure).map_or(0, |edges| edges.len() + 1)
}

fn field_of<'a>(study: &'a Study, measure: &Measure) -> Result<(usize, &'a Field), ComputeError> {
    let position = study
        .fields
        .iter()
        .position(|field| field.id == measure.field);
    position
        .map(|index| (index, &study.fields[index]))
        .ok_or(ComputeError::InvalidStudy)
}

/// The largest absolute value that a field accepts.
fn largest(field: &Field) -> u128 {
    u128::from(field.min.unsigned_abs().max(field.max.unsigned_abs())).max(1)
}

/// The fraction bits of the average of one organization. They depend only on the study, so every member uses the same.
fn mean_bits(field: &Field) -> u32 {
    let value_bits = u128::BITS - largest(field).leading_zeros();
    ((CAPACITY_BITS - GROUP_BITS) / 2)
        .saturating_sub(value_bits)
        .min(MAX_FRACTION_BITS)
}

/// Divides and rounds to the nearest integer. The divisor is positive.
fn divide_rounded(value: i128, divisor: i128) -> i128 {
    (2 * value + divisor).div_euclid(2 * divisor)
}

/// The values of one organization, for each cell and measure.
fn values_by_cell(
    study: &Study,
    table: &Table,
    measures: &[Measure],
) -> Result<Vec<Vec<i64>>, ComputeError> {
    let fields = measures
        .iter()
        .map(|measure| Ok(field_of(study, measure)?.0))
        .collect::<Result<Vec<_>, _>>()?;
    let mut cells = vec![Vec::new(); study.cell_count() * measures.len()];
    for row in table.rows() {
        let cell = study
            .cell_index(row.period, &row.levels)
            .ok_or(ComputeError::InvalidStudy)?;
        for (measure, &field) in fields.iter().enumerate() {
            if let Some(value) = row.values[field] {
                cells[cell * measures.len() + measure].push(value);
            }
        }
    }
    // An organization with too few rows does not take part in the cell at all.
    for values in &mut cells {
        if values.len() < usize::try_from(study.rules.min_rows).unwrap_or(usize::MAX) {
            values.clear();
        }
    }
    Ok(cells)
}

fn rows_in_bins(values: &[i64], edges: &[i64]) -> Vec<i128> {
    let mut bins = vec![0; edges.len() + 1];
    for value in values {
        bins[edges.partition_point(|edge| edge <= value)] += 1;
    }
    bins
}

/// The number of values in the first sum.
pub(crate) fn count_length(study: &Study, measures: &[Measure]) -> usize {
    let stride: usize = measures.iter().map(|measure| 1 + bin_count(measure)).sum();
    study.cell_count().saturating_mul(stride)
}

/// The part of one organization in the first sum: a one for each cell and histogram bin where it has data.
pub(crate) fn counts(
    study: &Study,
    measures: &[Measure],
    table: &Table,
) -> Result<Vec<i128>, ComputeError> {
    let mut vector = Vec::with_capacity(count_length(study, measures));
    for (position, values) in values_by_cell(study, table, measures)?.iter().enumerate() {
        vector.push(i128::from(!values.is_empty()));
        if let Some(edges) = inner_edges(&measures[position % measures.len()]) {
            vector.extend(
                rows_in_bins(values, edges)
                    .into_iter()
                    .map(|rows| i128::from(rows > 0)),
            );
        }
    }
    Ok(vector)
}

/// Joins neighbouring bins until each group has a bin with enough organizations. Different organizations in a group are at least as many as in that bin.
fn join_bins(enough: &[bool]) -> Vec<Range<usize>> {
    let mut groups: Vec<Range<usize>> = Vec::new();
    let mut start = 0;
    for (bin, _) in enough.iter().enumerate().filter(|(_, enough)| **enough) {
        groups.push(start..bin + 1);
        start = bin + 1;
    }
    if let Some(last) = groups.last_mut() {
        last.end = enough.len();
    }
    groups
}

/// Chooses the cells of the second sum.
///
/// `minimum` already includes the members that counted and do not take part any more. Nobody knows in which cells they were, so they count against every cell.
pub(crate) fn select(
    study: &Study,
    measures: &[Measure],
    counts: &[i128],
    minimum: u32,
) -> Result<BenchmarkSelection, ComputeError> {
    check_length(counts, count_length(study, measures))?;
    let mut selection = BenchmarkSelection {
        visible: Vec::new(),
        hidden: Vec::new(),
    };
    let mut rest = counts;
    for cell in 0..study.cell_count() {
        for (measure, definition) in measures.iter().enumerate() {
            let (own, after) = rest.split_at(1 + bin_count(definition));
            rest = after;
            let organizations = organizations(own[0])?;
            if organizations < minimum {
                selection.hidden.push(HiddenCell {
                    cell,
                    measure,
                    organizations,
                });
                continue;
            }
            let enough = own[1..]
                .iter()
                .map(|&count| Ok(crate::organizations(count)? >= minimum))
                .collect::<Result<Vec<_>, ComputeError>>()?;
            selection.visible.push(VisibleCell {
                cell,
                measure,
                bins: join_bins(&enough),
            });
        }
    }
    Ok(selection)
}

/// The largest absolute value of one member in each position of the second sum.
pub(crate) fn value_bounds(
    study: &Study,
    measures: &[Measure],
    selection: &BenchmarkSelection,
) -> Result<Vec<u128>, ComputeError> {
    let rows = u128::from(study.rules.max_rows);
    let mut bounds = Vec::new();
    for visible in &selection.visible {
        let measure = &measures[visible.measure];
        let field = field_of(study, measure)?.1;
        let value = largest(field);
        bounds.extend([1, rows]);
        for statistic in &measure.statistics {
            match statistic {
                Statistic::Rows => {
                    let square = value * value;
                    bounds.extend([
                        value * rows,
                        square.checked_mul(rows).ok_or(ComputeError::TooLarge)?,
                    ]);
                }
                Statistic::Organizations => {
                    let mean = value << mean_bits(field);
                    bounds.extend([mean, mean.checked_mul(mean).ok_or(ComputeError::TooLarge)?]);
                }
                Statistic::Histogram { .. } => bounds.extend(visible.bins.iter().map(|_| rows)),
            }
        }
    }
    Ok(bounds)
}

/// The part of one organization in the second sum.
pub(crate) fn values(
    study: &Study,
    measures: &[Measure],
    table: &Table,
    selection: &BenchmarkSelection,
) -> Result<Vec<i128>, ComputeError> {
    let cells = values_by_cell(study, table, measures)?;
    let mut vector = Vec::new();
    for visible in &selection.visible {
        let measure = &measures[visible.measure];
        let field = field_of(study, measure)?.1;
        let values = cells
            .get(visible.cell * measures.len() + visible.measure)
            .ok_or(ComputeError::InvalidStudy)?;
        let rows = i128::try_from(values.len()).map_err(|_| ComputeError::TooLarge)?;
        let sum: i128 = values.iter().map(|&value| i128::from(value)).sum();
        vector.extend([i128::from(rows > 0), rows]);
        for statistic in &measure.statistics {
            match statistic {
                Statistic::Rows => {
                    let squares = values
                        .iter()
                        .map(|&value| i128::from(value) * i128::from(value))
                        .sum();
                    vector.extend([sum, squares]);
                }
                Statistic::Organizations => {
                    let mean = if rows > 0 {
                        divide_rounded(sum << mean_bits(field), rows)
                    } else {
                        0
                    };
                    vector.extend([mean, mean * mean]);
                }
                Statistic::Histogram { edges } => {
                    let bins = rows_in_bins(values, edges);
                    vector.extend(
                        visible
                            .bins
                            .iter()
                            .map(|group| bins[group.clone()].iter().sum::<i128>()),
                    );
                }
            }
        }
    }
    Ok(vector)
}

/// Average and spread from a count, a sum and a sum of squares.
fn spread(count: i128, sum: i128, squares: i128, scale: f64) -> Option<Spread> {
    if count <= 0 {
        return None;
    }
    // The distance to the rounded average is small, so no digits are lost. The products can wrap, but the final value fits.
    let center = divide_rounded(sum, count);
    let rest = sum - count * center;
    let around_center = squares
        .wrapping_sub(center.wrapping_mul(sum).wrapping_mul(2))
        .wrapping_add(count.wrapping_mul(center).wrapping_mul(center));
    let count = count as f64;
    let shift = rest as f64 / count;
    let deviations = (around_center as f64 - shift * rest as f64).max(0.0);
    Some(Spread {
        mean: (center as f64 + shift) / scale,
        deviation: (count > 1.0).then(|| (deviations / (count - 1.0)).sqrt() / scale),
    })
}

/// Takes the next numbers of a total.
struct Reader<'a>(&'a [i128]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [i128], ComputeError> {
        let (taken, rest) = self
            .0
            .split_at_checked(count)
            .ok_or(ComputeError::WrongTotal)?;
        self.0 = rest;
        Ok(taken)
    }
}

/// Reads the published numbers from the total of the second sum.
pub(crate) fn results(
    study: &Study,
    measures: &[Measure],
    selection: &BenchmarkSelection,
    total: &[i128],
) -> Result<Vec<CellResult>, ComputeError> {
    let mut reader = Reader(total);
    let mut results = Vec::with_capacity(selection.visible.len());
    for visible in &selection.visible {
        let measure = &measures[visible.measure];
        let field = field_of(study, measure)?.1;
        let scale = 10_f64.powi(i32::from(field.decimals));
        let (period, levels) = study
            .cell_at(visible.cell)
            .ok_or(ComputeError::WrongTotal)?;
        let head = reader.take(2)?;
        let organizations = organizations(head[0])?;
        if organizations < study.rules.min_organizations {
            return Err(ComputeError::TooFewOrganizations);
        }
        let mut result = CellResult {
            period,
            levels,
            measure: visible.measure,
            organizations,
            rows: u64::try_from(head[1]).map_err(|_| ComputeError::WrongTotal)?,
            all_rows: None,
            by_organization: None,
            histogram: Vec::new(),
        };
        for statistic in &measure.statistics {
            match statistic {
                Statistic::Rows => {
                    let sums = reader.take(2)?;
                    result.all_rows = spread(head[1], sums[0], sums[1], scale);
                }
                Statistic::Organizations => {
                    let sums = reader.take(2)?;
                    let scale = scale * 2_f64.powi(mean_bits(field).cast_signed());
                    result.by_organization = spread(head[0], sums[0], sums[1], scale);
                }
                Statistic::Histogram { edges } => {
                    let limits: Vec<f64> = [field.min]
                        .iter()
                        .chain(edges)
                        .chain([&field.max])
                        .map(|&edge| edge as f64 / scale)
                        .collect();
                    for (group, &rows) in visible.bins.iter().zip(reader.take(visible.bins.len())?)
                    {
                        let rows = u64::try_from(rows).map_err(|_| ComputeError::WrongTotal)?;
                        result.histogram.push(Bar {
                            from: limits[group.start],
                            to: limits[group.end],
                            rows,
                        });
                    }
                }
            }
        }
        results.push(result);
    }
    if reader.0.is_empty() {
        Ok(results)
    } else {
        Err(ComputeError::WrongTotal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_weak_bins_with_a_strong_neighbour() {
        assert_eq!(join_bins(&[true, true]), [0..1, 1..2]);
        assert_eq!(join_bins(&[false, true, false, true, false]), [0..2, 2..5]);
        assert_eq!(join_bins(&[false, false]), []);
    }

    #[test]
    fn a_value_on_an_edge_belongs_to_the_bin_above() {
        assert_eq!(rows_in_bins(&[0, 9, 10, 11, 20], &[10, 20]), [2, 2, 1]);
    }

    #[test]
    fn rounds_to_the_nearest_integer() {
        assert_eq!(
            [7, 8, -7, -8].map(|value| divide_rounded(value, 5)),
            [1, 2, -1, -2]
        );
    }

    #[test]
    fn calculates_the_spread_of_large_numbers_without_losing_digits() {
        let values = [
            1_000_000_000_000_001_i128,
            1_000_000_000_000_002,
            1_000_000_000_000_006,
        ];
        let squares = values.iter().map(|value| value * value).sum();
        let spread = spread(3, values.iter().sum(), squares, 1.0).unwrap();
        assert!((spread.mean - 1_000_000_000_000_003.0).abs() < 0.2);
        assert!((spread.deviation.unwrap() - 7_f64.sqrt()).abs() < 1e-9);
    }
}
