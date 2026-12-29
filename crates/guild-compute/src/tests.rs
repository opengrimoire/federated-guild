//! The two sums from start to end, and each disclosure rule with the attack that it stops.

use std::collections::{BTreeMap, BTreeSet};

use guild_study::{
    Combine, FORMAT, Feature, Field, Level, Measure, Penalty, Period, PeriodUnit, RowUnit, Rules,
    Segment, Statistic, Term, Transform,
};
use proptest::prelude::*;

use super::*;

const MONTHS: i32 = 15;
/// The largest number of sets of averages that the example of the rounded averages leaves.
const FEW_SETS: usize = 20;

fn first_period(unit: PeriodUnit) -> Period {
    match unit {
        PeriodUnit::Month => "2024-01",
        PeriodUnit::Quarter => "2024-Q1",
        PeriodUnit::Year => "2024",
    }
    .parse()
    .unwrap()
}

fn field(id: &str) -> Field {
    Field {
        id: id.to_owned(),
        label: id.to_owned(),
        meaning: "A number".to_owned(),
        unit: "MXN".to_owned(),
        decimals: 2,
        min: -100_000,
        max: 100_000,
        combine: Combine::Sum,
        commercial: false,
    }
}

fn study(analysis: Analysis, fields: &[&str]) -> Study {
    let level = |id: &str| Level {
        id: id.to_owned(),
        label: id.to_owned(),
    };
    Study {
        format: FORMAT,
        title: "Test".to_owned(),
        purpose: "Test".to_owned(),
        row: RowUnit::Week,
        first_period: first_period(PeriodUnit::Month),
        last_period: first_period(PeriodUnit::Month).plus(MONTHS - 1),
        fields: fields.iter().map(|id| field(id)).collect(),
        segments: vec![Segment {
            id: "sector".to_owned(),
            label: "Sector".to_owned(),
            levels: vec![level("hotel"), level("restaurant"), level("tour")],
        }],
        analysis,
        rules: Rules {
            min_organizations: 3,
            min_rows: 1,
            min_group: 3,
            max_rows: 10_000,
        },
    }
}

fn benchmark() -> Study {
    let statistics = vec![Statistic::Rows, Statistic::Organizations];
    study(
        Analysis::Benchmark {
            measures: vec![Measure {
                field: "income".to_owned(),
                statistics,
            }],
        },
        &["income"],
    )
}

fn regression(features: Vec<Feature>, organization_effects: bool) -> Study {
    let model = Regression {
        target: term("income"),
        features,
        organization_effects,
        penalty: Penalty::None,
        test_periods: 3,
    };
    let study = study(Analysis::Regression(model), &["income", "price"]);
    assert_eq!(
        study
            .problems()
            .iter()
            .filter(|problem| !matches!(problem, guild_study::Problem::Unused(_)))
            .count(),
        0
    );
    study
}

fn term(id: &str) -> Term {
    Term {
        field: id.to_owned(),
        transform: Transform::None,
    }
}

fn price() -> Feature {
    Feature::Number(term("price"))
}

fn sector() -> Feature {
    Feature::Segment {
        segment: "sector".to_owned(),
    }
}

fn row(month: i32, sector: usize, values: &[i64]) -> Row {
    Row {
        period: first_period(PeriodUnit::Month).plus(month),
        levels: vec![sector],
        values: values.iter().map(|&value| Some(value)).collect(),
    }
}

/// Rows without a pattern, but always the same for the same organization.
fn rows(seed: i64, sectors: &[usize]) -> Vec<Row> {
    let mut rows = Vec::new();
    for month in 0..MONTHS {
        for (position, &sector) in (0_i64..).zip(sectors) {
            for week in 0..3 {
                let noise = |salt: i64| {
                    ((seed * 7919
                        + i64::from(month) * 104_729
                        + position * 31
                        + week * 1_299_709
                        + salt)
                        * 48_271)
                        .rem_euclid(20_011)
                };
                rows.push(row(month, sector, &[noise(1) + 1000 * seed, noise(2)]));
            }
        }
    }
    rows
}

fn table(study: &Study, mut rows: Vec<Row>) -> Table {
    for row in &mut rows {
        row.values.truncate(study.fields.len());
    }
    Table::new(study, rows).unwrap()
}

fn add(vectors: &[Vec<i128>]) -> Vec<i128> {
    let mut total = vec![0; vectors[0].len()];
    for vector in vectors {
        assert_eq!(vector.len(), total.len());
        total
            .iter_mut()
            .zip(vector)
            .for_each(|(sum, value)| *sum += value);
    }
    total
}

fn count_total(study: &Study, tables: &[Table]) -> Vec<i128> {
    add(&tables
        .iter()
        .map(|table| counts(study, table).unwrap())
        .collect::<Vec<_>>())
}

fn value_total(study: &Study, tables: &[Table], selection: &Selection) -> Vec<i128> {
    let vectors: Vec<_> = tables
        .iter()
        .map(|table| values(study, table, selection).unwrap())
        .collect();
    let bounds = value_bounds(study, selection).unwrap();
    for vector in &vectors {
        assert_eq!(vector.len(), bounds.len());
        assert!(
            vector
                .iter()
                .zip(&bounds)
                .all(|(value, bound)| value.unsigned_abs() <= *bound)
        );
    }
    add(&vectors)
}

fn select_all(study: &Study, tables: &[Table]) -> Result<Selection, ComputeError> {
    select(study, &count_total(study, tables), 0)
}

fn model(study: &Study, tables: &[Table]) -> Model {
    let selection = select_all(study, tables).unwrap();
    match outcome(study, &selection, &value_total(study, tables, &selection)).unwrap() {
        Outcome::Regression(model) => model,
        Outcome::Benchmark(_) => panic!("the study is a regression"),
    }
}

fn cells(study: &Study, tables: &[Table]) -> Vec<CellResult> {
    let selection = select_all(study, tables).unwrap();
    match outcome(study, &selection, &value_total(study, tables, &selection)).unwrap() {
        Outcome::Benchmark(cells) => cells,
        Outcome::Regression(_) => panic!("the study is a benchmark"),
    }
}

fn group(study: &Study, members: std::ops::Range<i64>, sectors: &[usize]) -> Vec<Table> {
    members
        .map(|member| table(study, rows(member, sectors)))
        .collect()
}

#[test]
fn a_benchmark_has_the_average_of_all_rows() {
    let study = benchmark();
    let tables = group(&study, 0..4, &[0]);
    let results = cells(&study, &tables);
    assert_eq!(results.len(), usize::try_from(MONTHS).unwrap());
    let first: Vec<f64> = tables
        .iter()
        .flat_map(|table| table.rows())
        .filter(|row| row.period == study.first_period)
        .map(|row| row.values[0].unwrap() as f64 / 100.0)
        .collect();
    let spread = results[0].all_rows.unwrap();
    assert!((spread.mean - first.iter().sum::<f64>() / 12.0).abs() < 1e-9);
    assert_eq!((results[0].rows, results[0].organizations), (12, 4));
}

