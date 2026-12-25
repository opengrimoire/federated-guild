//! Complete studies with real programs: crashes, absent members, two attacks, and a search for private values.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::thread;
use std::time::{Duration, Instant};

use guild_compute::{
    Answers, FieldSource, Outcome, Row, SegmentSource, Sources, Table, counts, outcome, select,
    values,
};
use guild_data::rows;
use guild_member::{Snapshot, StudyState};
use guild_protocol::{Attempt, Exchange, Failure, Phase, Progress, Sum, SumId};
use guild_study::{PeriodUnit, Segment, Study};
use serde_json::Value;

use crate::federation::{DATA_FILE, Federation, Line, Result, organization};
use crate::leaks::{Secrets, contains};
use crate::{Plan, Random, Scenario};

/// The smallest group that can lose one member and still finish.
pub const SMALLEST: usize = 6;
/// The signatures and pieces that the smallest group needs.
const SMALLEST_THRESHOLD: usize = 5;
const MIN_ORGANIZATIONS: u32 = 5;
const MONTHS: i32 = 12;
/// Periods that test a model after the ones that train it.
const TEST: u32 = 3;
/// How long a study can take before a check fails.
const PATIENCE: Duration = Duration::from_secs(900);
const TICK: Duration = Duration::from_millis(200);
/// The start of the name of each column in the file of a member. It must stay on the device.
const COLUMN: &str = "venta_neta_sucursal";

/// The steps where a member disappears, with the most difficult ones first, because a small group can only lose a few.
const LOSSES: [(Sum, Exchange); 8] = [
    (Sum::Values, Exchange::Contribute),
    (Sum::Counts, Exchange::Contribute),
    (Sum::Values, Exchange::Confirm),
    (Sum::Counts, Exchange::Reveal),
    (Sum::Values, Exchange::Share),
    (Sum::Counts, Exchange::Share),
    (Sum::Values, Exchange::Reveal),
    (Sum::Counts, Exchange::Confirm),
];

/// What to run.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// The size of the group. The attacks and the late signature always use the smallest group.
    pub members: usize,
    /// The same seed gives the same data.
    pub seed: u64,
}

/// A study with the rows of each member.
struct Case {
    study: Study,
    snapshots: Vec<Snapshot>,
}

fn failed<T>(text: impl Into<String>) -> Result<T> {
    Err(text.into().into())
}

fn add(parts: &[Vec<i128>]) -> Vec<i128> {
    let length = parts.first().map_or(0, Vec::len);
    (0..length)
        .map(|position| parts.iter().map(|part| part[position]).sum())
        .collect()
}

impl Case {
    fn new(study: Study, members: usize, seed: u64) -> Result<Self> {
        let plan = Plan {
            scenario: Scenario::Shops,
            seed,
            organizations: members,
            months: u32::try_from(study.period_count())?,
            difference: 0.0,
        };
        let source = |id: &String| FieldSource {
            column: format!("{COLUMN}_{id}"),
            factor: "1".to_owned(),
            answers: Answers::new(),
        };
        let texts = |segment: &Segment| SegmentSource::Texts {
            column: format!("{COLUMN}_{}", segment.id),
            levels: segment
                .levels
                .iter()
                .map(|level| (format!("{COLUMN}_{}", level.id), Some(level.id.clone())))
                .collect(),
        };
        let fields = study.fields.iter().map(|field| &field.id);
        let segments = study.segments.iter();
        let sources = Sources {
            date: format!("{COLUMN}_date"),
            filters: BTreeMap::new(),
            answers: Answers::new(),
            fields: fields.map(|id| (id.clone(), source(id))).collect(),
            segments: segments.map(|one| (one.id.clone(), texts(one))).collect(),
        };
        let mut snapshots = Vec::new();
        for organization in plan.generate() {
            let records = organization
                .records(plan.scenario, &study)
                .map_err(|error| format!("{error:?}"))?;
            snapshots.push(Snapshot {
                sources: sources.clone(),
                rows: rows(&study, &records),
            });
        }
        Ok(Self { study, snapshots })
    }

