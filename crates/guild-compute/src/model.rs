//! A linear model with a penalty, calculated only from sums.

use guild_study::{Penalty, Regression, Study};
use nalgebra::{DMatrix, DVector, SymmetricEigen};
use serde::{Deserialize, Serialize};

use crate::check::Prediction;
use crate::regression::{Column, Design, RegressionSelection, from_fixed};
use crate::{ComputeError, Table, organizations, regression_of};

/// A direction with less variation than this, relative to one column, is only rounding.
const FLAT: f64 = 1e-10;

/// The candidate penalties are `10^(k / 4)` for these values of `k`.
const PENALTY_STEPS: std::ops::RangeInclusive<i32> = -16..=8;

/// One effect of the model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coefficient {
    /// What it multiplies.
    pub column: Column,
    /// The change of the target for one unit, in the scale of the model.
    pub value: f64,
    /// Its standard error, if rows have independent noise. A penalty makes it smaller than the real uncertainty. It is missing when the model has as many free numbers as rows.
    pub standard_error: Option<f64>,
    /// How much the other columns explain this one. More than 10 means that the model cannot separate them well.
    pub variance_inflation: f64,
}

/// A model from the sums of a group or of one organization.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    /// The parts of the study that the model uses.
    pub selection: RegressionSelection,
    /// The effects.
    pub coefficients: Vec<Coefficient>,
    /// The common level, only without organization effects. It is relative to the center of each column.
    pub intercept: Option<f64>,
    /// Organizations in the sums.
    pub organizations: u32,
    /// Rows in the sums.
    pub rows: u64,
    /// The chosen penalty, relative to the number of rows and the variance of each column.
    pub penalty: f64,
    /// The part of the variation that the model explains, from 0 to 1. With organization effects, it is the variation inside each organization.
    pub explained: f64,
    /// The typical size of what the model does not explain, in the scale of the model.
    pub residual_deviation: Option<f64>,
}

/// A model with the level of one organization. The level never leaves the device.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalModel<'a> {
    model: &'a Model,
    level: f64,
}

/// The sums around the averages, for the columns and the target.
struct Centered {
    products: DMatrix<f64>,
    with_target: DVector<f64>,
    target: f64,
    /// Averages of the columns and the target. They exist only without organization effects.
    averages: Vec<f64>,
}

fn centered(total: &[i128], columns: usize, rows: f64, effects: bool) -> Centered {
    let averages: Vec<f64> = if effects {
        Vec::new()
    } else {
        total[2..2 + columns]
            .iter()
            .map(|&sum| from_fixed(sum, 1) / rows)
            .collect()
    };
    let mut all = DMatrix::zeros(columns, columns);
    let mut products = total[2 + averages.len()..].iter();
    for first in 0..columns {
        for (second, &product) in (first..columns).zip(products.by_ref()) {
            let around = if effects {
                0.0
            } else {
                rows * averages[first] * averages[second]
            };
            let value = from_fixed(product, 2) - around;
            all[(first, second)] = value;
            all[(second, first)] = value;
        }
    }
    let last = columns - 1;
    Centered {
        products: all.view((0, 0), (last, last)).into_owned(),
        with_target: all.view((0, last), (last, 1)).column(0).into_owned(),
        target: all[(last, last)],
        averages,
    }
}

/// One solution for one penalty, in directions where the columns are independent.
struct Solution {
    penalty: f64,
    /// The part of the variance of the target that stays, for each row.
    residual: f64,
    /// How many free numbers the model uses.
    freedom: f64,
}

