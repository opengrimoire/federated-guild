//! Local statistics, disclosure rules and model fitting.
//!
//! Every analysis uses two sums. The first one counts how many organizations have data in each part of the result. From its total, every member calculates the same [`Selection`]: the parts that enough organizations share. The second sum contains only those parts.
//!
//! This crate has no network, clock or storage, and it never sees the values of another organization.

mod benchmark;
mod check;
mod history;
mod model;
mod regression;
mod sources;
mod table;

use guild_study::{Analysis, Regression, Study, limits};
use serde::{Deserialize, Serialize};

pub use benchmark::{
    BenchmarkSelection, CellNumbers, CellResult, CellValues, HiddenCell, Spread, Sums, VisibleCell,
};
pub use check::{Check, Prediction, check, naive_predictions};
pub use history::{
    EarlierGroup, FrozenStudy, Refusal, Release, definition_refusal, group_refusal,
    members_refusal, missing_refusal, refusal, sources_refusal,
};
pub use model::{Coefficient, LocalModel, Model, own_model};
pub use regression::{Column, RegressionSelection, training_periods};
pub use sources::{Answers, FieldSource, SegmentSource, Sources};
pub use table::{Row, Table, TableError};

/// Most numbers in one sum. A normal study needs a few hundred or thousand.
pub const MAX_VALUES: usize = 200_000;

/// Why a calculation stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ComputeError {
    /// The study contradicts itself. A valid study never causes it.
    #[error("the study is not valid")]
    InvalidStudy,
    /// The sums could be larger than the numbers that hold them, or have too many positions.
    #[error("the study is too large for one sum")]
    TooLarge,
    /// A total with another number of positions.
    #[error("the total has {found} numbers instead of {expected}")]
    WrongLength {
        /// Positions of the total.
        found: usize,
        /// Positions that the study needs.
        expected: usize,
    },
    /// A total that no group of honest members can produce.
    #[error("the total has an impossible number")]
    WrongTotal,
    /// The rules of the study do not allow any result.
    #[error("too few organizations have data")]
    TooFewOrganizations,
    /// No feature of the model has enough organizations.
    #[error("no part of the model has enough organizations")]
    NothingToEstimate,
    /// This version cannot say in words what the numbers of a model are.
    #[error("the numbers of a model cannot be shown")]
    NotShown,
}

/// The parts of a result that enough organizations share.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Selection {
    /// Cells of a comparison.
    Benchmark(BenchmarkSelection),
    /// Columns of a model.
    Regression(RegressionSelection),
}

/// What a group learns.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "result", rename_all = "snake_case")]
pub enum Outcome {
    /// The visible cells of a comparison.
    Benchmark(Vec<CellResult>),
    /// The shared model.
    Regression(Model),
}

/// Reads a number of organizations from a total.
pub(crate) fn organizations(count: i128) -> Result<u32, ComputeError> {
    u32::try_from(count)
        .ok()
        .filter(|&count| count <= limits::GROUP)
        .ok_or(ComputeError::WrongTotal)
}

pub(crate) fn check_length(values: &[i128], expected: usize) -> Result<(), ComputeError> {
    if values.len() == expected {
        Ok(())
    } else {
        Err(ComputeError::WrongLength {
            found: values.len(),
            expected,
        })
    }
}

/// The number of positions in the first sum.
///
/// # Errors
///
/// Fails when the study is not valid or needs more than [`MAX_VALUES`] positions.
pub fn count_length(study: &Study) -> Result<usize, ComputeError> {
    let length = match &study.analysis {
        Analysis::Benchmark { measures } => benchmark::count_length(study, measures),
        Analysis::Regression(model) => regression::Design::new(study, model)?.count_length(),
    };
    if length <= MAX_VALUES {
        Ok(length)
    } else {
        Err(ComputeError::TooLarge)
    }
}

/// The numbers of one organization for the first sum. Each one is zero or one.
///
/// # Errors
///
/// Fails when the study is not valid or too large.
pub fn counts(study: &Study, table: &Table) -> Result<Vec<i128>, ComputeError> {
    count_length(study)?;
    match &study.analysis {
        Analysis::Benchmark { measures } => benchmark::counts(study, measures, table),
        Analysis::Regression(model) => Ok(regression::Design::new(study, model)?.counts(table)),
    }
}

/// Chooses the parts of the result that the second sum may contain.
///
/// `lost` is the number of members inside the counts that do not take part any more. Nobody knows where their data was, so they count against every part.
///
/// # Errors
///
/// Fails when the total is impossible, or when no part has enough organizations.
pub fn select(study: &Study, counts: &[i128], lost: u32) -> Result<Selection, ComputeError> {
    count_length(study)?;
    let minimum = study.rules.min_organizations.saturating_add(lost);
    match &study.analysis {
        Analysis::Benchmark { measures } => {
            let selection = benchmark::select(study, measures, counts, minimum)?;
            if selection.visible.is_empty() {
                return Err(ComputeError::TooFewOrganizations);
            }
            Ok(Selection::Benchmark(selection))
        }
        Analysis::Regression(model) => {
            let design = regression::Design::new(study, model)?;
            let selection = design.select(counts, minimum)?;
            if design.columns(&selection)?.is_empty() {
                return Err(ComputeError::NothingToEstimate);
            }
            Ok(Selection::Regression(selection))
        }
    }
}

/// Whether a selection still has enough organizations in every part after `lost` members left. A member asks this again before it reveals anything about the second sum.
pub fn still_enough(study: &Study, counts: &[i128], lost: u32, selection: &Selection) -> bool {
    select(study, counts, lost).as_ref() == Ok(selection)
}

/// The selection when every organization has data everywhere, so nothing is hidden.
fn select_everything(study: &Study) -> Result<Selection, ComputeError> {
    select(
        study,
        &vec![i128::from(limits::GROUP); count_length(study)?],
        0,
    )
}

