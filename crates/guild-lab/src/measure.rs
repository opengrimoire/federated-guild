//! The measurement that `docs/scenarios.md` defines: when does a federation help one organization?

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use guild_compute::{
    CellResult, Check, Model, Outcome, Selection, Table, check, counts, outcome, select, values,
};
use guild_study::{Analysis, Measure, PeriodUnit, Statistic, Study};

use crate::scenario::LabError;
use crate::{Difficulty, Plan, Random, Scenario};

/// Months for the local check, and then months that no model and no check has seen.
const CHECK_MONTHS: usize = 3;
const FINAL_MONTHS: usize = 6;
/// Default minimum of organizations for each part of a result.
const MIN_ORGANIZATIONS: u32 = 5;
/// The stream of the noise. No organization uses it.
const NOISE_STREAM: u64 = u64::MAX;

/// The four levels of difference, with their names.
pub const DIFFERENCES: [(&str, f64); 4] = [
    ("Equal", 0.0),
    ("A little different", 0.1),
    ("Very different", 0.5),
    ("Nothing in common", 1.0),
];

/// One organization in one repetition.
#[derive(Clone, Copy, Debug)]
pub struct Evaluation {
    /// What makes it difficult.
    pub difficulty: Difficulty,
    /// Errors in the last months.
    pub last: Check,
    /// Whether the app recommended the shared model before these months. It never does without enough rows.
    pub recommended: bool,
}

/// Adds the vectors of all organizations, as the secure sum does.
pub(crate) fn total(vectors: &[Vec<i128>]) -> Vec<i128> {
    let mut total = vec![0; vectors.first().map_or(0, Vec::len)];
    for vector in vectors {
        for (sum, value) in total.iter_mut().zip(vector) {
            *sum += value;
        }
    }
    total
}

/// Calculates a study with plain sums.
pub(crate) fn calculate(study: &Study, tables: &[Table]) -> Result<Outcome, LabError> {
    let add = |vectors: Result<Vec<Vec<i128>>, _>| vectors.map(|vectors| total(&vectors));
    let first = add(tables.iter().map(|table| counts(study, table)).collect());
    let selection: Selection = first
        .and_then(|counts| select(study, &counts, 0))
        .map_err(LabError::Compute)?;
    let vectors = tables.iter().map(|table| values(study, table, &selection));
    add(vectors.collect())
        .and_then(|values| outcome(study, &selection, &values))
        .map_err(LabError::Compute)
}

pub(crate) fn tables(plan: &Plan, study: &Study) -> Result<Vec<Table>, LabError> {
    let organizations = plan.generate();
    let tables = organizations.iter();
    tables.map(|it| it.table(plan.scenario, study)).collect()
}

/// Trains and evaluates the models of one repetition.
///
/// # Errors
///
/// Fails when the scenario has no model or the shared one cannot be calculated.
pub fn evaluate(
    scenario: Scenario,
    seed: u64,
    organizations: usize,
    training: usize,
    difference: f64,
) -> Result<Vec<Evaluation>, LabError> {
    let months = training + CHECK_MONTHS + FINAL_MONTHS;
    let small = u32::try_from(organizations).unwrap_or(u32::MAX);
    let study = scenario
        .regression(
            i32::try_from(training).unwrap_or(i32::MAX),
            (CHECK_MONTHS + FINAL_MONTHS) as u32,
            MIN_ORGANIZATIONS.min(small),
        )
        .ok_or(LabError::Compute(guild_compute::ComputeError::InvalidStudy))?;
    let plan = Plan {
        scenario,
        seed,
        organizations,
        months: u32::try_from(months).unwrap_or(u32::MAX),
        difference,
    };
    let members = plan.generate();
    let tables = members
        .iter()
        .map(|member| member.table(scenario, &study))
        .collect::<Result<Vec<_>, _>>()?;
    let model: Model = match calculate(&study, &tables)? {
        Outcome::Regression(model) => model,
        Outcome::Benchmark(_) => {
            return Err(LabError::Compute(guild_compute::ComputeError::InvalidStudy));
        }
    };
    let middle = training + CHECK_MONTHS;
    let evaluations = members.iter().zip(&tables).filter_map(|(member, table)| {
        let last = check(&study, table, &model, middle..months).ok()?;
        let recent = check(&study, table, &model, training..middle);
        Some(Evaluation {
            difficulty: member.difficulty,
            last,
            recommended: recent.is_ok_and(|check| check.recommended),
        })
    });
    Ok(evaluations.collect())
}

/// Runs a task for each seed with a few threads, and keeps the order of the seeds.
fn repeat<T: Send>(seeds: u64, threads: usize, task: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let next = AtomicU64::new(0);
    let results = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed >= seeds {
                        break;
                    }
                    let result = task(seed);
                    if let Ok(mut results) = results.lock() {
                        results.push((seed, result));
                    }
                }
            });
        }
    });
    let mut results = results
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    results.sort_by_key(|(seed, _)| *seed);
    results.into_iter().map(|(_, result)| result).collect()
}