/// Calculates the model from the total of the second sum.
pub(crate) fn fit(
    study: &Study,
    definition: &Regression,
    selection: &RegressionSelection,
    total: &[i128],
) -> Result<Model, ComputeError> {
    let design = Design::new(study, definition)?;
    let columns = design.columns(selection)?;
    let sizes = design.column_sizes(selection)?;
    let organizations = organizations(total[0])?;
    let count = u64::try_from(total[1]).map_err(|_| ComputeError::WrongTotal)?;
    if organizations == 0 || count < 2 {
        return Err(ComputeError::TooFewOrganizations);
    }
    let rows = count as f64;
    let sums = centered(
        total,
        columns.len() + 1,
        rows,
        definition.organization_effects,
    );
    let levels = if definition.organization_effects {
        f64::from(organizations)
    } else {
        1.0
    };

    // Each column gets a variance of one, so that the penalty treats them equally. A column without variation has no effect.
    let deviations: Vec<f64> = sums
        .products
        .diagonal()
        .iter()
        .map(|&square| (square / rows).max(0.0).sqrt())
        .collect();
    let inverse = |deviation: f64| {
        if deviation * deviation > FLAT {
            1.0 / deviation
        } else {
            0.0
        }
    };
    let scale = DVector::from_iterator(
        columns.len(),
        deviations.iter().map(|&deviation| inverse(deviation)),
    );
    let correlation = DMatrix::from_fn(columns.len(), columns.len(), |first, second| {
        sums.products[(first, second)] * scale[first] * scale[second] / rows
    });
    let with_target = sums.with_target.component_mul(&scale) / rows;
    let variance = (sums.target / rows).max(0.0);

    let eigen = SymmetricEigen::new(correlation);
    let used: Vec<usize> = (0..columns.len())
        .filter(|&index| eigen.eigenvalues[index] > FLAT)
        .collect();
    let directions = eigen.eigenvectors.tr_mul(&with_target);
    let solve = |penalty: f64| {
        let mut solution = Solution {
            penalty,
            residual: variance,
            freedom: levels,
        };
        for &index in &used {
            let (size, along) = (eigen.eigenvalues[index], directions[index]);
            let effect = along / (size + penalty);
            solution.residual += effect * (size * effect - 2.0 * along);
            solution.freedom += size / (size + penalty);
        }
        solution.residual = solution.residual.max(0.0);
        solution
    };
    let chosen = match definition.penalty {
        Penalty::None => solve(0.0),
        Penalty::Automatic => choose(
            PENALTY_STEPS.map(|step| solve(10_f64.powf(f64::from(step) / 4.0))),
            rows,
        )
        .unwrap_or_else(|| solve(10_f64.powf(f64::from(*PENALTY_STEPS.end()) / 4.0))),
    };

    let noise = (rows > chosen.freedom).then_some(chosen.residual * rows / (rows - chosen.freedom));
    let target_size = design.target_scale().half_range;
    let coefficients: Vec<Coefficient> = columns
        .into_iter()
        .enumerate()
        .map(|(row, column)| {
            let (mut value, mut spread, mut inflation) = (0.0, 0.0, 0.0);
            for &index in &used {
                let (size, weight) = (eigen.eigenvalues[index], eigen.eigenvectors[(row, index)]);
                value += weight * directions[index] / (size + chosen.penalty);
                spread += weight * weight * size / (size + chosen.penalty).powi(2);
                inflation += weight * weight / size;
            }
            let unit = scale[row] * target_size / sizes[row];
            Coefficient {
                column,
                value: value * unit,
                standard_error: noise.map(|noise| (noise * spread / rows).sqrt() * unit),
                variance_inflation: inflation,
            }
        })
        .collect();
    let intercept = sums.averages.split_last().map(|(target, averages)| {
        let explained = coefficients.iter().zip(averages).zip(&sizes);
        target * target_size
            - explained
                .map(|((effect, average), size)| effect.value * average * size)
                .sum::<f64>()
    });
    Ok(Model {
        selection: selection.clone(),
        coefficients,
        intercept,
        organizations,
        rows: count,
        penalty: chosen.penalty,
        explained: if variance > 0.0 {
            1.0 - chosen.residual / variance
        } else {
            0.0
        },
        residual_deviation: noise.map(|noise| noise.sqrt() * target_size),
    })
}

/// Takes the penalty with the lowest generalized cross-validation error. It estimates the error on new rows from the sums alone.
fn choose(solutions: impl Iterator<Item = Solution>, rows: f64) -> Option<Solution> {
    let error = |solution: &Solution| solution.residual / (1.0 - solution.freedom / rows).powi(2);
    solutions
        .filter(|solution| solution.freedom < rows)
        .min_by(|first, second| error(first).total_cmp(&error(second)))
}

/// The model that one organization calculates alone, with the same features and the same rule for the penalty. It never leaves the device.
///
/// # Errors
///
/// Fails when the study has no model or the organization has too few rows.
pub fn own_model(study: &Study, table: &Table) -> Result<Model, ComputeError> {
    let definition = regression_of(study)?;
    let design = Design::new(study, definition)?;
    let selection = design.select(&design.counts(table), 1)?;
    fit(
        study,
        definition,
        &selection,
        &design.values(table, &selection)?,
    )
}

impl Model {
    /// Adds the level of one organization: the average of its training rows that the effects do not explain.
    ///
    /// # Errors
    ///
    /// Fails when the study has no model or the organization has no usable training rows.
    pub fn for_organization(
        &self,
        study: &Study,
        table: &Table,
    ) -> Result<LocalModel<'_>, ComputeError> {
        let design = Design::new(study, regression_of(study)?)?;
        if let Some(level) = self.intercept {
            return Ok(LocalModel { model: self, level });
        }
        let local = LocalModel {
            model: self,
            level: 0.0,
        };
        let rest: Vec<f64> = local
            .rows(&design, &design.training(table))?
            .iter()
            .map(|prediction| prediction.actual - prediction.predicted)
            .collect();
        if rest.is_empty() {
            return Err(ComputeError::TooFewOrganizations);
        }
        Ok(LocalModel {
            model: self,
            level: rest.iter().sum::<f64>() / rest.len() as f64,
        })
    }
}

impl LocalModel<'_> {
    /// Compares the model with the known values in a range of periods. Rows with a hidden category or a missing value have no prediction.
    ///
    /// # Errors
    ///
    /// Fails when the model does not belong to the study.
    pub fn predictions(
        &self,
        study: &Study,
        table: &Table,
        periods: std::ops::Range<usize>,
    ) -> Result<Vec<Prediction>, ComputeError> {
        let design = Design::new(study, regression_of(study)?)?;
        self.rows(&design, &design.samples(table, &periods))
    }

    fn rows(
        &self,
        design: &Design<'_>,
        samples: &[crate::regression::Sample],
    ) -> Result<Vec<Prediction>, ComputeError> {
        let sizes = design.column_sizes(&self.model.selection)?;
        if sizes.len() != self.model.coefficients.len() {
            return Err(ComputeError::InvalidStudy);
        }
        let target_size = design.target_scale().half_range;
        let rows = samples.iter().filter_map(|sample| {
            let features = design.features(&self.model.selection, sample)?;
            let effects = features.iter().zip(&sizes).zip(&self.model.coefficients);
            let explained: f64 = effects
                .map(|((&feature, size), effect)| {
                    from_fixed(feature.into(), 1) * size * effect.value
                })
                .sum();
            Some(Prediction {
                row: sample.row,
                actual: from_fixed(sample.target.into(), 1) * target_size,
                predicted: self.level + explained,
            })
        });
        Ok(rows.collect())
    }
}