#[test]
fn the_own_result_has_only_the_rows_of_one_organization() {
    let study = benchmark();
    let table = table(&study, rows(3, &[0]));
    let Outcome::Benchmark(cells) = own_outcome(&study, &table).unwrap() else {
        panic!("the study is a benchmark");
    };
    assert_eq!(cells.len(), usize::try_from(MONTHS).unwrap());
    for cell in cells {
        let own: Vec<f64> = table
            .rows()
            .iter()
            .filter(|row| row.period == cell.period)
            .map(|row| row.values[0].unwrap() as f64 / 100.0)
            .collect();
        let mean = own.iter().sum::<f64>() / own.len() as f64;
        assert!((cell.all_rows.unwrap().mean - mean).abs() < 1e-9);
        assert_eq!((cell.rows, cell.organizations), (3, 1));
    }
}

/// Puts a description back into the two vectors.
fn vectors(cells: &[CellNumbers]) -> (Vec<i128>, Vec<i128>) {
    let mut values = Vec::new();
    for cell in cells.iter().filter_map(|cell| cell.values) {
        values.extend([i128::from(cell.has_data), i128::from(cell.rows)]);
        for sums in [cell.all_rows, cell.by_organization].into_iter().flatten() {
            values.extend([sums.sum, sums.squares]);
        }
    }
    let counts = cells.iter().map(|cell| i128::from(cell.has_data)).collect();
    (counts, values)
}

#[test]
fn the_preview_has_every_number_that_can_leave() {
    let mut study = benchmark();
    study.rules.min_rows = 3;
    let mut tables = group(&study, 0..4, &[0, 1]);
    // The first organization has two rows of tours in one month, which are too few.
    let mut own = rows(0, &[0, 1]);
    own.extend([row(2, 2, &[700]), row(2, 2, &[900])]);
    tables[0] = table(&study, own);

    let preview = preview(&study, &tables[0]).unwrap();
    assert_eq!(preview.len(), count_length(&study).unwrap());
    let hidden = preview
        .iter()
        .find(|cell| (cell.period, cell.levels[0]) == (study.first_period.plus(2), 2))
        .unwrap();
    assert!(!hidden.has_data);
    assert_eq!(hidden.values.unwrap().rows, 0);
    assert_eq!(hidden.values.unwrap().all_rows.unwrap().sum, 0);

    let counts = counts(&study, &tables[0]).unwrap();
    let selection = select_all(&study, &tables).unwrap();
    let values = values(&study, &tables[0], &selection).unwrap();
    let sent = describe(&study, &counts, Some((&selection, &values))).unwrap();
    // The description loses no number, and it says nothing that the approval did not show.
    assert_eq!(vectors(&sent), (counts.clone(), values.clone()));
    assert!(sent.iter().any(|cell| cell.values.is_none()));
    for (sent, shown) in sent.iter().zip(&preview) {
        let mut expected = shown.clone();
        if sent.values.is_none() {
            expected.values = None;
        }
        assert_eq!(sent, &expected);
    }

    let short = &values[..values.len() - 1];
    assert_eq!(
        describe(&study, &counts, Some((&selection, short))),
        Err(ComputeError::WrongTotal)
    );
}

#[test]
fn the_numbers_of_a_model_have_no_words_yet() {
    let study = regression(vec![price()], false);
    let table = table(&study, rows(1, &[0]));
    assert_eq!(preview(&study, &table), Err(ComputeError::NotShown));
}

#[test]
fn the_averages_of_organizations_count_each_one_once() {
    let mut study = benchmark();
    study.rules.min_organizations = 5;
    study.analysis = Analysis::Benchmark {
        measures: vec![Measure {
            field: "income".to_owned(),
            statistics: vec![Statistic::Organizations],
        }],
    };
    // The first organization has many rows of 90, and each other one has a single row.
    let mut data = vec![vec![row(0, 0, &[9000]); 40]];
    data.extend((1..5).map(|value| vec![row(0, 0, &[value * 1000])]));
    let tables: Vec<_> = data.into_iter().map(|rows| table(&study, rows)).collect();
    let spread = cells(&study, &tables)[0].by_organization.unwrap();
    assert!((spread.mean - 38.0).abs() < 1e-9);
    assert!((spread.deviation.unwrap() - 31.144_823_004_794_87).abs() < 1e-9);
}

/// Every group of averages of five organizations that gives these two sums. The averages are the ones that this many rows of whole numbers from 1 to 5 can have.
fn averages_behind(sum: i128, squares: i128, scale: i128) -> usize {
    let possible: BTreeSet<i128> = (3..=8)
        .flat_map(|rows| (rows..=5 * rows).map(move |sum| (2 * sum * scale + rows) / (2 * rows)))
        .collect();
    let possible: Vec<i128> = possible.into_iter().collect();
    let mut found = 0;
    let mut open = vec![(0, 0, sum, squares)];
    while let Some((taken, first, sum, squares)) = open.pop() {
        if taken == 5 {
            found += usize::from((sum, squares) == (0, 0));
            continue;
        }
        for (position, &average) in possible.iter().enumerate().skip(first) {
            if average * (5 - taken) > sum || average * average > squares {
                break;
            }
            open.push((
                taken + 1,
                position,
                sum - average,
                squares - average * average,
            ));
        }
    }
    found
}

/// The sum and the sum of squares of a few averages can have only one solution when the averages are exact. So they are rounded, and more than one group fits.
#[test]
fn attack_the_averages_behind_a_published_average_and_spread() {
    let mut study = benchmark();
    study.rules.min_organizations = 5;
    study.rules.min_rows = 3;
    study.fields[0].decimals = 0;
    study.fields[0].min = 1;
    study.fields[0].max = 5;
    study.analysis = Analysis::Benchmark {
        measures: vec![Measure {
            field: "income".to_owned(),
            statistics: vec![Statistic::Organizations],
        }],
    };
    let stars: [&[i64]; 5] = [
        &[5, 4, 4],
        &[3, 3, 4, 5, 5, 1, 2],
        &[5, 5, 4, 5],
        &[2, 3, 4, 4, 5, 5],
        &[1, 4, 4, 5, 3],
    ];
    let tables: Vec<_> = stars
        .iter()
        .map(|stars| {
            let rows = stars.iter().map(|&value| row(0, 0, &[value])).collect();
            table(&study, rows)
        })
        .collect();
    let selection = select_all(&study, &tables).unwrap();
    let total = value_total(&study, &tables, &selection);
    assert_eq!(total[..2], [5, 25]);
    assert_eq!(total[2], 43 + 33 + 48 + 38 + 34);
    let sets = averages_behind(total[2], total[3], 10);
    // The rounding leaves more than one set, but not many. The approval page says it.
    assert!((2..=FEW_SETS).contains(&sets), "{sets}");

    let exact = |scale: i128| -> (i128, i128) {
        let averages = stars.iter().map(|stars| {
            let rows = i128::try_from(stars.len()).unwrap();
            let sum: i128 = stars.iter().map(|&value| i128::from(value)).sum();
            (2 * sum * scale + rows) / (2 * rows)
        });
        averages.fold((0, 0), |(sum, squares), average| {
            (sum + average, squares + average * average)
        })
    };
    let (sum, squares) = exact(1_000_000);
    assert_eq!(averages_behind(sum, squares, 1_000_000), 1);
}

