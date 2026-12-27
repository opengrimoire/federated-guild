//! The local check: whether the shared model helps one organization. Everything here stays on the device.

use std::collections::BTreeMap;
use std::ops::Range;

use guild_study::Study;

use crate::regression::{Design, from_fixed};
use crate::{ComputeError, Model, Table, own_model, regression_of, training_periods};

/// A known value and what a model says about it. Both are in the scale of the model, relative to the center of the bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prediction {
    /// Position of the row in the table.
    pub row: usize,
    /// The known value.
    pub actual: f64,
    /// The value of the model.
    pub predicted: f64,
}

/// The result of the check, in the scale of the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Check {
    /// Rows that every model could predict.
    pub rows: usize,
    /// Mean absolute error of the shared model.
    pub shared_error: f64,
    /// Mean absolute error of the model of this organization alone.
    pub own_error: f64,
    /// Mean absolute error of the average of the same part of the year.
    pub naive_error: f64,
    /// Whether the shared model is clearly better than the own one, and not worse than the simple average.
    pub recommended: bool,
}

/// Predicts with the average of the same part of the year in the training, or with the average of the training when that part is missing.
///
/// # Errors
///
/// Fails when the study has no model or the organization has no training rows.
pub fn naive_predictions(
    study: &Study,
    table: &Table,
    periods: Range<usize>,
) -> Result<Vec<Prediction>, ComputeError> {
    let design = Design::new(study, regression_of(study)?)?;
    let size = design.target_scale().half_range;
    let mut by_season: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
    let mut all = Vec::new();
    for sample in design.training(table) {
        let value = from_fixed(sample.target.into(), 1) * size;
        by_season.entry(sample.season).or_default().push(value);
        all.push(value);
    }
    if all.is_empty() {
        return Err(ComputeError::TooFewOrganizations);
    }
    let average = |values: &[f64]| values.iter().sum::<f64>() / values.len() as f64;
    let samples = design.samples(table, &periods);
    let predictions = samples.iter().map(|sample| Prediction {
        row: sample.row,
        actual: from_fixed(sample.target.into(), 1) * size,
        predicted: average(by_season.get(&sample.season).unwrap_or(&all)),
    });
    Ok(predictions.collect())
}

/// Compares three ways to predict the test periods of a study: the shared model, the model of this organization alone and a simple average.
///
/// The shared model is recommended only if its average improvement is larger than one standard error of that improvement.
///
/// # Errors
///
/// Fails when the study has no model, or when no row allows a comparison.
pub fn check(
    study: &Study,
    table: &Table,
    shared: &Model,
    periods: Range<usize>,
) -> Result<Check, ComputeError> {
    let training = training_periods(study, regression_of(study)?);
    // A test with rows of the training would always look good.
    if periods.start < training.end {
        return Err(ComputeError::InvalidStudy);
    }
    let own = own_model(study, table)?;
    let errors = |predictions: Vec<Prediction>| -> BTreeMap<usize, f64> {
        predictions
            .iter()
            .map(|row| (row.row, (row.actual - row.predicted).abs()))
            .collect()
    };
    let shared = errors(shared.for_organization(study, table)?.predictions(
        study,
        table,
        periods.clone(),
    )?);
    let own = errors(own.for_organization(study, table)?.predictions(
        study,
        table,
        periods.clone(),
    )?);
    let naive = errors(naive_predictions(study, table, periods)?);
    let rows: Vec<[f64; 3]> = shared
        .iter()
        .filter_map(|(row, &shared)| Some([shared, *own.get(row)?, *naive.get(row)?]))
        .collect();
    if rows.len() < 2 {
        return Err(ComputeError::TooFewOrganizations);
    }
    let count = rows.len() as f64;
    let mean = |model: usize| rows.iter().map(|row| row[model]).sum::<f64>() / count;
    let (shared_error, own_error, naive_error) = (mean(0), mean(1), mean(2));
    let improvement = own_error - shared_error;
    let variance = rows
        .iter()
        .map(|row| (row[1] - row[0] - improvement).powi(2))
        .sum::<f64>()
        / (count - 1.0);
    let recommended = improvement > (variance / count).sqrt() && shared_error <= naive_error;
    Ok(Check {
        rows: rows.len(),
        shared_error,
        own_error,
        naive_error,
        recommended,
    })
}
