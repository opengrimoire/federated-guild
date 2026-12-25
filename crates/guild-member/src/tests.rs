use std::collections::{BTreeMap, HashMap};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use guild_compute::{
    Answers, ComputeError, FieldSource, Outcome, Refusal, Row, Sources, Table, counts, outcome,
    select, values,
};
use guild_protocol::{
    Approval, Documents, Failure, GroupId, ProposalId, ServerError, Verified, hex, limits,
};
use guild_secagg::system_random;
use guild_server::config::{Config, Creation, Limits};
use guild_server::listener::{Listener, Peer};
use guild_server::{Service, http};
use guild_study::{Analysis, Feature, Penalty, Regression, Study, Term, Transform};

use crate::{
    Clock, Error, Membership, Method, Network, Pace, Report, Request, Response, Runtime, Snapshot,
    Stop, StudyState, Transport, TransportError, VaultKey,
};

mod copies;
mod exposures;

const START: i64 = 1_790_000_000;
const HOUR: i64 = 60 * 60;
const SECONDS: u32 = 60;
const CODE: &str = "a code for the tests";
const SOURCE: &str = "a column of a member";

/// A folder that disappears after the test.
pub(crate) struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        let mut bytes = [0; 16];
        rand_core::Rng::fill_bytes(&mut system_random(), &mut bytes);
        let name = hex::encode(bytes);
        // A folder in memory, because the programs of a test wait for the disk thousands of times.
        let memory = PathBuf::from("/dev/shm");
        let parent = if memory.is_dir() {
            memory
        } else {
            std::env::temp_dir()
        };
        let path = parent.join(format!("guild-member-{name}"));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

type Change = Box<dyn Fn(&Request, &mut Response) + Send + Sync>;

/// How the network of a test behaves.
#[derive(Default)]
struct Faults {
    /// Cuts each different request before the server gets it the first time, and before its answer arrives the second time.
    cuts: AtomicBool,
    seen: Mutex<HashMap<Vec<u8>, u32>>,
    /// Changes an answer, as a server that lies.
    change: Mutex<Option<Change>>,
}

struct Line {
    network: Network,
    faults: Arc<Faults>,
}

impl Transport for Line {
    async fn send(&self, request: Request) -> Result<Response, TransportError> {
        // A login has a new number each time, so its content does not count.
        let is_login = request.url.path().ends_with("/login");
        let content = if is_login { &[] } else { &*request.body };
        let method = format!("{:?} {} ", request.method, request.url);
        let request_key = [method.as_bytes(), content].concat();
        let time = {
            let mut seen = self.faults.seen.lock().unwrap();
            let times = seen.entry(request_key).or_default();
            *times += 1;
            *times
        };
        let cuts = self.faults.cuts.load(Ordering::Relaxed);
        if cuts && time == 1 {
            return Err(TransportError::Unreachable);
        }
        let mut response = self.network.send(request.clone()).await?;
        if cuts && time == 2 {
            return Err(TransportError::Unreachable);
        }
        if let Some(change) = &*self.faults.change.lock().unwrap() {
            change(&request, &mut response);
        }
        Ok(response)
    }
}

/// A member with its files, which a test can restart.
struct Shop {
    runtime: Runtime<Line>,
    folder: Folder,
    key: VaultKey,
    faults: Arc<Faults>,
    clock: Clock,
}

impl Shop {
    async fn new(clock: Clock) -> Self {
        let folder = Folder::new();
        let key = VaultKey::random(&mut system_random());
        let faults = Arc::new(Faults::default());
        let runtime = Self::open(&folder, &key, &faults, &clock).await;
        Self {
            runtime,
            folder,
            key,
            faults,
            clock,
        }
    }

    async fn open(
        folder: &Folder,
        key: &VaultKey,
        faults: &Arc<Faults>,
        clock: &Clock,
    ) -> Runtime<Line> {
        let line = Line {
            network: Network::new(None).unwrap(),
            faults: Arc::clone(faults),
        };
        Runtime::open(&folder.0.join("member.db"), key, line, Arc::clone(clock))
            .await
            .unwrap()
    }

    /// Ends the program and starts it again.
    async fn restart(&mut self) {
        self.runtime.close().await;
        self.runtime = Self::open(&self.folder, &self.key, &self.faults, &self.clock).await;
    }