#[test]
fn a_shared_model_is_equal_to_one_with_all_rows_together() {
    let study = regression(vec![price(), Feature::Season, sector()], false);
    let data: Vec<_> = (0..4).map(|member| rows(member, &[0, 1, 2])).collect();
    let tables: Vec<_> = data
        .iter()
        .map(|rows| table(&study, rows.clone()))
        .collect();
    let selection = select_all(&study, &tables).unwrap();
    let shared = value_total(&study, &tables, &selection);
    let together = values(&study, &table(&study, data.concat()), &selection).unwrap();
    // Only the number of organizations is different.
    assert_eq!(shared[1..], together[1..]);
}

#[test]
fn a_model_finds_exact_effects_and_never_shows_the_levels() {
    let study = regression(vec![price(), sector()], true);
    let tables: Vec<_> = (0..5)
        .map(|member| {
            let mut rows = rows(member, &[0, 1]);
            for row in &mut rows {
                let effect = if row.levels[0] == 1 { 700 } else { 0 };
                row.values[0] = Some(5000 * member + 2 * row.values[1].unwrap() + effect);
            }
            table(&study, rows)
        })
        .collect();
    let model = model(&study, &tables);
    assert_eq!(model.coefficients.len(), 2);
    assert!((model.coefficients[0].value - 2.0).abs() < 1e-8);
    assert!((model.coefficients[1].value - 7.0).abs() < 1e-6);
    assert!(model.explained > 0.999_999);
    assert_eq!(model.intercept, None);

    // Another level for one organization changes nothing in its contribution, except the rounding.
    let selection = Selection::Regression(model.selection.clone());
    let moved = tables[1].rows().iter().cloned().map(|mut row| {
        row.values[0] = row.values[0].map(|value| value + 10_000);
        row
    });
    let before = values(&study, &tables[1], &selection).unwrap();
    let after = values(&study, &table(&study, moved.collect()), &selection).unwrap();
    let largest = before
        .iter()
        .map(|value| value.unsigned_abs())
        .max()
        .unwrap();
    for (before, after) in before.iter().zip(&after) {
        assert!((before - after).unsigned_abs() <= largest / 1_000_000_000);
    }

    let local = model.for_organization(&study, &tables[3]).unwrap();
    let predictions = local.predictions(&study, &tables[3], 12..15).unwrap();
    assert_eq!(predictions.len(), 18);
    assert!(
        predictions
            .iter()
            .all(|row| (row.actual - row.predicted).abs() < 1e-6)
    );
}

#[test]
fn a_model_does_not_train_with_the_test_periods() {
    let study = regression(vec![price()], true);
    let tables = group(&study, 0..3, &[0]);
    let selection = select_all(&study, &tables).unwrap();
    let mut changed = rows(0, &[0]);
    for row in changed
        .iter_mut()
        .filter(|row| row.period.since(study.first_period) >= 12)
    {
        row.values = vec![Some(1), Some(99_999)];
    }
    let changed = table(&study, changed);
    assert_eq!(
        values(&study, &tables[0], &selection),
        values(&study, &changed, &selection)
    );
    assert_eq!(
        check(&study, &tables[0], &model(&study, &tables), 11..15),
        Err(ComputeError::InvalidStudy)
    );
}

#[test]
fn the_check_recommends_a_model_only_when_it_helps() {
    let mut study = regression(vec![price(), Feature::Season], true);
    let Analysis::Regression(definition) = &mut study.analysis else {
        unreachable!()
    };
    definition.penalty = Penalty::Automatic;
    let organization = |member: i64, effect: i64| {
        let mut rows = rows(member, &[0]);
        for row in &mut rows {
            let noise = row.values[0].unwrap() - 1000 * member;
            row.values[0] = Some(effect * row.values[1].unwrap() + noise);
        }
        table(&study, rows)
    };
    let mut tables: Vec<_> = (0..12).map(|member| organization(member, 2)).collect();
    tables.push(organization(12, -3));
    let model = model(&study, &tables);
    let different = check(&study, &tables[12], &model, 12..15).unwrap();
    assert!(!different.recommended && different.shared_error > different.own_error);
    let helped = (0..12).filter(|&member| {
        let check = check(&study, &tables[member], &model, 12..15).unwrap();
        check.shared_error < check.own_error
    });
    assert!(helped.count() >= 8);
}

#[test]
fn an_impossible_total_is_an_error() {
    let study = benchmark();
    let length = count_length(&study).unwrap();
    assert_eq!(
        select(&study, &vec![-1; length], 0),
        Err(ComputeError::WrongTotal)
    );
    assert_eq!(
        select(&study, &vec![i128::MAX; length], 0),
        Err(ComputeError::WrongTotal)
    );
    assert!(matches!(
        select(&study, &[5], 0),
        Err(ComputeError::WrongLength { .. })
    ));
    let tables = group(&study, 0..3, &[0]);
    let selection = select_all(&study, &tables).unwrap();
    let mut total = value_total(&study, &tables, &selection);
    total[0] = 2;
    assert_eq!(
        outcome(&study, &selection, &total),
        Err(ComputeError::TooFewOrganizations)
    );
    for study in [study, regression(vec![price()], false)] {
        let selection = select_all(&study, &group(&study, 0..5, &[0])).unwrap();
        for impossible in [i128::MIN, i128::MAX] {
            let mut total = vec![5; value_bounds(&study, &selection).unwrap().len()];
            *total.last_mut().unwrap() = impossible;
            assert_eq!(
                outcome(&study, &selection, &total),
                Err(ComputeError::WrongTotal)
            );
        }
    }
}

