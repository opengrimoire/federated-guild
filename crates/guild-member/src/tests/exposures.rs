//! What the others can still find out about one organization. The app says each of these facts before an approval, so each one is true here.

use guild_compute::{CellResult, Spread};

use super::*;

/// The averages have fractions, and the numbers of the sample are whole.
const NEAR: f64 = 0.0001;
/// The study has two decimals, and the results are in whole units.
const UNIT: f64 = 100.0;

fn cells(result: &crate::StudyResult) -> &[CellResult] {
    let Outcome::Benchmark(cells) = &result.group else {
        panic!("the study is a comparison");
    };
    cells
}

async fn result(shop: &Shop, proposal: &ProposalId) -> crate::StudyResult {
    shop.runtime.result(proposal).await.unwrap().unwrap()
}

/// The numbers of the last shop in each cell, from the result and the numbers of all the other shops.
async fn numbers_of_the_last(world: &World, proposal: &ProposalId) -> Vec<(u64, f64)> {
    let (_, others) = world.shops.split_last().unwrap();
    let total = result(&others[0], proposal).await;
    let mut known = Vec::new();
    for shop in others {
        let own = result(shop, proposal).await.own.unwrap();
        let Outcome::Benchmark(own) = own else {
            panic!("the study is a comparison");
        };
        known.extend(own);
    }
    cells(&total)
        .iter()
        .map(|cell| {
            let own = known.iter().filter(|own| own.period == cell.period);
            let sum = |cell: &CellResult| cell.all_rows.unwrap().mean * cell.rows as f64;
            let rows: u64 = own.clone().map(|own| own.rows).sum();
            (cell.rows - rows, sum(cell) - own.map(sum).sum::<f64>())
        })
        .collect()
}

/// The numbers that the last shop really has, for the cells of the result.
fn real_numbers(number: usize) -> Vec<(u64, f64)> {
    let rows = snapshot(number).rows;
    rows.iter()
        .map(|row| (1, row.values[0].unwrap() as f64 / UNIT))
        .collect()
}

fn assert_near(found: &[(u64, f64)], real: &[(u64, f64)]) {
    assert_eq!(found.len(), real.len());
    for (found, real) in found.iter().zip(real) {
        assert_eq!(found.0, real.0);
        assert!((found.1 - real.1).abs() < NEAR, "{found:?} {real:?}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn all_the_others_together_can_calculate_the_numbers_of_one_member() {
    let everybody = [0, 1, 2, 3, 4, 5];
    let mut world = World::new(6, false).await;
    let proposal = world.approved(study(), &everybody).await;
    world.until(&everybody, &proposal, done).await;
    assert_near(
        &numbers_of_the_last(&world, &proposal).await,
        &real_numbers(5),
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn invented_organizations_can_leave_a_real_one_alone() {
    // One person has every shop except the last one. The program cannot know it, but the last one can read the names.
    let everybody = [0, 1, 2, 3, 4, 5];
    let mut world = World::new(6, false).await;
    let proposal = world.propose(study()).await;
    world
        .until(&everybody, &proposal, |state| state.is_some())
        .await;
    let studies = world.shops[5].runtime.studies().await.unwrap();
    let mut asked = studies[0].asked.clone().unwrap();
    asked.sort();
    let names: Vec<String> = everybody
        .iter()
        .map(|number| format!("Shop {number}"))
        .collect();
    assert_eq!(asked, names);
    for number in everybody {
        let runtime = &world.shops[number].runtime;
        runtime.approve(&proposal, &snapshot(number)).await.unwrap();
    }
    world.until(&everybody, &proposal, done).await;
    assert_near(
        &numbers_of_the_last(&world, &proposal).await,
        &real_numbers(5),
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_group_sees_who_takes_part_and_how_much_data_each_cell_has() {
    let everybody = [0, 1, 2, 3, 4, 5];
    let mut world = World::new(6, false).await;
    let proposal = world.approved(study(), &everybody).await;
    world.until(&everybody, &proposal, done).await;

    let studies = world.shops[1].runtime.studies().await.unwrap();
    let names = studies[0].participants.clone().unwrap();
    assert_eq!(names.len(), everybody.len());
    assert!(names.contains(&"Shop 0".to_owned()));

    // Five of six have data in the first month. When these five say it to each other, they know that shop 0 has none.
    let result = result(&world.shops[1], &proposal).await;
    let counts: Vec<_> = cells(&result)
        .iter()
        .map(|cell| (cell.organizations, cell.rows))
        .collect();
    assert_eq!(counts, [(5, 5), (6, 6), (6, 6), (6, 6), (6, 6), (6, 6)]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_member_that_disappears_between_both_sums_shows_where_it_has_data() {
    let everybody = [0, 1, 2, 3, 4, 5, 6, 7];
    let present = &everybody[1..];
    let mut world = World::new(8, false).await;
    let proposal = world.approved(study(), &everybody).await;
    while !world.knows_counts(0, &proposal).await {
        world.round().await;
    }
    for &number in present {
        while !world.knows_counts(number, &proposal).await {
            world.shops[number].poll().await;
        }
    }
    // Shop 0 has no data in the first month, and its connection ends here.
    world.go_on_with(present).await;
    let result = result(&world.shops[1], &proposal).await;
    let mut db = world.shops[1].runtime.store.read().await.unwrap();
    let counts = crate::store::counts(&mut db, &proposal)
        .await
        .unwrap()
        .unwrap();
    let missing: Vec<i128> = cells(&result)
        .iter()
        .zip(counts.total)
        .map(|(cell, before)| before - i128::from(cell.organizations))
        .collect();
    assert_eq!(missing, [0, 1, 1, 1, 1, 1]);
}

#[test]
fn the_average_of_all_rows_describes_a_very_large_member() {
    let mut study = study();
    study.rules.max_rows = 1000;
    let table = |rows: usize, value: i64| {
        let row = Row {
            period: study.first_period,
            levels: Vec::new(),
            values: vec![Some(value)],
        };
        Table::new(&study, vec![row; rows]).unwrap()
    };
    let large = 90_000;
    let own = large as f64 / UNIT;
    let tables = [
        table(900, large),
        table(5, 10_000),
        table(5, 20_000),
        table(5, 30_000),
        table(5, 40_000),
    ];
    let Outcome::Benchmark(cells) = total(&study, &tables) else {
        panic!("the study is a comparison");
    };
    let far = |spread: Option<Spread>| (spread.unwrap().mean - own).abs() / own;
    assert!(far(cells[0].all_rows) < 0.02);
    assert!(far(cells[0].by_organization) > 0.5);
}