fn median(mut numbers: Vec<f64>) -> f64 {
    numbers.sort_by(f64::total_cmp);
    let half = numbers.len() / 2;
    match numbers.len() {
        0 => f64::NAN,
        count if count % 2 == 1 => numbers[half],
        _ => f64::midpoint(numbers[half - 1], numbers[half]),
    }
}

/// The part of the elements that has a property, as a percentage. Without elements, it is not a number.
fn percent<T>(elements: &[T], has: impl Fn(&T) -> bool) -> f64 {
    let found = elements.iter().filter(|element| has(element)).count();
    100.0 * found as f64 / elements.len() as f64
}

/// A percentage for a table, or a dash when it does not exist.
fn cell(percentage: f64) -> String {
    if percentage.is_nan() {
        "-".to_owned()
    } else {
        format!("{percentage:.1}%")
    }
}

/// How to run the measurement.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// Repetitions of each combination.
    pub seeds: u64,
    /// Threads.
    pub threads: usize,
}

/// Prints the results of the models as one table for each scenario and history.
///
/// # Errors
///
/// Fails when a study cannot be calculated.
pub fn models(settings: Settings) -> Result<(), LabError> {
    for scenario in [Scenario::Region, Scenario::Shops] {
        for training in [12, 36] {
            println!("\n### Model: {}, {training} months\n", scenario.name());
            println!(
                "| Effects | Group | Error: shared | Own | Naive | With the check | Median error falls | Gain | Lose more than 10% | Difficult ones gain | Harm detected | Help rejected |"
            );
            println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
            for (name, difference) in DIFFERENCES {
                for organizations in [3, 5, 10, 30] {
                    let runs = repeat(settings.seeds, settings.threads, |seed| {
                        evaluate(scenario, seed, organizations, training, difference)
                    });
                    let runs = runs.into_iter().collect::<Result<Vec<_>, _>>()?;
                    let all: Vec<Evaluation> = runs.into_iter().flatten().collect();
                    let error =
                        |read: fn(&Evaluation) -> f64| median(all.iter().map(read).collect());
                    let (shared, own) = (
                        error(|it| it.last.shared_error),
                        error(|it| it.last.own_error),
                    );
                    let gains = |it: &Evaluation| it.last.shared_error < it.last.own_error;
                    let (better, worse): (Vec<Evaluation>, Vec<Evaluation>) =
                        all.iter().partition(|it| gains(it));
                    let difficult: Vec<_> = all
                        .iter()
                        .filter(|it| it.difficulty != Difficulty::None)
                        .collect();
                    println!(
                        "| {name} | {organizations} | {shared:.4} | {own:.4} | {:.4} | {:.4} | {:.1}% | {} | {} | {} | {} | {} |",
                        error(|it| it.last.naive_error),
                        error(|it| if it.recommended {
                            it.last.shared_error
                        } else {
                            it.last.own_error
                        }),
                        100.0 * (1.0 - shared / own),
                        cell(percent(&all, gains)),
                        cell(percent(&all, |it| it.last.shared_error > 1.1 * it.last.own_error)),
                        cell(percent(&difficult, |it| gains(it))),
                        cell(percent(&worse, |it| !it.recommended)),
                        cell(percent(&better, |it| !it.recommended)),
                    );
                }
            }
        }
    }
    Ok(())
}

/// The visible cells of a comparison. A study without any visible cell has none.
fn cells(study: &Study, tables: &[Table]) -> Result<Vec<CellResult>, LabError> {
    match calculate(study, tables) {
        Ok(Outcome::Benchmark(cells)) => Ok(cells),
        Ok(Outcome::Regression(_))
        | Err(LabError::Compute(guild_compute::ComputeError::TooFewOrganizations)) => {
            Ok(Vec::new())
        }
        Err(error) => Err(error),
    }
}

/// Prints how many cells of a comparison survive the disclosure rules.
///
/// # Errors
///
/// Fails when a study cannot be calculated.
pub fn survival(settings: Settings) -> Result<(), LabError> {
    println!("\n### Cells that survive\n");
    println!("| Scenario | Group | By month | By quarter |");
    println!("| --- | --- | --- | --- |");
    for scenario in Scenario::ALL {
        for organizations in [3, 5, 10, 15, 20, 30] {
            let mut shares = Vec::new();
            for (unit, periods) in [(PeriodUnit::Month, 12), (PeriodUnit::Quarter, 4)] {
                let study = scenario.benchmark(unit, periods);
                let visible = repeat(settings.seeds, settings.threads, |seed| {
                    let plan = Plan {
                        scenario,
                        seed,
                        organizations,
                        months: 12,
                        difference: 0.0,
                    };
                    cells(&study, &tables(&plan, &study)?).map(|cells| cells.len())
                });
                let visible = visible.into_iter().collect::<Result<Vec<_>, _>>()?;
                let possible = study.cell_count() * visible.len();
                shares.push(100.0 * visible.iter().sum::<usize>() as f64 / possible as f64);
            }
            println!(
                "| {} | {organizations} | {:.1}% | {:.1}% |",
                scenario.name(),
                shares[0],
                shares[1]
            );
        }
    }
    Ok(())
}