#[test]
fn a_study_that_does_not_fit_is_an_error() {
    let mut study = benchmark();
    assert_eq!(check_size(&study, limits::GROUP), Ok(()));
    study.fields[0].max = limits::BOUND;
    study.rules.max_rows = limits::ROWS;
    assert_eq!(
        check_size(&study, limits::GROUP),
        Err(ComputeError::TooLarge)
    );
    assert_eq!(
        check_size(
            &regression(vec![price(), Feature::Season], true),
            limits::GROUP
        ),
        Ok(())
    );
}

/// The value of the server is the total of the second sum. If the only organization of a cell can change its data without any effect on the total, the server learns nothing about it.
fn assert_total_ignores(study: &Study, tables: &[Table], other: Table) {
    let selection = select_all(study, tables).unwrap();
    let before = value_total(study, tables, &selection);
    let mut changed = tables.to_vec();
    *changed.last_mut().unwrap() = other;
    assert_eq!(
        count_total(study, tables),
        count_total(study, &changed),
        "the counts must be the same"
    );
    assert_eq!(before, value_total(study, &changed, &selection));
}

/// Rules 1 and 2. Without them, the total of the cell is the value of its only organization.
#[test]
fn attack_a_cell_with_one_organization() {
    let study = benchmark();
    let mut tables = group(&study, 0..3, &[0]);
    tables.push(table(&study, rows(3, &[2])));
    let results = cells(&study, &tables);
    assert!(results.iter().all(|cell| cell.levels == [0]));
    let changed = rows(3, &[2]).into_iter().map(|mut row| {
        row.values[0] = row.values[0].map(|value| value + 1);
        row
    });
    assert_total_ignores(&study, &tables, table(&study, changed.collect()));
}

/// A limit that no rule stops. Nobody can check the number that one organization adds to a protected sum.
/// One that says "two" where it has no data opens a cell with one honest organization, and the result of that cell is the data of this one.
#[test]
fn one_false_count_opens_a_cell_with_one_organization() {
    let study = benchmark();
    let lie = i128::from(study.rules.min_organizations) - 1;
    let alone = table(&study, rows(3, &[2]));
    let mut tables = group(&study, 0..3, &[0]);
    tables.push(alone.clone());
    assert!(cells(&study, &tables).iter().all(|cell| cell.levels == [0]));

    // The first sum. One of the others adds the lie to every cell that has one organization.
    let mut counts = count_total(&study, &tables);
    for count in counts.iter_mut().filter(|count| **count == 1) {
        *count += lie;
    }
    let selection = select(&study, &counts, 0).unwrap();
    let Selection::Benchmark(parts) = &selection else {
        unreachable!()
    };
    let Analysis::Benchmark { measures } = &study.analysis else {
        unreachable!()
    };
    // The second sum. It repeats the lie about the organizations, and adds no rows and no values.
    let mut total = value_total(&study, &tables, &selection);
    let mut place = 0;
    for visible in &parts.visible {
        if total[place] == 1 {
            total[place] += lie;
        }
        place += 2 + 2 * measures[visible.measure].statistics.len();
    }
    let Outcome::Benchmark(found) = outcome(&study, &selection, &total).unwrap() else {
        unreachable!()
    };
    let Outcome::Benchmark(own) = own_outcome(&study, &alone).unwrap() else {
        unreachable!()
    };
    let opened: Vec<&CellResult> = found.iter().filter(|cell| cell.levels == [2]).collect();
    assert_eq!(opened.len(), own.len());
    for (opened, own) in opened.iter().zip(&own) {
        assert_eq!(opened.organizations, study.rules.min_organizations);
        assert_eq!((opened.period, opened.rows), (own.period, own.rows));
        assert_eq!(opened.all_rows.unwrap().mean, own.all_rows.unwrap().mean);
    }
}

/// Rule 3. Without it, the only row of an organization enters the cell.
#[test]
fn attack_an_organization_with_one_customer() {
    let mut study = benchmark();
    study.rules.min_rows = 3;
    let mut tables = group(&study, 0..3, &[0]);
    tables.push(table(&study, vec![row(0, 0, &[7000])]));
    assert_eq!(cells(&study, &tables)[0].organizations, 3);
    assert_total_ignores(&study, &tables, table(&study, vec![row(0, 0, &[9000])]));
}

/// Rule 4 in a model. Without it, the products with a sector are the total of that sector, and the total minus the visible sectors shows the hidden one.
#[test]
fn attack_a_model_with_a_sector_of_one_organization() {
    let study = regression(vec![price(), sector()], false);
    let mut tables = group(&study, 0..6, &[0, 1]);
    tables.push(table(&study, rows(6, &[2])));
    let selection = select_all(&study, &tables).unwrap();
    let Selection::Regression(parts) = &selection else {
        unreachable!()
    };
    assert_eq!(parts.categories, [Some(vec![0, 1])]);
    assert_total_ignores(&study, &tables, table(&study, rows(60, &[2])));
}

/// Rule 4 between two features. Without counts for pairs, the product of a month and a sector is the number of rows of one organization.
#[test]
fn attack_a_model_with_one_organization_in_a_month_of_a_sector() {
    for effects in [false, true] {
        let study = regression(vec![price(), Feature::Season, sector()], effects);
        // Everybody has restaurants the whole year. Hotels exist in January for one organization only.
        let data = |member: i64, january: bool| {
            let rows = rows(member, &[0, 1]).into_iter();
            rows.filter(|row| row.levels[0] == 1 || january || row.period.position() > 0)
                .collect::<Vec<_>>()
        };
        let tables: Vec<_> = (0..8)
            .map(|member| table(&study, data(member, member == 0)))
            .collect();
        let Selection::Regression(parts) = select_all(&study, &tables).unwrap() else {
            unreachable!()
        };
        let january = parts.categories[0]
            .as_ref()
            .is_some_and(|months| months.contains(&0));
        let hotels = parts.categories[1]
            .as_ref()
            .is_some_and(|sectors| sectors.contains(&0));
        if !effects {
            assert!(!(january && hotels), "{parts:?}");
        }
        // With organization effects, the product is a sum over all organizations with both, also in different rows.
        assert!(effects == (january && hotels), "{parts:?}");
    }
}

/// A sector that never changes inside an organization gives nothing to a model with organization effects. Its rows must stay.
#[test]
fn a_fixed_sector_leaves_the_model_without_its_rows() {
    let study = regression(vec![price(), Feature::Season, sector()], true);
    let tables: Vec<_> = (0..4)
        .map(|member| table(&study, rows(member, &[usize::from(member == 3)])))
        .collect();
    let model = model(&study, &tables);
    assert_eq!(model.selection.categories[1], None);
    assert_eq!(model.coefficients.len(), 12);
    assert_eq!((model.organizations, model.rows), (4, 4 * 36));
}