    /// One poll. After a cut the program starts again from its file.
    async fn poll(&mut self) -> Report {
        let report = self.runtime.poll().await.unwrap();
        for trouble in &report.troubles {
            let is_cut = matches!(trouble.error, Error::Transport(TransportError::Unreachable));
            assert!(
                is_cut && self.faults.cuts.load(Ordering::Relaxed),
                "{trouble:?}"
            );
        }
        if !report.troubles.is_empty() {
            self.restart().await;
        }
        report
    }

    async fn state(&self, study: &ProposalId) -> Option<StudyState> {
        let studies = self.runtime.studies().await.unwrap();
        studies
            .into_iter()
            .find(|view| &view.id == study)
            .and_then(|view| view.state)
    }

    fn disk(&self) -> Vec<u8> {
        std::fs::read_dir(&self.folder.0)
            .unwrap()
            .flat_map(|file| std::fs::read(file.unwrap().path()).unwrap())
            .collect()
    }

    /// Tries until the network lets it pass.
    async fn join(&mut self, invitation: &str) -> GroupId {
        loop {
            match self.runtime.join(invitation).await {
                Ok(group) => return group,
                Err(Error::Transport(_)) => self.restart().await,
                Err(error) => panic!("{error}"),
            }
        }
    }
}

/// A real server on this computer, with members that each have their own files.
struct World {
    address: String,
    time: Arc<AtomicI64>,
    service: Arc<Service>,
    shops: Vec<Shop>,
    group: GroupId,
    _folder: Folder,
}

impl World {
    /// The first shop is also the administrator.
    async fn new(size: usize, cuts: bool) -> Self {
        let folder = Folder::new();
        let time = Arc::new(AtomicI64::new(START));
        let clock: Clock = {
            let time = Arc::clone(&time);
            Arc::new(move || time.load(Ordering::Relaxed))
        };
        // The members sign the address, so it must be known before the server starts. The socket stays open, because another test could take its port.
        let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let listen: SocketAddr = socket.local_addr().unwrap();
        let address = format!("http://{listen}");
        let config = Config {
            listen,
            address: address.parse().unwrap(),
            database: folder.0.join("server.db"),
            creation: Creation::Code(CODE.to_owned()),
            behind_proxy: false,
            tls: None,
            limits: Limits {
                burst: 1_000_000,
                ..Limits::default()
            },
        };
        let service = Arc::new(Service::new(&config, Arc::clone(&clock)).await.unwrap());
        let listener = Listener::start(socket, &config, |error| panic!("{error}")).unwrap();
        let app = http::router(Arc::clone(&service), &config)
            .into_make_service_with_connect_info::<Peer>();
        tokio::spawn(async move { axum::serve(listener, app).await });
        let worker = Arc::clone(&service);
        tokio::spawn(async move { worker.run(|error| panic!("{error}")).await });

        let mut shops = Vec::new();
        for _ in 0..size {
            shops.push(Shop::new(Arc::clone(&clock)).await);
        }
        let group = shops[0]
            .runtime
            .create_group(
                &address,
                "Shops of the market",
                Some(CODE.to_owned()),
                Some("Shop 0"),
            )
            .await
            .unwrap();
        for shop in &shops {
            shop.faults.cuts.store(cuts, Ordering::Relaxed);
        }
        let mut world = Self {
            address,
            time,
            service,
            shops,
            group,
            _folder: folder,
        };
        for number in 1..size {
            let name = format!("Shop {number}");
            let invitation = world.shops[0]
                .runtime
                .invite(&group, &name)
                .await
                .unwrap()
                .to_string();
            // A cut invitation reaches the server with the next poll.
            for _ in 0..6 {
                world.shops[0].poll().await;
            }
            assert_eq!(world.shops[number].join(&invitation).await, group);
        }
        for _ in 0..200 {
            world.round().await;
            if world.everybody_is_in().await {
                return world;
            }
        }
        panic!("the group is not complete");
    }

    async fn everybody_is_in(&self) -> bool {
        for shop in &self.shops {
            let groups = shop.runtime.groups().await.unwrap();
            let is_in = groups.iter().any(|group| {
                group.membership == Membership::Member && group.members.len() == self.shops.len()
            });
            if !is_in {
                return false;
            }
        }
        true
    }

    async fn round(&mut self) {
        for shop in &mut self.shops {
            shop.poll().await;
        }
    }