    fn benchmark(members: usize, seed: u64) -> Result<Self> {
        let study = Scenario::Shops.benchmark(PeriodUnit::Month, MONTHS);
        Self::new(study, members, seed)
    }

    fn regression(members: usize, seed: u64) -> Result<Self> {
        let study = Scenario::Shops
            .regression(MONTHS, TEST, MIN_ORGANIZATIONS)
            .ok_or("the shops have no model")?;
        Self::new(study, members, seed)
    }

    /// Removes the parts that some member does not have. Then the absence of one member hides nothing.
    fn keep_common_parts(&mut self) {
        let parts = |snapshot: &Snapshot| -> BTreeSet<_> {
            let rows = snapshot.rows.iter();
            rows.map(|row| (row.period, row.levels.clone())).collect()
        };
        let all: Vec<_> = self.snapshots.iter().map(parts).collect();
        for snapshot in &mut self.snapshots {
            let is_common = |row: &Row| {
                let part = (row.period, row.levels.clone());
                all.iter().all(|parts| parts.contains(&part))
            };
            snapshot.rows.retain(is_common);
        }
    }

    fn table(&self, member: usize) -> Result<Table> {
        Ok(Table::new(
            &self.study,
            self.snapshots[member].rows.clone(),
        )?)
    }

    /// The numbers that each member protects in the second sum.
    fn values(&self, counted: &[usize], added: &[usize], lost: u32) -> Result<Vec<Vec<i128>>> {
        let mut parts = Vec::new();
        for &member in counted {
            parts.push(counts(&self.study, &self.table(member)?)?);
        }
        let selection = select(&self.study, &add(&parts), lost)?;
        let mut parts = Vec::new();
        for &member in added {
            parts.push(values(&self.study, &self.table(member)?, &selection)?);
        }
        Ok(parts)
    }

    /// The result that one trusted person with all the rows would calculate.
    fn plain(&self, counted: &[usize], added: &[usize], lost: u32) -> Result<Outcome> {
        let mut parts = Vec::new();
        for &member in counted {
            parts.push(counts(&self.study, &self.table(member)?)?);
        }
        let selection = select(&self.study, &add(&parts), lost)?;
        let total = add(&self.values(counted, added, lost)?);
        Ok(outcome(&self.study, &selection, &total)?)
    }
}

/// Checks that each of these members has exactly the plain result.
fn compare(group: &Federation, study: &str, members: &[usize], plain: &Outcome) -> Result<()> {
    // The programs print the same text for the same number, so both sides are read from text.
    let plain: Value = serde_json::from_str(&serde_json::to_string(plain)?)?;
    for &member in members {
        if group.result(member, study)? != plain {
            return failed(format!("member {member} has a different result"));
        }
    }
    Ok(())
}

fn without(members: &[usize], absent: &[usize]) -> Vec<usize> {
    let mut members = members.to_vec();
    members.retain(|member| !absent.contains(member));
    members
}

/// Gives the turns of a study to the members that are present, always in the same circle.
struct Turns<'a> {
    group: &'a Federation,
    study: &'a str,
    order: VecDeque<usize>,
    /// Members that work at the same time.
    parallel: usize,
    /// The members that the last sum of values counts as lost. It changes what the result shows.
    assumed_lost: u32,
}

impl<'a> Turns<'a> {
    fn new(group: &'a Federation, study: &'a str, parallel: usize) -> Self {
        Self {
            group,
            study,
            order: group.everybody().into(),
            parallel,
            assumed_lost: 0,
        }
    }

    /// Asks the server where the study is.
    fn phase(&self) -> Result<Phase> {
        let phase = self.group.phase(self.study)?;
        Ok(phase.ok_or("the server does not know the study")?)
    }