/// Rule 7. A cell with enough organizations in the count can have one less in the values.
#[test]
fn attack_a_member_that_leaves_between_both_sums() {
    let study = benchmark();
    let mut tables = group(&study, 0..5, &[0]);
    tables.extend(group(&study, 5..8, &[1]));
    let counts = count_total(&study, &tables);
    let selection = select(&study, &counts, 0).unwrap();
    assert!(still_enough(&study, &counts, 0, &selection));
    assert!(!still_enough(&study, &counts, 1, &selection));
    // A new attempt without the weaker cells is possible.
    let Selection::Benchmark(smaller) = select(&study, &counts, 1).unwrap() else {
        unreachable!()
    };
    assert!(
        smaller
            .visible
            .iter()
            .all(|cell| study.cell_at(cell.cell).unwrap().1 == [0])
    );
    assert_eq!(
        select(&study, &counts, 3),
        Err(ComputeError::TooFewOrganizations)
    );
}

fn column(name: &str) -> FieldSource {
    FieldSource {
        column: format!("column {name}"),
        factor: "1".to_owned(),
        answers: Answers::new(),
    }
}

/// Each field and segment has a column with its name, and each category has a text with its name.
fn sources(study: &Study) -> Sources {
    let segments = study.segments.iter().map(|segment| {
        let levels = segment.levels.iter().map(|level| level.id.clone());
        let levels = levels.map(|id| (id.clone(), Some(id))).collect();
        (
            segment.id.clone(),
            SegmentSource::Texts {
                column: segment.id.clone(),
                levels,
            },
        )
    });
    let fields = study.fields.iter().map(|field| &field.id);
    Sources {
        date: "date".to_owned(),
        filters: BTreeMap::new(),
        answers: Answers::new(),
        fields: fields.map(|id| (id.clone(), column(id))).collect(),
        segments: segments.collect(),
    }
}

fn release(study: &Study, members: std::ops::Range<i64>, sectors: &[usize]) -> Release {
    let tables = group(study, members.clone(), sectors);
    let counts = count_total(study, &tables);
    let release = Release {
        study: study.clone(),
        sources: sources(study),
        contributors: members
            .map(|member| format!("member {member}"))
            .collect::<BTreeSet<_>>(),
        lost: 0,
        assumed_lost: 0,
        selection: select(study, &counts, 0).unwrap(),
        counts,
    };
    assert_eq!(release.check(), Ok(()));
    release
}

/// Rules 5 and 6. The attack is the same for a new study and for a sum that failed only in the words of the server.
#[test]
fn attack_two_totals_that_differ_by_one_member() {
    for study in [benchmark(), regression(vec![price()], true)] {
        let all = group(&study, 0..8, &[0]);
        let selection = select_all(&study, &all).unwrap();
        let (first, second) = (
            value_total(&study, &all, &selection),
            value_total(&study, &all[..7], &selection),
        );
        let stolen: Vec<i128> = first
            .iter()
            .zip(&second)
            .map(|(first, second)| first - second)
            .collect();
        assert_eq!(
            stolen,
            values(&study, &all[7], &selection).unwrap(),
            "the attack works without the rule"
        );

        let (all, without) = (release(&study, 0..8, &[0]), release(&study, 0..7, &[0]));
        assert_eq!(
            refusal(std::slice::from_ref(&all), &without),
            Err(Refusal::FewMembersDiffer)
        );
        assert_eq!(
            refusal(std::slice::from_ref(&without), &all),
            Err(Refusal::FewMembersDiffer)
        );
        assert_eq!(refusal(std::slice::from_ref(&all), &all), Ok(()));
        assert_eq!(
            refusal(std::slice::from_ref(&all), &release(&study, 0..5, &[0])),
            Ok(())
        );
    }
}

/// Rule 5 does not depend on the study: another title or another name for the field is the same question.
#[test]
fn attack_the_same_question_with_other_names() {
    let first = release(&benchmark(), 0..8, &[0]);
    let mut other = benchmark();
    other.title = "Another study".to_owned();
    other.last_period = other.last_period.plus(-2);
    let mut second = release(&benchmark(), 0..7, &[0]);
    let tables: Vec<_> = (0..7)
        .map(|member| {
            let end = other.last_period;
            table(
                &other,
                rows(member, &[0])
                    .into_iter()
                    .filter(|row| row.period <= end)
                    .collect(),
            )
        })
        .collect();
    second.counts = count_total(&other, &tables);
    second.selection = select(&other, &second.counts, 0).unwrap();
    other.fields[0].id = "sales".to_owned();
    let Analysis::Benchmark { measures } = &mut other.analysis else {
        unreachable!()
    };
    measures[0].field = "sales".to_owned();
    second.study = other;
    second.sources.fields = BTreeMap::from([("sales".to_owned(), column("income"))]);
    assert_eq!(
        refusal(std::slice::from_ref(&first), &second),
        Err(Refusal::FewMembersDiffer)
    );
    // Another column under the same label is a changed answer, and another label is another question.
    second.sources.fields = BTreeMap::from([("sales".to_owned(), column("tickets"))]);
    assert_eq!(
        refusal(std::slice::from_ref(&first), &second),
        Err(Refusal::OtherNumbers)
    );
    second.study.fields[0].label = "Tickets".to_owned();
    assert_eq!(refusal(&[first], &second), Ok(()));
}

/// The groups differ by many members, but only one of them has data in the cell.
#[test]
fn attack_a_cell_where_only_one_of_the_new_members_has_data() {
    let study = benchmark();
    let small = release(&study, 0..5, &[0]);
    let mut large = release(&study, 0..9, &[0]);
    let mut tables = group(&study, 0..6, &[0]);
    tables.extend(group(&study, 6..9, &[1]));
    large.counts = count_total(&study, &tables);
    large.selection = select(&study, &large.counts, 0).unwrap();
    assert_eq!(refusal(&[small], &large), Err(Refusal::FewMembersDiffer));
}