    /// Polls some members until each one has a state that fits.
    async fn until(
        &mut self,
        shops: &[usize],
        study: &ProposalId,
        fits: impl Fn(Option<StudyState>) -> bool,
    ) {
        for _ in 0..600 {
            let mut all = true;
            for &number in shops {
                self.shops[number].poll().await;
                all &= fits(self.shops[number].state(study).await);
            }
            if all {
                return;
            }
        }
        let mut states = Vec::new();
        for &number in shops {
            states.push(self.shops[number].state(study).await);
        }
        panic!("the study stays at {states:?}");
    }

    async fn propose(&mut self, study: Study) -> ProposalId {
        let end = self.time.load(Ordering::Relaxed) + HOUR;
        self.shops[0]
            .runtime
            .propose(&self.group, study, end, SECONDS)
            .await
            .unwrap()
    }

    /// Proposes a study and approves it in some shops.
    async fn approved(&mut self, study: Study, shops: &[usize]) -> ProposalId {
        let proposal = self.propose(study).await;
        let everybody: Vec<usize> = (0..self.shops.len()).collect();
        self.until(&everybody, &proposal, |state| state.is_some())
            .await;
        for &number in shops {
            self.shops[number]
                .runtime
                .approve(&proposal, &snapshot(number))
                .await
                .unwrap();
        }
        proposal
    }

    /// Some members go on alone. Each exchange that waits for the others ends with its time.
    async fn go_on_with(&mut self, present: &[usize]) {
        for _ in 0..4 {
            for _ in 0..8 {
                for &number in present {
                    self.shops[number].poll().await;
                }
            }
            self.wait(i64::from(SECONDS)).await;
        }
    }

    /// Whether this member has the total of the counts of a study.
    async fn knows_counts(&self, number: usize, study: &ProposalId) -> bool {
        let store = &self.shops[number].runtime.store;
        let mut db = store.read().await.unwrap();
        crate::store::counts(&mut db, study)
            .await
            .unwrap()
            .is_some()
    }

    async fn wait(&self, seconds: i64) {
        self.time.fetch_add(seconds, Ordering::Relaxed);
        self.service.work().await.unwrap();
    }
}

fn study() -> Study {
    let text = include_str!("../../guild-protocol/src/tests/study.json");
    let text = text.replace(
        r#"[{ "kind": "organizations" }]"#,
        r#"[{ "kind": "organizations" }, { "kind": "rows" }]"#,
    );
    serde_json::from_str(&text).unwrap()
}

fn sources(column: &str) -> Sources {
    let source = FieldSource {
        column: column.to_owned(),
        factor: "1".to_owned(),
        answers: Answers::new(),
    };
    Sources {
        fields: BTreeMap::from([("income".to_owned(), source)]),
        ..Sources::default()
    }
}

/// The rows of a shop. Shop 0 has no data in the first month.
fn snapshot(number: usize) -> Snapshot {
    let study = study();
    let rows = (0..study.period_count())
        .filter(|&month| number != 0 || month > 0)
        .map(|month| Row {
            period: study.cell_at(month).unwrap().0,
            levels: Vec::new(),
            values: vec![Some(1000 * (number as i64 + 1) + 7 * month as i64)],
        })
        .collect();
    Snapshot {
        sources: sources(SOURCE),
        rows,
    }
}

/// The result that a trusted person with all rows would calculate.
fn expected(shops: &[usize]) -> Outcome {
    let study = study();
    let tables: Vec<Table> = shops
        .iter()
        .map(|&number| Table::new(&study, snapshot(number).rows).unwrap())
        .collect();
    total(&study, &tables)
}

fn total(study: &Study, tables: &[Table]) -> Outcome {
    let add = |parts: Vec<Vec<i128>>| -> Vec<i128> {
        (0..parts[0].len())
            .map(|position| parts.iter().map(|part| part[position]).sum())
            .collect()
    };
    let total = add(tables
        .iter()
        .map(|table| counts(study, table).unwrap())
        .collect());
    let selection = select(study, &total, 0).unwrap();
    let total = add(tables
        .iter()
        .map(|table| values(study, table, &selection).unwrap())
        .collect());
    outcome(study, &selection, &total).unwrap()
}

fn done(state: Option<StudyState>) -> bool {
    state == Some(StudyState::Done)
}