/// Says what the numbers that an organization sent mean: the ones of the first sum, and the ones of the second sum with its selection.
///
/// # Errors
///
/// Fails when the numbers do not belong to the study, and with [`ComputeError::NotShown`] for a model.
pub fn describe(
    study: &Study,
    counts: &[i128],
    second: Option<(&Selection, &[i128])>,
) -> Result<Vec<CellNumbers>, ComputeError> {
    let Analysis::Benchmark { measures } = &study.analysis else {
        return Err(ComputeError::NotShown);
    };
    let second = match second {
        None => None,
        Some((Selection::Benchmark(selection), numbers)) => Some((selection, numbers)),
        Some((Selection::Regression(_), _)) => return Err(ComputeError::InvalidStudy),
    };
    benchmark::describe(study, measures, counts, second)
}

/// The most that an organization sends when it takes part in a study. The second sum leaves out the cells where too few organizations have data, and nobody knows them before the first sum.
///
/// # Errors
///
/// Fails when the study is not valid or too large, and with [`ComputeError::NotShown`] for a model.
pub fn preview(study: &Study, table: &Table) -> Result<Vec<CellNumbers>, ComputeError> {
    let everything = select_everything(study)?;
    let numbers = values(study, table, &everything)?;
    describe(study, &counts(study, table)?, Some((&everything, &numbers)))
}

/// The largest absolute value of one member in each position of the second sum.
///
/// # Errors
///
/// Fails when the selection does not belong to the study.
pub fn value_bounds(study: &Study, selection: &Selection) -> Result<Vec<u128>, ComputeError> {
    match (&study.analysis, selection) {
        (Analysis::Benchmark { measures }, Selection::Benchmark(selection)) => {
            benchmark::value_bounds(study, measures, selection)
        }
        (Analysis::Regression(model), Selection::Regression(selection)) => {
            regression::Design::new(study, model)?.value_bounds(selection)
        }
        _ => Err(ComputeError::InvalidStudy),
    }
}

/// The numbers of one organization for the second sum.
///
/// # Errors
///
/// Fails when the selection does not belong to the study.
pub fn values(
    study: &Study,
    table: &Table,
    selection: &Selection,
) -> Result<Vec<i128>, ComputeError> {
    match (&study.analysis, selection) {
        (Analysis::Benchmark { measures }, Selection::Benchmark(selection)) => {
            benchmark::values(study, measures, table, selection)
        }
        (Analysis::Regression(model), Selection::Regression(selection)) => {
            regression::Design::new(study, model)?.values(table, selection)
        }
        _ => Err(ComputeError::InvalidStudy),
    }
}

/// Checks that a group of honest members can produce a total. The calculations after it then stay inside their numbers.
fn check_total(study: &Study, selection: &Selection, total: &[i128]) -> Result<(), ComputeError> {
    let bounds = value_bounds(study, selection)?;
    check_length(total, bounds.len())?;
    let possible = |(value, bound): (&i128, &u128)| {
        bound
            .checked_mul(u128::from(limits::GROUP))
            .is_some_and(|largest| value.unsigned_abs() <= largest)
    };
    if total.iter().zip(&bounds).all(possible) {
        Ok(())
    } else {
        Err(ComputeError::WrongTotal)
    }
}

/// Calculates the result of the group from the total of the second sum.
///
/// # Errors
///
/// Fails when the total is impossible or has fewer organizations than the study requires.
pub fn outcome(
    study: &Study,
    selection: &Selection,
    total: &[i128],
) -> Result<Outcome, ComputeError> {
    check_total(study, selection, total)?;
    match (&study.analysis, selection) {
        (Analysis::Benchmark { measures }, Selection::Benchmark(selection)) => {
            benchmark::results(study, measures, selection, total).map(Outcome::Benchmark)
        }
        (Analysis::Regression(definition), Selection::Regression(selection)) => {
            let model = model::fit(study, definition, selection, total)?;
            if model.organizations < study.rules.min_organizations {
                return Err(ComputeError::TooFewOrganizations);
            }
            Ok(Outcome::Regression(model))
        }
        _ => Err(ComputeError::InvalidStudy),
    }
}

/// The same result with only the rows of one organization, to compare it with the group. It never leaves the device.
///
/// # Errors
///
/// Fails when the organization has too few rows for a model.
pub fn own_outcome(study: &Study, table: &Table) -> Result<Outcome, ComputeError> {
    match &study.analysis {
        Analysis::Benchmark { measures } => {
            benchmark::own_results(study, measures, table).map(Outcome::Benchmark)
        }
        Analysis::Regression(_) => own_model(study, table).map(Outcome::Regression),
    }
}

/// Checks that both sums of a study fit for a number of members, also when nothing is hidden.
///
/// # Errors
///
/// Returns [`ComputeError::TooLarge`] when they do not fit.
pub fn check_size(study: &Study, members: u32) -> Result<(), ComputeError> {
    let bounds = value_bounds(study, &select_everything(study)?)?;
    let fits = |bound: &u128| {
        bound
            .checked_mul(u128::from(members))
            .is_some_and(|sum| sum <= i128::MAX.unsigned_abs())
    };
    if bounds.len() <= MAX_VALUES && bounds.iter().all(fits) {
        Ok(())
    } else {
        Err(ComputeError::TooLarge)
    }
}

/// The model of a study, if it has one.
pub(crate) fn regression_of(study: &Study) -> Result<&Regression, ComputeError> {
    match &study.analysis {
        Analysis::Regression(model) => Ok(model),
        Analysis::Benchmark { .. } => Err(ComputeError::InvalidStudy),
    }
}

#[cfg(test)]
mod tests;