/// Four groups with different counts in one cell. The first, minus the second and the third, plus the fourth, is one organization. A member of all four sees it only if it looks at the counts of the cell.
#[test]
fn attack_a_combination_of_four_totals() {
    let study = benchmark();
    // The common part has 5 members with data, and the others have 5, 10 and 1.
    let make = |members: &[(i64, i64)]| {
        let tables: Vec<_> = members
            .iter()
            .flat_map(|&(first, end)| group(&study, first..end, &[0]))
            .collect();
        let counts = count_total(&study, &tables);
        Release {
            contributors: members
                .iter()
                .flat_map(|&(first, end)| first..end)
                .map(|member| format!("member {member}"))
                .collect(),
            selection: select(&study, &counts, 0).unwrap(),
            counts,
            ..release(&study, 0..5, &[0])
        }
    };
    let common = make(&[(0, 5)]);
    let first = make(&[(0, 10)]);
    let second = make(&[(0, 5), (10, 20)]);
    let all = make(&[(0, 21)]);
    let value = |release: &Release, factor: i128| {
        let tables: Vec<_> = (0..21)
            .filter(|member| release.contributors.contains(&format!("member {member}")))
            .map(|member| table(&study, rows(member, &[0])))
            .collect();
        value_total(&study, &tables, &release.selection)
            .into_iter()
            .map(|value| value * factor)
            .collect::<Vec<_>>()
    };
    let stolen = add(&[
        value(&all, 1),
        value(&first, -1),
        value(&second, -1),
        value(&common, 1),
    ]);
    assert_eq!(
        stolen,
        values(&study, &table(&study, rows(20, &[0])), &all.selection).unwrap(),
        "the attack works without the rule"
    );
    assert_eq!(refusal(&[common.clone(), first.clone()], &all), Ok(()));
    assert_eq!(
        refusal(&[common.clone(), first.clone()], &second),
        Err(Refusal::Combination)
    );
    assert_eq!(
        refusal(&[common, first, second], &all),
        Err(Refusal::Combination)
    );
}

/// The groups differ by five members in the counts, but four members left the first one before its values.
#[test]
fn attack_a_difference_with_lost_members() {
    let study = benchmark();
    let mut large = release(&study, 0..20, &[0]);
    large.contributors = release(&study, 0..16, &[0]).contributors;
    large.lost = 4;
    let small = release(&study, 0..15, &[0]);
    assert_eq!(
        refusal(std::slice::from_ref(&large), &small),
        Err(Refusal::FewMembersDiffer)
    );
    assert_eq!(refusal(&[large], &release(&study, 0..10, &[0])), Ok(()));
}

/// The second attempt of a sum hides more, because the first one lost members. The record keeps the real loss, because a larger one would excuse larger differences.
#[test]
fn a_selection_for_a_larger_loss_is_valid() {
    let study = benchmark();
    let mut later = release(&study, 0..8, &[0]);
    let mut tables = group(&study, 0..4, &[0, 1]);
    tables.extend(group(&study, 4..8, &[0]));
    later.counts = count_total(&study, &tables);
    later.selection = select(&study, &later.counts, 2).unwrap();
    assert_ne!(
        later.selection,
        select(&study, &later.counts, 0).unwrap(),
        "a loss of two hides the second sector"
    );
    assert_eq!(later.check(), Err(ComputeError::InvalidStudy));
    later.assumed_lost = 2;
    assert_eq!(later.check(), Ok(()));
    later.lost = 1;
    assert_eq!(later.check(), Ok(()));
    later.lost = 6;
    assert_eq!(later.check(), Err(ComputeError::InvalidStudy));
}

/// Two models with the same definition can hide different sectors, and then their rows are different.
#[test]
fn attack_two_models_with_other_hidden_sectors() {
    let study = regression(vec![price(), sector()], false);
    let mut strict = study.clone();
    strict.rules.min_organizations = 5;
    let make = |study: &Study| {
        let mut tables = group(study, 0..8, &[0, 1]);
        tables.truncate(5);
        tables.extend(group(study, 5..8, &[0, 1, 2]));
        let counts = count_total(study, &tables);
        Release {
            selection: select(study, &counts, 0).unwrap(),
            counts,
            ..release(study, 0..8, &[0, 1])
        }
    };
    let (first, second) = (make(&study), make(&strict));
    assert_ne!(first.selection, second.selection);
    assert_eq!(refusal(&[first], &second), Err(Refusal::OtherDivision));
}

/// A damaged record cannot say that a new total is safe.
#[test]
fn refuses_a_record_that_contradicts_itself() {
    let good = release(&benchmark(), 0..8, &[0]);
    let refused = |change: &dyn Fn(&mut Release)| {
        let mut damaged = good.clone();
        change(&mut damaged);
        assert_eq!(
            refusal(std::slice::from_ref(&damaged), &good),
            Err(Refusal::Unreadable)
        );
        assert_eq!(
            refusal(std::slice::from_ref(&good), &damaged),
            Err(Refusal::Unreadable)
        );
    };
    refused(&|release| release.sources.fields.clear());
    refused(&|release| release.sources.segments.clear());
    refused(&|release| release.counts[0] = -1);
    refused(&|release| release.counts[0] = 2);
    refused(&|release| release.lost = 6);
    refused(&|release| {
        if let Selection::Benchmark(selection) = &mut release.selection {
            selection.visible[0].cell = usize::MAX;
        }
    });
}

/// One column that is connected to two fields would give two results about the same numbers in one study.
#[test]
fn refuses_one_column_for_two_fields() {
    let mut release = release(&regression(vec![price()], true), 0..8, &[0]);
    let price = release.sources.fields.get_mut("price").unwrap();
    *price = FieldSource {
        factor: "100".to_owned(),
        ..column("income")
    };
    assert!(release.check().is_err());
}

/// The other members give the same numbers again. So the difference of the two totals is what this member changed, and with another unit that is its complete value.
#[test]
fn attack_the_same_question_after_a_member_changed_its_answer() {
    let study = benchmark();
    let first = release(&study, 0..8, &[0]);
    let refused = |change: &dyn Fn(&mut Sources), refusal_expected| {
        let mut second = first.clone();
        change(&mut second.sources);
        let earlier = std::slice::from_ref(&first);
        assert_eq!(refusal(earlier, &second), Err(refusal_expected));
        assert_eq!(
            sources_refusal([first.origin()], &study, &second.sources),
            Err(refusal_expected)
        );
    };
    refused(
        &|sources| sources.fields.get_mut("income").unwrap().factor = "1000".to_owned(),
        Refusal::OtherNumbers,
    );
    refused(
        &|sources| *sources.fields.get_mut("income").unwrap() = column("net income"),
        Refusal::OtherNumbers,
    );
    refused(
        &|sources| {
            let paid = BTreeMap::from([("paid".to_owned(), true)]);
            sources.filters.insert("status".to_owned(), paid);
        },
        Refusal::OtherDivision,
    );
    refused(
        &|sources| sources.date = "date of payment".to_owned(),
        Refusal::OtherDivision,
    );
    refused(
        &|sources| {
            for source in sources.segments.values_mut() {
                if let SegmentSource::Texts { column, .. } = source {
                    *column = "sector of the customer".to_owned();
                }
            }
        },
        Refusal::OtherDivision,
    );
    refused(
        &|sources| {
            for source in sources.segments.values_mut() {
                *source = SegmentSource::Constant {
                    level: "hotels".to_owned(),
                };
            }
        },
        Refusal::OtherDivision,
    );
    assert_eq!(refusal(std::slice::from_ref(&first), &first), Ok(()));
    assert_eq!(
        sources_refusal([first.origin()], &study, &first.sources),
        Ok(())
    );
}