    /// Lets members work until the study is at a step or is over.
    fn until(&mut self, is_there: impl Fn(&Progress) -> bool) -> Result<Phase> {
        let start = Instant::now();
        while start.elapsed() < PATIENCE {
            let phase = self.phase()?;
            if let Phase::Frozen(progress) = &phase {
                self.assumed_lost = progress.assumed_lost;
            }
            let is_end = match &phase {
                Phase::Open { .. } => false,
                Phase::Frozen(progress) => is_there(progress),
                Phase::Done | Phase::Failed { .. } => true,
            };
            if is_end {
                return Ok(phase);
            }
            let count = self.parallel.min(self.order.len());
            let turn: Vec<usize> = self.order.iter().copied().take(count).collect();
            self.group.turn(&turn)?;
            self.order.rotate_left(count);
        }
        failed("the study does not end")
    }

    /// Lets members work until the study is at a step, and fails when it ends before.
    fn reach(&mut self, sum: SumId, exchange: Exchange) -> Result<()> {
        match self.until(|it| (it.sum, it.exchange) >= (sum, exchange))? {
            Phase::Frozen(it) if (it.sum, it.exchange) == (sum, exchange) => Ok(()),
            phase => failed(format!(
                "the study is at {phase:?} and not at {sum:?}, {exchange:?}"
            )),
        }
    }

    /// Lets everybody that is present work until the study is over and they know it.
    fn end(&mut self) -> Result<Phase> {
        let phase = self.until(|_| false)?;
        self.group.turn(&self.group.everybody())?;
        Ok(phase)
    }

    /// The same, for a study that must have a result.
    fn finish(&mut self) -> Result<()> {
        match self.end()? {
            Phase::Done => Ok(()),
            phase => failed(format!("the study ended with {phase:?}")),
        }
    }

    /// The member that has waited longest leaves and does not come back.
    fn lose_next(&mut self) -> Result<usize> {
        Ok(self.order.pop_front().ok_or("nobody is left")?)
    }

    /// Gives one turn to one member.
    fn give(&self, member: usize) -> Result<()> {
        self.group.turn(&[member])
    }
}

/// Every program runs by itself, and all of them are killed again and again.
fn crashes(settings: Settings) -> Result<String> {
    let members = settings.members;
    let case = Case::benchmark(members, settings.seed)?;
    let mut group = Federation::new("crashes", members, Line::Https)?;
    let study = group.approve(&case.study, &case.snapshots, Duration::from_secs(120))?;
    let mut random = Random::new(settings.seed, 0);
    for program in 0..members {
        group.run(program)?;
    }
    let mut steps = BTreeSet::new();
    let (mut kills, mut server_kills) = (0, 0);
    let mut down: Vec<usize> = Vec::new();
    let start = Instant::now();
    loop {
        if start.elapsed() > PATIENCE {
            return failed("the study does not end");
        }
        thread::sleep(TICK);
        for program in down.drain(..) {
            group.run(program)?;
        }
        let phase = group.phase(&study)?;
        let is_new = match phase {
            Some(Phase::Done) => break,
            Some(Phase::Failed { reason }) => {
                return failed(format!("the study failed: {reason:?}"));
            }
            Some(Phase::Frozen(it)) => steps.insert((it.sum, it.exchange)),
            _ => false,
        };
        let count = if is_new { members.div_ceil(3) } else { 1 };
        for _ in 0..count {
            let program = random.below(members);
            if !down.contains(&program) {
                group.kill(program)?;
                down.push(program);
                kills += 1;
            }
        }
        if is_new {
            group.kill_server()?;
            server_kills += 1;
            thread::sleep(TICK);
            group.start_server()?;
        }
    }
    let everybody = group.everybody();
    for &member in &everybody {
        group.run(member)?;
    }
    for &member in &everybody {
        while group.state(member, &study)? != StudyState::Done {
            if start.elapsed() > PATIENCE {
                return failed(format!("member {member} does not get the result"));
            }
            thread::sleep(TICK);
        }
    }
    compare(
        &group,
        &study,
        &everybody,
        &case.plain(&everybody, &everybody, 0)?,
    )?;
    Ok(format!(
        "{members} members, {kills} kills of members, {server_kills} kills of the server in {} different steps",
        steps.len()
    ))
}

