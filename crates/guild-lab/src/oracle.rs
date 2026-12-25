//! Cases for `tools/oracle`, which calculates the same results from the pooled rows with other tools.

use guild_compute::Outcome;
use guild_study::{Analysis, Feature, Penalty, PeriodUnit, Study};
use serde::Serialize;

use crate::measure::{calculate, tables};
use crate::scenario::LabError;
use crate::{Plan, Scenario};

/// Enough organizations for most categories, and few enough for a quick test.
const ORGANIZATIONS: usize = 14;
const SEED: u64 = 11;

/// One study with its pooled rows and the result of Federated Guild.
#[derive(Serialize)]
pub struct Case {
    name: String,
    study: Study,
    rows: Vec<PooledRow>,
    outcome: Outcome,
}

#[derive(Serialize)]
struct PooledRow {
    organization: usize,
    /// Periods since the first one of the study.
    period: i32,
    /// Position of the period inside the year.
    season: usize,
    levels: Vec<usize>,
    values: Vec<Option<i64>>,
}

fn studies(scenario: Scenario) -> Vec<(String, Study)> {
    let mut studies = vec![(
        format!("{} comparison", scenario.name()),
        scenario.benchmark(PeriodUnit::Month, 3),
    )];
    for penalty in [Penalty::None, Penalty::Automatic] {
        for (effects, segments) in [(true, false), (false, false), (false, true)] {
            let Some(mut study) = scenario.regression(12, 3, 5) else {
                continue;
            };
            let Analysis::Regression(model) = &mut study.analysis else {
                continue;
            };
            model.penalty = penalty;
            model.organization_effects = effects;
            if segments {
                study.segments = scenario.benchmark(PeriodUnit::Month, 1).segments;
                let features = study.segments.iter().map(|segment| Feature::Segment {
                    segment: segment.id.clone(),
                });
                model.features.extend(features);
            }
            let name = format!(
                "{} model, penalty {penalty:?}, organization effects {effects}, categories {segments}",
                scenario.name()
            );
            studies.push((name, study));
        }
    }
    studies
}

/// Calculates every case.
///
/// # Errors
///
/// Fails when a study cannot be calculated.
pub fn cases() -> Result<Vec<Case>, LabError> {
    let mut cases = Vec::new();
    for scenario in Scenario::ALL {
        for (name, study) in studies(scenario) {
            let plan = Plan {
                scenario,
                seed: SEED,
                organizations: ORGANIZATIONS,
                months: 15,
                difference: 0.1,
            };
            let tables = tables(&plan, &study)?;
            let outcome = calculate(&study, &tables)?;
            let rows = tables.iter().enumerate().flat_map(|(organization, table)| {
                let first = study.first_period;
                table.rows().iter().map(move |row| PooledRow {
                    organization,
                    period: row.period.since(first),
                    season: row.period.position(),
                    levels: row.levels.clone(),
                    values: row.values.clone(),
                })
            });
            let rows = rows.collect();
            cases.push(Case {
                name,
                study,
                rows,
                outcome,
            });
        }
    }
    Ok(cases)
}