/// An administrator can change a word of the meaning or the name of the unit. The other members would give the same numbers again, so another factor of this member still shows its value.
#[test]
fn attack_a_changed_answer_behind_a_changed_word() {
    let first = release(&benchmark(), 0..8, &[0]);
    let mut study = benchmark();
    study.fields[0].meaning += ".";
    study.fields[0].unit = "thousands".to_owned();
    let mut sources = sources(&study);
    assert_eq!(sources_refusal([first.origin()], &study, &sources), Ok(()));
    sources.fields.get_mut("income").unwrap().factor = "0.001".to_owned();
    assert_eq!(
        sources_refusal([first.origin()], &study, &sources),
        Err(Refusal::OtherNumbers)
    );
}

/// The same file with another answer to one of its doubts gives other numbers.
#[test]
fn attack_the_same_file_with_another_answer() {
    let study = benchmark();
    let with = |sources: &mut Sources, dash: &str, equal: &str| {
        let income = sources.fields.get_mut("income").unwrap();
        income.answers = Answers::from([("dash".to_owned(), dash.to_owned())]);
        sources.answers = Answers::from([("equal rows".to_owned(), equal.to_owned())]);
    };
    let mut first = release(&study, 0..8, &[0]);
    with(&mut first.sources, "zero", "keep");
    let refused = |dash: &str, equal: &str| {
        let mut second = first.clone();
        with(&mut second.sources, dash, equal);
        refusal(std::slice::from_ref(&first), &second)
    };
    assert_eq!(refused("zero", "keep"), Ok(()));
    assert_eq!(refused("missing", "keep"), Err(Refusal::OtherNumbers));
    assert_eq!(refused("zero", "leave out"), Err(Refusal::OtherDivision));
    // The doubts are not in every file.
    let clean = sources(&study);
    assert_eq!(sources_refusal([first.origin()], &study, &clean), Ok(()));
}

/// A new month brings new texts to a column with a filter. They change no earlier row.
#[test]
fn a_filter_can_know_new_texts() {
    let study = benchmark();
    let filtered = |texts: &[(&str, bool)]| {
        let texts = texts.iter().map(|&(text, keep)| (text.to_owned(), keep));
        let mut release = release(&study, 0..8, &[0]);
        let filters = [("status".to_owned(), texts.collect())];
        release.sources.filters = BTreeMap::from(filters);
        release
    };
    let first = filtered(&[("paid", true), ("cancelled", false)]);
    let check = |texts| refusal(std::slice::from_ref(&first), &filtered(texts));
    let new = [("paid", true), ("cancelled", false), ("returned", false)];
    assert_eq!(check(&new), Ok(()));
    let other = [("paid", true), ("cancelled", true)];
    assert_eq!(check(&other), Err(Refusal::OtherDivision));
    assert_eq!(check(&[("sold", true)]), Err(Refusal::OtherDivision));
}

/// The total without sectors minus the visible sectors is the hidden one.
#[test]
fn attack_a_total_without_the_categories() {
    let first = release(&benchmark(), 0..8, &[0]);
    let mut other = benchmark();
    other.segments.clear();
    let mut second = first.clone();
    second.counts = vec![8; count_length(&other).unwrap()];
    second.selection = select(&other, &second.counts, 0).unwrap();
    second.sources = sources(&other);
    second.study = other;
    assert_eq!(refusal(&[first], &second), Err(Refusal::OtherDivision));
}

/// A quarter minus two visible months is the hidden month.
#[test]
fn attack_a_quarter_with_a_hidden_month() {
    let mut months = benchmark();
    months.segments.clear();
    let mut quarters = months.clone();
    quarters.first_period = first_period(PeriodUnit::Quarter);
    quarters.last_period = quarters.first_period.plus(4);
    let make = |study: &Study, counts: Vec<i128>| Release {
        selection: select(study, &counts, 0).unwrap(),
        counts,
        sources: sources(study),
        study: study.clone(),
        ..release(&benchmark(), 0..8, &[0])
    };
    let mut counts = vec![8; count_length(&months).unwrap()];
    let quarter = make(&quarters, vec![8; count_length(&quarters).unwrap()]);
    assert_eq!(refusal(&[make(&months, counts.clone())], &quarter), Ok(()));
    counts[..4].fill(1);
    assert_eq!(
        refusal(&[make(&months, counts)], &quarter),
        Err(Refusal::OtherDivision)
    );
}

/// A model with one more field loses the rows where that field is missing, and they can be of one organization.
#[test]
fn attack_a_model_with_one_more_field() {
    let small = release(&regression(vec![price()], true), 0..8, &[0]);
    let large = release(
        &regression(vec![price(), Feature::Season], true),
        0..8,
        &[0],
    );
    assert_eq!(refusal(&[small], &large), Err(Refusal::OtherDivision));
}

/// A comparison and a model with organization effects do not subtract, so a group can use both.
#[test]
fn a_model_can_follow_a_comparison() {
    let first = release(&benchmark(), 0..8, &[0]);
    let within = release(&regression(vec![price()], true), 0..8, &[0]);
    assert_eq!(refusal(std::slice::from_ref(&first), &within), Ok(()));
    let pooled = release(&regression(vec![price()], false), 0..8, &[0]);
    assert_eq!(refusal(&[first], &pooled), Err(Refusal::OtherDivision));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// No product in the second sum may have between one organization and the minimum less one.
    #[test]
    fn every_number_of_a_model_has_enough_organizations(
        sectors in prop::collection::vec(prop::collection::vec(0_usize..3, 1..4), 3..9),
        months in prop::collection::vec(0_i32..12, 9),
        effects in any::<bool>(),
    ) {
        let study = regression(vec![price(), Feature::Season, sector()], effects);
        let tables: Vec<_> = sectors
            .iter()
            .zip(&months)
            .zip(0..)
            .map(|((sectors, &hole), member)| {
                let rows = rows(member, sectors).into_iter();
                table(&study, rows.filter(|row| row.period.since(study.first_period) % 12 != hole).collect())
            })
            .collect();
        if let Ok(selection) = select_all(&study, &tables) {
            let vectors: Vec<_> = tables.iter().map(|table| values(&study, table, &selection).unwrap()).collect();
            for position in 0..vectors[0].len() {
                let inside = vectors.iter().filter(|vector| vector[position] != 0).count();
                prop_assert!(inside == 0 || inside >= 3, "position {position} has {inside}");
            }
        }
    }

    /// Every visible cell of a benchmark has enough organizations.
    #[test]
    fn every_cell_has_enough_organizations(
        sectors in prop::collection::vec(prop::collection::vec(0_usize..3, 1..4), 1..9),
    ) {
        let study = benchmark();
        let tables: Vec<_> =
            sectors.iter().zip(0..).map(|(sectors, member)| table(&study, rows(member, sectors))).collect();
        if let Ok(selection) = select_all(&study, &tables) {
            let results = outcome(&study, &selection, &value_total(&study, &tables, &selection));
            let Ok(Outcome::Benchmark(results)) = results else { panic!("a benchmark has cells") };
            for cell in results {
                let present = sectors.iter().filter(|sectors| sectors.contains(&cell.levels[0])).count();
                prop_assert!(present >= 3);
                prop_assert_eq!(usize::try_from(cell.organizations).unwrap(), present);
            }
        }
    }
}