/// How many members can disappear before a group of this size cannot finish.
fn affordable(members: usize) -> usize {
    let threshold = members - members.div_ceil(3) + 1;
    members - threshold.max(MIN_ORGANIZATIONS as usize)
}

/// One member disappears at each step, and all come back after the end.
fn absences(settings: Settings) -> Result<String> {
    let members = settings.members;
    let case = Case::regression(members, settings.seed)?;
    let group = Federation::new("absences", members, Line::Https)?;
    let exchange = Duration::from_secs(10 + members as u64 / 2);
    let study = group.approve(&case.study, &case.snapshots, exchange)?;
    let mut turns = Turns::new(&group, &study, if members > 12 { 4 } else { 1 });

    let mut losses = LOSSES[..affordable(members).min(LOSSES.len())].to_vec();
    losses.sort_unstable();
    let (mut not_counted, mut not_added) = (Vec::new(), Vec::new());
    for &(sum, exchange) in &losses {
        turns.reach(SumId::new(sum, Attempt::First), exchange)?;
        let member = turns.lose_next()?;
        if (sum, exchange) <= (Sum::Counts, Exchange::Contribute) {
            not_counted.push(member);
        }
        if (sum, exchange) <= (Sum::Values, Exchange::Contribute) {
            not_added.push(member);
        }
    }
    turns.finish()?;
    let everybody = group.everybody();
    let plain = case.plain(
        &without(&everybody, &not_counted),
        &without(&everybody, &not_added),
        turns.assumed_lost,
    )?;
    compare(&group, &study, &everybody, &plain)?;
    Ok(format!(
        "{members} members, {} of them disappeared at different steps",
        losses.len()
    ))
}

/// Exactly enough members sign, one of them disappears, and a member that is late finishes the sum.
fn late_signature(settings: Settings) -> Result<String> {
    let case = Case::benchmark(SMALLEST, settings.seed)?;
    let group = Federation::new("late", SMALLEST, Line::Https)?;
    let study = group.approve(&case.study, &case.snapshots, Duration::from_secs(60))?;
    let mut turns = Turns::new(&group, &study, 1);
    let sum = SumId::new(Sum::Values, Attempt::First);
    turns.reach(sum, Exchange::Confirm)?;

    let gone = turns.lose_next()?;
    turns.give(gone)?;
    let late = turns.lose_next()?;
    let signers: Vec<usize> = turns.order.iter().copied().collect();
    for _ in 0..2 {
        for &member in &signers {
            turns.give(member)?;
        }
    }
    let is_waiting = |phase: &Phase| matches!(phase, Phase::Frozen(it) if (it.sum, it.exchange) == (sum, Exchange::Reveal));
    let phase = turns.phase()?;
    if signers.len() + 1 != SMALLEST_THRESHOLD || !is_waiting(&phase) {
        return failed(format!("the sum does not wait for one more: {phase:?}"));
    }
    turns.order.push_back(late);
    turns.finish()?;
    let everybody = group.everybody();
    compare(
        &group,
        &study,
        &everybody,
        &case.plain(&everybody, &everybody, 0)?,
    )?;
    Ok(format!("{SMALLEST} members"))
}