fn contains(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_study_survives_a_cut_and_a_restart_at_every_request() {
    let everybody = [0, 1, 2, 3, 4];
    let mut world = World::new(5, true).await;
    let proposal = world.approved(study(), &everybody).await;
    world.until(&everybody, &proposal, done).await;
    for shop in &world.shops {
        let result = shop.runtime.result(&proposal).await.unwrap().unwrap();
        assert_eq!(result.group, expected(&everybody));
        assert!(result.own.is_some());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_study_goes_on_without_a_member_that_disappears() {
    let everybody = [0, 1, 2, 3, 4, 5, 6, 7];
    let present = [0, 1, 2, 3, 4, 5, 6];
    let mut world = World::new(8, false).await;
    let proposal = world.approved(study(), &everybody).await;
    // Shop 7 does not answer any more.
    world.go_on_with(&present).await;
    for number in present {
        let shop = &world.shops[number];
        assert_eq!(shop.state(&proposal).await, Some(StudyState::Done));
        let result = shop.runtime.result(&proposal).await.unwrap().unwrap();
        assert_eq!(result.group, expected(&present));
    }
    // It comes back while the others have not deleted the total, and gets the same result.
    world
        .until(&[7], &proposal, |state| {
            state.is_some_and(StudyState::is_over)
        })
        .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_study_cannot_isolate_the_member_that_is_missing() {
    let everybody = [0, 1, 2, 3, 4, 5, 6, 7];
    let mut world = World::new(8, false).await;
    let first = world.approved(study(), &everybody).await;
    world.until(&everybody, &first, done).await;

    // One member changes its answer to the same question: the difference would be its change.
    let mut changed = study();
    changed.title = "A third title".to_owned();
    let changed = world.approved(changed, &[]).await;
    let mut other_unit = snapshot(1);
    let source = other_unit.sources.fields.get_mut("income").unwrap();
    source.factor = "1000".to_owned();
    let approval = world.shops[1].runtime.approve(&changed, &other_unit).await;
    assert!(matches!(
        approval,
        Err(Error::ChangedSources(Refusal::OtherNumbers))
    ));

    // An administrator that takes part has the same history, so it does not start a group with one member fewer.
    let mut unsafe_start = study();
    unsafe_start.title = "A fourth title".to_owned();
    let unsafe_start = world.approved(unsafe_start, &everybody[..7]).await;
    assert!(matches!(
        world.shops[0].runtime.start(&unsafe_start).await,
        Err(Error::UnsafeGroup(Refusal::FewMembersDiffer))
    ));

    // The same rows without the administrator: the difference of both totals would be its rows, and only the others can see it.
    let mut again = study();
    again.title = "Another title".to_owned();
    let second = world.approved(again, &everybody[1..]).await;
    world.shops[0].runtime.start(&second).await.unwrap();
    let refused = |state| {
        matches!(
            state,
            Some(StudyState::Failed {
                reason: Failure::Refused
            })
        )
    };
    let mut stopped = false;
    for _ in 0..15 {
        for number in 0..8 {
            world.shops[number].poll().await;
            let state = world.shops[number].state(&second).await;
            stopped |= matches!(
                state,
                Some(StudyState::Stopped {
                    reason: Stop::FewMembersDiffer
                })
            );
            assert!(!done(state));
        }
    }
    assert!(stopped);
    for number in 1..8 {
        assert!(refused(world.shops[number].state(&second).await));
        let runtime = &world.shops[number].runtime;
        assert!(runtime.result(&second).await.unwrap().is_none());
        // The members stopped at the start, so not even a count left.
        assert!(runtime.disclosure(&second).await.unwrap().is_none());
    }
}

/// The difference between two counts of the same question says in which parts one member has data. The server can cut the connection of a member after the start, so a check of the complete group is not enough.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attack_a_member_that_is_missing_only_in_the_second_counts() {
    let everybody = [0, 1, 2, 3, 4, 5, 6, 7];
    let present = &everybody[..7];
    let mut world = World::new(8, false).await;
    let first = world.approved(study(), &everybody).await;
    world.until(&everybody, &first, done).await;

    let mut again = study();
    again.title = "Another title".to_owned();
    let second = world.approved(again, &everybody).await;
    world
        .until(&everybody, &second, |state| {
            state == Some(StudyState::Running)
        })
        .await;
    world.go_on_with(present).await;
    for &number in present {
        let state = world.shops[number].state(&second).await;
        assert!(
            matches!(state, Some(StudyState::Failed { .. })),
            "{state:?}"
        );
        assert!(!world.knows_counts(number, &second).await);
    }
}

/// A study that ends after its counts leaves no result, and its counts say the same about the members.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attack_counts_of_a_study_without_a_result() {
    let everybody = [0, 1, 2, 3, 4, 5, 6, 7];
    let mut world = World::new(8, false).await;
    let first = world.approved(study(), &everybody).await;
    while !world.knows_counts(0, &first).await {
        world.shops[0].poll().await;
        for number in 1..8 {
            if !world.knows_counts(number, &first).await {
                world.shops[number].poll().await;
            }
        }
    }
    for number in 1..5 {
        world.shops[number].runtime.stop(&first).await.unwrap();
    }
    let failed = |state| matches!(state, Some(StudyState::Failed { .. }));
    world.until(&everybody, &first, failed).await;
    assert!(
        world.shops[0]
            .runtime
            .result(&first)
            .await
            .unwrap()
            .is_none()
    );

    let mut again = study();
    again.title = "Another title".to_owned();
    let second = world.approved(again, &everybody[..7]).await;
    assert!(matches!(
        world.shops[0].runtime.start(&second).await,
        Err(Error::UnsafeGroup(Refusal::FewMembersDiffer))
    ));

    // The counts with another limit would show who has values between both limits.
    let mut limits = study();
    limits.title = "A third title".to_owned();
    limits.fields[0].max -= 1;
    let limits = world.approved(limits, &[]).await;
    let runtime = &world.shops[1].runtime;
    assert!(matches!(
        runtime.approve(&limits, &snapshot(1)).await,
        Err(Error::ChangedSources(Refusal::OtherNumbers))
    ));
    // A person can still repair a wrong connection after a study without a result.
    let mut repaired = study();
    repaired.title = "A fourth title".to_owned();
    let repaired = world.approved(repaired, &[]).await;
    let mut other_unit = snapshot(1);
    let source = other_unit.sources.fields.get_mut("income").unwrap();
    source.factor = "1000".to_owned();
    let runtime = &world.shops[1].runtime;
    runtime.approve(&repaired, &other_unit).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_says_that_it_works_and_nothing_else() {
    let world = World::new(1, false).await;
    let request = Request {
        method: Method::Get,
        url: format!("{}/v1/health", world.address).parse().unwrap(),
        token: None,
        body: Vec::new(),
        limit: 0,
    };
    let answer = Network::new(None).unwrap().send(request).await.unwrap();
    assert_eq!((answer.status, answer.body.len()), (204, 0));
}

/// Both approvals happen before the first result, so the approval cannot see the difference. A refusal at the signature is also too late, because the others can open the total.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_studies_at_the_same_time_cannot_get_two_answers() {
    let mut world = World::new(8, false).await;
    let mut content = study();
    content.title = "Another title".to_owned();
    let proposals = [
        world.approved(study(), &[]).await,
        world.approved(content, &[]).await,
    ];
    for number in 0..8 {
        for (place, proposal) in proposals.iter().enumerate() {
            let mut rows = snapshot(number);
            if number == 1 && place == 1 {
                let source = rows.sources.fields.get_mut("income").unwrap();
                source.factor = "1000".to_owned();
            }
            let runtime = &world.shops[number].runtime;
            runtime.approve(proposal, &rows).await.unwrap();
        }
    }
    let stopped = Some(StudyState::Stopped {
        reason: Stop::OtherNumbers,
    });
    let mut stops = [false; 2];
    let mut results = [false; 2];
    for _ in 0..30 {
        world.round().await;
        for (place, proposal) in proposals.iter().enumerate() {
            stops[place] |= world.shops[1].state(proposal).await == stopped;
            results[place] |= done(world.shops[0].state(proposal).await);
        }
    }
    // One study has the numbers of this member, and the other one ends without a result.
    assert!(stops[0] != stops[1], "{stops:?}");
    assert_eq!(results, stops.map(|stopped| !stopped));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_person_can_decline_and_stop() {
    let mut world = World::new(8, false).await;
    let proposal = world.approved(study(), &[0, 1, 2, 3, 4, 5, 6]).await;
    world.shops[7].runtime.decline(&proposal).await.unwrap();
    world.shops[6].runtime.stop(&proposal).await.unwrap();
    // A member that stopped cannot approve again.
    let again = world.shops[6]
        .runtime
        .approve(&proposal, &snapshot(6))
        .await;
    assert!(matches!(again, Err(Error::NotNow)));
    world.shops[0].runtime.start(&proposal).await.unwrap();
    world
        .until(&[0, 1, 2, 3, 4, 5, 6], &proposal, |state| {
            state.is_some_and(StudyState::is_over)
        })
        .await;
    for number in 0..6 {
        let result = world.shops[number].runtime.result(&proposal).await.unwrap();
        assert_eq!(result.unwrap().group, expected(&[0, 1, 2, 3, 4, 5]));
    }
    world.shops[7].poll().await;
    assert_eq!(
        world.shops[7].state(&proposal).await,
        Some(StudyState::LeftOut)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_file_of_a_member_shows_no_secret() {
    let everybody = [0, 1, 2, 3, 4];
    let mut world = World::new(5, false).await;
    let proposal = world.approved(study(), &everybody).await;
    let look = |world: &World| {
        let disk = world.shops[1].disk();
        // The control: something that is not a secret is there.
        assert!(contains(&disk, b"Shops of the market"));
        assert!(!contains(&disk, SOURCE.as_bytes()));
        assert!(!contains(&disk, b"\"values\":"));
        assert!(!contains(
            &disk,
            world.shops[1].runtime.key_bytes().as_slice()
        ));
    };
    look(&world);
    world.until(&everybody, &proposal, done).await;
    look(&world);
    let stranger = VaultKey::random(&mut system_random());
    let line = Line {
        network: Network::new(None).unwrap(),
        faults: Arc::default(),
    };
    let path = world.shops[1].folder.0.join("member.db");
    let clock = Arc::clone(&world.shops[1].clock);
    let opened = Runtime::open(&path, &stranger, line, clock).await;
    assert!(matches!(opened, Err(Error::WrongKey)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_cannot_give_another_administrator_or_list() {
    let world = World::new(2, false).await;
    let other = world.shops[1]
        .runtime
        .create_group(&world.address, "Other shops", Some(CODE.to_owned()), None)
        .await
        .unwrap();
    let network = Network::new(None).unwrap();
    let url = format!("{}/v1/groups/{other}/charter", world.address);
    let charter = network
        .send(Request {
            method: Method::Get,
            url: url.parse().unwrap(),
            token: None,
            body: Vec::new(),
            limit: 4096,
        })
        .await
        .unwrap()
        .body;

    let invitation = world.shops[0]
        .runtime
        .invite(&world.group, "New shop")
        .await
        .unwrap();
    let guest = Shop::new(Arc::clone(&world.shops[0].clock)).await;
    *guest.faults.change.lock().unwrap() = Some(Box::new(move |request, response| {
        if request.url.path().ends_with("/charter") {
            response.body.clone_from(&charter);
        }
    }));
    let joined = guest.runtime.join(&invitation).await;
    assert!(matches!(joined, Err(Error::Contradiction(_))));
    assert!(guest.runtime.groups().await.unwrap().is_empty());

    // Without the lie, the same invitation works, and works only once.
    *guest.faults.change.lock().unwrap() = None;
    guest.runtime.join(&invitation).await.unwrap();
    let second = Shop::new(Arc::clone(&world.shops[0].clock)).await;
    let joined = second.runtime.join(&invitation).await;
    assert!(matches!(joined, Err(Error::Server(ServerError::Conflict))));
    assert!(second.runtime.groups().await.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_approval_needs_rows_that_fit_and_different_sources() {
    let mut world = World::new(5, false).await;
    let proposal = world.approved(study(), &[]).await;
    let runtime = &world.shops[1].runtime;
    let mut no_source = snapshot(1);
    no_source.sources.fields.clear();
    let refused = runtime.approve(&proposal, &no_source).await;
    assert!(matches!(refused, Err(Error::Sources)));
    let mut too_large = snapshot(1);
    too_large.rows[0].values = vec![Some(i64::MAX)];
    let refused = runtime.approve(&proposal, &too_large).await;
    assert!(matches!(refused, Err(Error::Table(_))));
    assert_eq!(
        world.shops[1].state(&proposal).await,
        Some(StudyState::Proposed)
    );
    let start = world.shops[0].runtime.start(&proposal).await;
    assert!(matches!(
        start,
        Err(Error::TooFew {
            found: 0,
            required: 5
        })
    ));
    assert_eq!(world.shops[1].poll().await.pace, Pace::Idle);

    world.shops[0].runtime.withdraw(&proposal).await.unwrap();
    let withdrawn = Some(StudyState::Failed {
        reason: Failure::Withdrawn,
    });
    world
        .until(&[0, 1, 2, 3, 4], &proposal, |state| state == withdrawn)
        .await;
}

#[tokio::test]
async fn nobody_approves_numbers_that_the_program_cannot_show() {
    let mut model = study();
    model.last_period = model.first_period.plus(12);
    model.analysis = Analysis::Regression(Regression {
        target: Term {
            field: "income".to_owned(),
            transform: Transform::None,
        },
        features: vec![Feature::Season],
        organization_effects: false,
        penalty: Penalty::None,
        test_periods: 1,
    });
    let mut world = World::new(5, false).await;
    let proposal = world.approved(model, &[]).await;
    let shop = &world.shops[1];
    let refused = shop.runtime.approve(&proposal, &snapshot(1)).await;
    assert!(matches!(
        refused,
        Err(Error::Compute(ComputeError::NotShown))
    ));
    assert_eq!(shop.state(&proposal).await, Some(StudyState::Proposed));
}

/// The server hides approvals, so that two separate groups and then everybody answer the same question. The difference of the three totals would be the rows of one member.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_that_hides_approvals_cannot_isolate_a_member() {
    let everybody: Vec<usize> = (0..11).collect();
    let mut world = World::new(11, false).await;
    let identities: Vec<_> = world
        .shops
        .iter()
        .map(|shop| shop.runtime.identity())
        .collect();
    let show = |world: &World, shops: &[usize]| {
        let shown: Vec<_> = shops.iter().map(|&number| identities[number]).collect();
        *world.shops[0].faults.change.lock().unwrap() = Some(Box::new(move |request, response| {
            if request.method == Method::Get && request.url.path().ends_with("/approvals") {
                let mut all: Documents = serde_json::from_slice(&response.body).unwrap();
                all.documents.retain(|approval| {
                    let approval = Verified::<Approval>::open(approval).unwrap();
                    shown.contains(&approval.member)
                });
                response.body = serde_json::to_vec(&all).unwrap();
            }
        }));
    };
    for (title, shops) in [("First", &everybody[..5]), ("Second", &everybody[5..10])] {
        show(&world, shops);
        let mut content = study();
        content.title = title.to_owned();
        let proposal = world.approved(content, &everybody).await;
        world
            .until(&everybody, &proposal, |state| {
                state.is_some_and(StudyState::is_over)
            })
            .await;
        for &number in shops {
            let result = world.shops[number].runtime.result(&proposal).await.unwrap();
            assert_eq!(result.unwrap().group, expected(shops));
        }
    }

    show(&world, &everybody);
    let mut content = study();
    content.title = "Third".to_owned();
    let proposal = world.approved(content, &everybody).await;
    for _ in 0..5 {
        for shop in &world.shops {
            let report = shop.runtime.poll().await.unwrap();
            for trouble in report.troubles {
                assert!(matches!(
                    trouble.error,
                    Error::UnsafeGroup(Refusal::Combination)
                ));
            }
        }
    }
    let start = world.shops[0].runtime.start(&proposal).await;
    assert!(matches!(start, Err(Error::UnsafeGroup(_))));
    for shop in &world.shops {
        assert_eq!(shop.state(&proposal).await, Some(StudyState::Approved));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rows_and_secrets_disappear_when_the_server_never_answers_again() {
    let everybody = [0, 1, 2, 3, 4];
    let world = {
        let mut world = World::new(5, false).await;
        world.approved(study(), &everybody).await;
        world
    };
    let shop = &world.shops[1];
    *shop.faults.change.lock().unwrap() = Some(Box::new(|_, response| {
        response.status = 500;
        response.body.clear();
    }));
    let days = |days: i64| {
        world.time.fetch_add(days * 24 * HOUR, Ordering::Relaxed);
    };
    let state = async || {
        let _ = shop.runtime.poll().await.unwrap();
        shop.runtime.studies().await.unwrap()[0].state
    };
    days(59);
    assert_eq!(state().await, Some(StudyState::Approved));
    days(2);
    assert_eq!(state().await, Some(StudyState::Expired));
}

/// Changes an answer to a fault of the server, as when the answer is lost after the server did the work.
fn lose(response: &mut Response) {
    response.status = 503;
    response.body.clear();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_organization_gets_in_although_the_answer_to_its_request_was_lost() {
    let world = World::new(2, false).await;
    let administrator = &world.shops[0].runtime;
    let invitation = administrator.invite(&world.group, "Guest").await.unwrap();
    let guest = Shop::new(Arc::clone(&world.shops[0].clock)).await;
    *guest.faults.change.lock().unwrap() = Some(Box::new(|request, response| {
        if request.url.path().ends_with("/join") {
            lose(response);
        }
    }));
    guest.runtime.join(&invitation).await.unwrap();
    *guest.faults.change.lock().unwrap() = None;
    // The administrator accepts the answer, and the server forgets the invitation.
    administrator.poll().await.unwrap();
    let again = guest.runtime.join(&invitation).await;
    assert!(matches!(again, Err(Error::Server(ServerError::NotFound))));

    let report = guest.runtime.poll().await.unwrap();
    assert!(report.troubles.is_empty(), "{:?}", report.troubles);
    let groups = guest.runtime.groups().await.unwrap();
    assert_eq!(groups[0].membership, Membership::Member);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_group_stays_when_the_answer_of_the_server_was_lost() {
    let world = World::new(1, false).await;
    let shop = Shop::new(Arc::clone(&world.shops[0].clock)).await;
    let is_lost = AtomicBool::new(false);
    *shop.faults.change.lock().unwrap() = Some(Box::new(move |request, response| {
        if request.url.path().ends_with("/groups") && !is_lost.swap(true, Ordering::Relaxed) {
            lose(response);
        }
    }));
    let code = Some(CODE.to_owned());
    let created = shop
        .runtime
        .create_group(&world.address, "Second group", code, Some("Shop"))
        .await
        .unwrap();
    assert_eq!(shop.runtime.groups().await.unwrap()[0].id, created);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_leaves_after_a_person_stops_in_the_middle_of_an_exchange() {
    for moment in ["/delivery", "/contributors"] {
        let mut world = World::new(6, false).await;
        let everybody = [0, 1, 2, 3, 4, 5];
        let proposal = world.approved(study(), &everybody).await;
        let shop = &world.shops[5];
        let person = Shop::open(&shop.folder, &shop.key, &shop.faults, &shop.clock).await;
        let stopped = Arc::new(AtomicBool::new(false));
        let late = Arc::new(Mutex::new(Vec::new()));
        *shop.faults.change.lock().unwrap() = Some(Box::new({
            let (stopped, late) = (Arc::clone(&stopped), Arc::clone(&late));
            move |request, _| {
                let path = request.url.path();
                if stopped.load(Ordering::Relaxed) {
                    if request.method != Method::Get {
                        late.lock().unwrap().push(path.to_owned());
                    }
                } else if path.ends_with(moment) {
                    // The person decides while the program waits for this answer.
                    tokio::task::block_in_place(|| {
                        tokio::runtime::Handle::current().block_on(person.stop(&proposal))
                    })
                    .unwrap();
                    stopped.store(true, Ordering::Relaxed);
                }
            }
        }));
        world
            .until(&everybody, &proposal, |state| {
                state.is_some_and(StudyState::is_over)
            })
            .await;
        assert!(stopped.load(Ordering::Relaxed), "{moment}");
        // Who stopped can still read the total of the others.
        let result = world.shops[5].runtime.result(&proposal).await.unwrap();
        assert_eq!(result.unwrap().group, expected(&everybody[..5]), "{moment}");
        let late = late.lock().unwrap();
        assert!(
            late.iter().all(|path| {
                ["/refusal", "/finished", "/login"]
                    .iter()
                    .any(|end| path.ends_with(end))
            }),
            "{moment}: {late:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_group_has_no_more_invitations_than_places() {
    let world = World::new(2, false).await;
    let runtime = &world.shops[0].runtime;
    for number in 2..limits::MEMBERS {
        let name = format!("Guest {number}");
        runtime.invite(&world.group, &name).await.unwrap();
    }
    let invited = runtime.invite(&world.group, "One more").await;
    assert!(matches!(invited, Err(Error::FullGroup)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_address_cannot_take_every_place_for_groups() {
    let world = World::new(1, false).await;
    let network = Network::new(None).unwrap();
    let mut statuses = Vec::new();
    for _ in 0..Limits::default().groups_per_address {
        let answer = network
            .send(Request {
                method: Method::Post,
                url: format!("{}/v1/groups", world.address).parse().unwrap(),
                token: None,
                body: br#"{"code":"wrong","charter":""}"#.to_vec(),
                limit: 4096,
            })
            .await
            .unwrap();
        statuses.push(answer.status);
    }
    // The group of the test was the first one.
    assert_eq!(statuses.pop(), Some(429));
    assert!(statuses.iter().all(|status| *status == 403), "{statuses:?}");
}