#[test]
fn a_group_that_is_almost_the_same_is_refused_before_any_number_leaves() {
    let mut study = benchmark();
    study.rules.min_organizations = 5;
    let earlier = [release(&study, 0..12, &[0])];
    let check = |earlier: &[Release], study: &Study, members: std::ops::Range<usize>| {
        let members = members.map(|member| format!("member {member}")).collect();
        members_refusal(
            earlier.iter().map(Release::group),
            study,
            &sources(study),
            &members,
        )
    };
    assert_eq!(check(&earlier, &study, 0..12), Ok(()));
    for close in [0..11, 0..13, 1..13, 4..12, 1..17, 5..13] {
        let refused = Err(Refusal::FewMembersDiffer);
        assert_eq!(check(&earlier, &study, close), refused);
    }
    assert_eq!(check(&earlier, &study, 0..17), Ok(()));
    assert_eq!(check(&earlier, &study, 0..7), Ok(()));

    let both = [release(&study, 0..12, &[0]), release(&study, 6..18, &[0])];
    let together = check(&both, &study, 0..23);
    assert_eq!(together, Err(Refusal::Combination));
    assert_eq!(check(&both, &study, 6..18), Ok(()));
    let apart = check(&both, &study, 3..15);
    assert_eq!(apart, Err(Refusal::FewMembersDiffer));

    let mut later = study.clone();
    let length = i32::try_from(later.period_count()).unwrap();
    later.first_period = later.first_period.plus(length);
    later.last_period = later.last_period.plus(length);
    assert_eq!(check(&earlier, &later, 0..11), Ok(()));
}

/// The counts already say who has data, so a server does not need any result: one member less in the second counts is enough.
#[test]
fn a_second_total_of_counts_cannot_isolate_a_few_members() {
    let mut study = benchmark();
    study.rules.min_organizations = 5;
    let members = |range: std::ops::Range<u32>| -> BTreeSet<String> {
        range.map(|member| member.to_string()).collect()
    };
    let first = members(0..20);
    let own = sources(&study);
    let mut unknown = study.clone();
    unknown.fields[0].id = "other_name".to_owned();
    // A member that sent nothing to the first study knows only the names of its fields.
    for (earlier, sources) in [(&study, Some(&own)), (&unknown, None)] {
        let check = |range| {
            let group = EarlierGroup {
                study: earlier,
                sources,
                contributors: &first,
            };
            members_refusal([group], &study, &own, &members(range))
        };
        for safe in [0..20, 0..15, 5..25, 0..25] {
            assert_eq!(check(safe), Ok(()));
        }
        for close in [0..19, 1..21, 5..21, 1..25] {
            assert_eq!(check(close), Err(Refusal::FewMembersDiffer));
        }
    }
}

/// An administrator lowers the limit until the largest value of one member becomes missing in the second study.
#[test]
fn attack_other_limits_for_the_same_numbers() {
    let study = benchmark();
    let own = sources(&study);
    let changes: [fn(&mut guild_study::Field); 4] = [
        |field| field.max -= 1,
        |field| field.min += 1,
        |field| field.decimals += 1,
        |field| {
            field.combine = match field.combine {
                Combine::Sum => Combine::Mean,
                Combine::Mean => Combine::Sum,
            }
        },
    ];
    for change in changes {
        let mut other = study.clone();
        change(&mut other.fields[0]);
        let refused = Err(Refusal::OtherNumbers);
        assert_eq!(definition_refusal([(&study, &own)], &other, &own), refused);
        assert_eq!(sources_refusal([(&study, &own)], &other, &own), refused);
        let length = i32::try_from(other.period_count()).unwrap();
        other.first_period = other.first_period.plus(length);
        other.last_period = other.last_period.plus(length);
        assert_eq!(sources_refusal([(&study, &own)], &other, &own), Ok(()));
    }
}

/// Two counts with another minimum of rows, another row or other periods show how many rows a few members have.
#[test]
fn attack_the_same_rows_divided_by_another_definition() {
    let study = benchmark();
    let own = sources(&study);
    let mut more_rows = study.clone();
    more_rows.rules.min_rows += 1;
    let mut other_row = study.clone();
    other_row.row = if study.row == RowUnit::Record {
        RowUnit::Week
    } else {
        RowUnit::Record
    };
    for other in [more_rows, other_row] {
        assert_eq!(
            sources_refusal([(&study, &own)], &other, &own),
            Err(Refusal::OtherDivision)
        );
    }
}

/// Two groups without a common member, and then both with one member more. No member sees the three totals, but the administrator signs the three groups.
#[test]
fn attack_separate_groups_and_then_all_of_them() {
    let study = benchmark();
    let frozen = |members: std::ops::Range<u32>| FrozenStudy {
        study: &study,
        members: members.collect(),
    };
    let (first, second, all) = (frozen(0..6), frozen(6..12), frozen(0..13));
    let earlier = [first, second];
    assert_eq!(group_refusal(&earlier, &all), Err(Refusal::Combination));
    assert_eq!(group_refusal(&earlier[..1], &all), Ok(()));
    assert_eq!(group_refusal(&[frozen(0..6), all], &frozen(0..20)), Ok(()));

    // Another name of the field does not help while its label is the same.
    let all = frozen(0..13);
    let mut other = benchmark();
    other.fields[0].id = "sales".to_owned();
    let renamed = FrozenStudy {
        study: &other,
        members: all.members.clone(),
    };
    assert_eq!(group_refusal(&earlier, &renamed), Err(Refusal::Combination));
    let mut other = benchmark();
    for field in &mut other.fields {
        field.id = format!("other_{}", field.id);
        field.label = format!("Other {}", field.label);
    }
    let different = FrozenStudy {
        study: &other,
        members: all.members.clone(),
    };
    assert_eq!(group_refusal(&earlier, &different), Ok(()));
    let mut later = benchmark();
    let length = i32::try_from(later.period_count()).unwrap();
    later.first_period = later.first_period.plus(length);
    later.last_period = later.last_period.plus(length);
    let later = FrozenStudy {
        study: &later,
        members: all.members,
    };
    assert_eq!(group_refusal(&earlier, &later), Ok(()));
}