/// The server goes back to an old copy after the signatures, and says that the sum failed.
fn false_failure(settings: Settings, is_one_absent: bool) -> Result<String> {
    let mut case = Case::benchmark(SMALLEST, settings.seed)?;
    case.keep_common_parts();
    let name = if is_one_absent { "attack" } else { "rollback" };
    let mut group = Federation::new(name, SMALLEST, Line::Https)?;
    let study = group.approve(&case.study, &case.snapshots, Duration::from_secs(15))?;
    let first = SumId::new(Sum::Values, Attempt::First);
    let mut turns = Turns::new(&group, &study, 1);
    turns.reach(first, Exchange::Confirm)?;
    let order = turns.order;

    group.kill_server()?;
    group.save_server()?;
    group.start_server()?;
    // Everybody signs. From here on, each member knows that the total can be public.
    for &member in &order {
        group.turn(&[member])?;
    }
    group.kill_server()?;
    group.roll_back_server()?;
    group.start_server()?;

    let mut turns = Turns {
        group: &group,
        study: &study,
        order: VecDeque::new(),
        parallel: 1,
        assumed_lost: 0,
    };
    turns.reach(SumId::new(Sum::Values, Attempt::Second), Exchange::Share)?;
    turns.order = order;
    let everybody = group.everybody();
    if !is_one_absent {
        turns.finish()?;
        let plain = case.plain(&everybody, &everybody, 0)?;
        compare(&group, &study, &everybody, &plain)?;
        return Ok("the same members give the same total again".to_owned());
    }
    turns.lose_next()?;
    let phase = turns.end()?;
    let refused = Phase::Failed {
        reason: Failure::Refused,
    };
    if phase != refused {
        return failed(format!("the attack ended with {phase:?}"));
    }
    for member in everybody {
        if group.result(member, &study).is_ok() {
            return failed(format!("member {member} has a result"));
        }
    }
    Ok("a second total without one member is refused".to_owned())
}

/// Whether a result shows this part.
fn shows(outcome: &Outcome, period: guild_study::Period, levels: &[usize]) -> bool {
    match outcome {
        Outcome::Benchmark(cells) => cells
            .iter()
            .any(|cell| cell.period == period && cell.levels == levels && cell.all_rows.is_some()),
        Outcome::Regression(_) => false,
    }
}

/// A part of the result has just enough organizations in the counts, and one of them disappears before the values.
fn small_part(settings: Settings) -> Result<String> {
    let mut case = Case::benchmark(SMALLEST, settings.seed)?;
    let has = |snapshot: &Snapshot, period, levels: &[usize]| {
        let is_same = |row: &Row| row.period == period && row.levels == levels;
        snapshot.rows.iter().any(is_same)
    };
    let part = case.snapshots[0].rows.iter().find_map(|row| {
        let owners = case
            .snapshots
            .iter()
            .filter(|it| has(it, row.period, &row.levels));
        (owners.count() >= MIN_ORGANIZATIONS as usize).then(|| (row.period, row.levels.clone()))
    });
    let (period, levels) = part.ok_or("no part has enough organizations")?;
    if case.snapshots.iter().all(|it| has(it, period, &levels)) {
        let last = case.snapshots.len() - 1;
        case.snapshots[last]
            .rows
            .retain(|row| row.period != period || row.levels != levels);
    }

    let group = Federation::new("small", SMALLEST, Line::Https)?;
    let study = group.approve(&case.study, &case.snapshots, Duration::from_secs(15))?;
    let mut turns = Turns::new(&group, &study, 1);
    turns.reach(SumId::new(Sum::Values, Attempt::First), Exchange::Share)?;
    turns.order.retain(|&member| member != 0);
    turns.finish()?;

    let everybody = group.everybody();
    let others = without(&everybody, &[0]);
    let plain = case.plain(&everybody, &others, 1)?;
    let is_visible_before = shows(&case.plain(&everybody, &everybody, 0)?, period, &levels);
    if !is_visible_before || shows(&plain, period, &levels) {
        return failed("the case does not have the part that it needs");
    }
    compare(&group, &study, &everybody, &plain)?;
    Ok("the part is hidden, and the rest has a result".to_owned())
}