/// The largest distance between a value and the center of its bounds, in the unit of the field.
fn half_range(study: &Study) -> (f64, f64) {
    let field = &study.fields[0];
    let unit = 10_f64.powi(i32::from(field.decimals));
    let (min, max) = (field.min as f64 / unit, field.max as f64 / unit);
    (f64::midpoint(min, max), (max - min) / 2.0)
}

/// An average with Laplace noise on its sum and on its count. Each one takes half of the privacy parameter.
fn noisy_average(
    random: &mut Random,
    average: f64,
    count: f64,
    (center, half_range): (f64, f64),
    parts: f64,
    epsilon: f64,
) -> f64 {
    let sum = (average - center) * count + random.laplace(2.0 * parts * half_range / epsilon);
    let count = (count + random.laplace(2.0 * parts / epsilon)).max(1.0);
    center + sum / count
}

/// Prints the error that noise adds to a published average, for one protected row and for one protected organization.
///
/// # Errors
///
/// Fails when a study cannot be calculated.
pub fn noise(settings: Settings) -> Result<(), LabError> {
    println!("\n### Median relative error of an average with noise\n");
    println!("| Scenario | Group | Protected | 0.5 | 1 | 2 | 5 |");
    println!("| --- | --- | --- | --- | --- | --- | --- |");
    for scenario in Scenario::ALL {
        let mut study = scenario.benchmark(PeriodUnit::Month, 12);
        if let Analysis::Benchmark { measures } = &mut study.analysis {
            let statistics = vec![Statistic::Rows, Statistic::Organizations];
            for measure in measures {
                *measure = Measure {
                    statistics: statistics.clone(),
                    ..measure.clone()
                };
            }
        }
        let bounds = half_range(&study);
        // One organization can be in every cell. One row is in only one.
        let every_cell = study.cell_count() as f64;
        for organizations in [10, 30] {
            let runs = repeat(settings.seeds, settings.threads, |seed| {
                let plan = Plan {
                    scenario,
                    seed,
                    organizations,
                    months: 12,
                    difference: 0.0,
                };
                cells(&study, &tables(&plan, &study)?)
            });
            let runs = runs.into_iter().collect::<Result<Vec<_>, _>>()?;
            for protects_organization in [false, true] {
                let mut errors = Vec::new();
                for epsilon in [0.5, 1.0, 2.0, 5.0] {
                    let mut distances = Vec::new();
                    for (seed, cells) in (0..).zip(&runs) {
                        let mut random = Random::new(seed, NOISE_STREAM);
                        for cell in cells {
                            let (spread, count, parts) = if protects_organization {
                                (
                                    cell.by_organization,
                                    f64::from(cell.organizations),
                                    every_cell,
                                )
                            } else {
                                (cell.all_rows, cell.rows as f64, 1.0)
                            };
                            let Some(spread) = spread else { continue };
                            let noisy = noisy_average(
                                &mut random,
                                spread.mean,
                                count,
                                bounds,
                                parts,
                                epsilon,
                            );
                            distances.push(((noisy - spread.mean) / spread.mean).abs());
                        }
                    }
                    errors.push(format!("{:.1}%", 100.0 * median(distances)));
                }
                println!(
                    "| {} | {organizations} | {} | {} |",
                    scenario.name(),
                    if protects_organization {
                        "One organization"
                    } else {
                        "One row"
                    },
                    errors.join(" | ")
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_model_helps_when_the_effects_are_equal() {
        let mut all = Vec::new();
        for seed in 0..6 {
            all.extend(evaluate(Scenario::Shops, seed, 10, 12, 0.0).unwrap());
        }
        assert!(all.len() >= 58);
        assert!(percent(&all, |it| it.last.shared_error < it.last.own_error) > 60.0);
    }

    #[test]
    fn repeated_tasks_keep_their_order() {
        let results = repeat(20, 3, |seed| seed * 2);
        assert_eq!(results, (0..20).map(|seed| seed * 2).collect::<Vec<_>>());
    }

    #[test]
    fn a_median_is_in_the_middle() {
        assert_eq!(median(vec![3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(vec![4.0, 1.0, 2.0, 3.0]), 2.5);
    }

    #[test]
    fn less_noise_gives_a_smaller_error() {
        let mut random = Random::new(1, NOISE_STREAM);
        let mut error = |epsilon: f64| {
            let noisy = (0..500)
                .map(|_| noisy_average(&mut random, 10.0, 100.0, (50.0, 50.0), 1.0, epsilon));
            median(noisy.map(|noisy| (noisy - 10.0).abs()).collect())
        };
        assert!(error(5.0) < error(0.5));
        assert!(error(1e9) < 1e-6);
    }
}