/// Searches private values in everything that the server receives, sends and stores.
fn leaks(settings: Settings) -> Result<String> {
    let case = Case::benchmark(settings.members, settings.seed)?;
    let mut group = Federation::new("leaks", settings.members, Line::Recorded)?;
    let study = group.approve(&case.study, &case.snapshots, Duration::from_secs(120))?;
    Turns::new(&group, &study, 4).finish()?;
    let everybody = group.everybody();
    let plain = case.plain(&everybody, &everybody, 0)?;
    compare(&group, &study, &everybody, &plain)?;
    group.kill_server()?;

    let mut secrets = Secrets::default();
    secrets.add_word(COLUMN);
    secrets.add_word(DATA_FILE);
    let rows = case.snapshots.iter().flat_map(|snapshot| &snapshot.rows);
    for value in rows.flat_map(|row| row.values.iter().flatten()) {
        secrets.add_number(i128::from(*value));
    }
    let parts = case.values(&everybody, &everybody, 0)?;
    for &sum in parts.iter().flatten() {
        secrets.add_number(sum);
    }
    // The search must find what is there, or an empty result says nothing.
    let mut control = Secrets::default();
    let first = case.snapshots[0].rows.iter().flat_map(|row| &row.values);
    first
        .flatten()
        .for_each(|&value| control.add_number(i128::from(value)));
    let own = std::fs::read(group.folder().join(format!("data/{DATA_FILE}-0.json")))?;
    // Without protection, a member would send its numbers like this.
    let plain_message: Vec<u8> = parts[0].iter().flat_map(|sum| sum.to_le_bytes()).collect();
    if secrets.find(&plain_message).is_none() {
        return failed("the search does not find a message without protection");
    }
    if control.numbers() == 0 || control.find(&own).is_none() || !contains(&own, COLUMN.as_bytes())
    {
        return failed("the search does not find the values in the file of a member");
    }

    let mut size = 0;
    let mut public = [case.study.title.clone(), organization(0)].map(|text| (text, false));
    // The database of a member is encrypted, and its log must not have values either.
    let mut folders = vec![
        group.folder().join("traffic"),
        group.folder().join("server"),
    ];
    folders.extend(everybody.iter().map(|&member| group.home(member)));
    for folder in folders {
        let (found, bytes) = secrets.search(&folder)?;
        size += bytes;
        if let Some((path, secret)) = found.first() {
            return failed(format!("{} has {secret}", path.display()));
        }
        for file in std::fs::read_dir(&folder)? {
            let bytes = std::fs::read(file?.path())?;
            for (text, is_found) in &mut public {
                *is_found |= folder.ends_with("traffic") && contains(&bytes, text.as_bytes());
            }
        }
    }
    if public.iter().any(|(_, is_found)| !is_found) {
        return failed("the copy of the traffic does not have the public texts");
    }
    Ok(format!(
        "{} members, {} private numbers searched in {} KB of traffic, databases and logs",
        settings.members,
        secrets.numbers(),
        size / 1024
    ))
}

type Check = fn(Settings) -> Result<String>;

/// Every check with its name.
const CHECKS: [(&str, Check); 7] = [
    ("crashes", crashes),
    ("absences", absences),
    ("late-signature", late_signature),
    ("rollback", |settings| false_failure(settings, false)),
    ("false-failure", |settings| false_failure(settings, true)),
    ("small-part", small_part),
    ("leaks", leaks),
];

/// Runs all the checks, or only one of them, and prints a line for each one.
///
/// # Errors
///
/// Fails at the first check that does not pass.
pub fn run(settings: Settings, only: Option<&str>) -> Result<()> {
    if settings.members < SMALLEST {
        return failed(format!("a group needs {SMALLEST} or more members here"));
    }
    let mut count = 0;
    for (name, check) in CHECKS {
        if only.is_some_and(|only| only != name) {
            continue;
        }
        let start = Instant::now();
        let detail = check(settings).map_err(|error| format!("{name}: {error}"))?;
        println!(
            "{name}: passed in {:.1} s. {detail}",
            start.elapsed().as_secs_f64()
        );
        count += 1;
    }
    if count == 0 {
        let names: Vec<&str> = CHECKS.iter().map(|(name, _)| *name).collect();
        return failed(format!("the checks are {}", names.join(", ")));
    }
    Ok(())
}
