use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use guild_compute::{Row, Table, counts, select, values};
use guild_protocol::{
    Approval, Charter, Exchange, Failure, FrozenGroup, GroupId, Invitation, Login, Member,
    MemberList, Message, NewGroup, Phase, Proposal, ProposalId, Roster, ServerError, Sum, SumId,
    Verified, hex,
};
use guild_secagg::{
    Basis, Confirmations, Contribution, Delivery, Identity, Members, Opening, Prepared, Session,
    SigningKey, Waiting, system_random,
};
use guild_study::Study;

use crate::config::{Config, Creation, Limits};
use crate::logins::Caller;
use crate::{Error, Service};

const START: i64 = 1_750_000_000;
const DAY: i64 = 24 * 60 * 60;
const SECONDS: u32 = 60;
const CODE: &str = "a code for the tests";
const ALL: [SumId; 4] = SumId::ALL;
const ADDRESS: &str = "https://guild.example";

/// A database file that disappears after the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let name = hex::encode(guild_random());
        let path = std::env::temp_dir().join(format!("guild-server-{name}"));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn guild_random() -> [u8; 16] {
    use rand_core::Rng;
    let mut bytes = [0; 16];
    system_random().fill_bytes(&mut bytes);
    bytes
}

fn key(number: u8) -> SigningKey {
    SigningKey::from_bytes(&[number; 32])
}

const ADMINISTRATOR: u8 = 200;

fn study() -> Study {
    let text = include_str!("../../guild-protocol/src/tests/study.json");
    serde_json::from_str(text).unwrap()
}

struct Server {
    service: Service,
    time: Arc<AtomicI64>,
    folder: Folder,
    limits: Limits,
}

impl Server {
    async fn new(limits: Limits) -> Self {
        let folder = Folder::new();
        let time = Arc::new(AtomicI64::new(START));
        let service = Self::open(&folder, &time, limits).await;
        Self {
            service,
            time,
            folder,
            limits,
        }
    }

    async fn open(folder: &Folder, time: &Arc<AtomicI64>, limits: Limits) -> Service {
        let config = Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            address: ADDRESS.parse().unwrap(),
            database: folder.0.join("server.db"),
            creation: Creation::Code(CODE.to_owned()),
            behind_proxy: false,
            tls: None,
            limits,
        };
        let time = Arc::clone(time);
        Service::new(&config, Arc::new(move || time.load(Ordering::Relaxed)))
            .await
            .unwrap()
    }

    /// Ends the program and starts it again.
    async fn restart(&mut self) {
        self.service.close().await;
        self.service = Self::open(&self.folder, &self.time, self.limits).await;
    }

    async fn wait(&self, seconds: i64) {
        self.time.fetch_add(seconds, Ordering::Relaxed);
        self.service.work().await.unwrap();
    }

    fn disk(&self) -> Vec<u8> {
        std::fs::read_dir(&self.folder.0)
            .unwrap()
            .flat_map(|file| std::fs::read(file.unwrap().path()).unwrap())
            .collect()
    }

    /// Creates a group with members `1..=size`.
    async fn group(&self, size: u8) -> Group {
        let administrator = key(ADMINISTRATOR);
        let charter = Charter::new("Shops".to_owned(), &administrator, &mut system_random());
        let charter = Verified::sign(charter, &administrator).unwrap();
        let new = NewGroup {
            code: Some(CODE.to_owned()),
            charter: charter.bytes().to_vec(),
        };
        self.service.create_group(&new).await.unwrap();
        let members = (1..=size)
            .map(|number| Member {
                identity: Identity::from(&key(number)),
                name: format!("Shop {number}"),
            })
            .collect::<Vec<_>>();
        let mut members = members;
        members.sort_by_key(|member| member.identity);
        let list = MemberList {
            group: charter.id(),
            version: 1,
            members,
        };
        let list = Verified::sign(list, &administrator).unwrap();
        let group = Group {
            id: charter.id(),
            charter,
            list,
        };
        self.service
            .add_list(&group.administrator(), group.list.bytes())
            .await
            .unwrap();
        group
    }

    /// Adds a study that every member of a group approves, and starts it.
    async fn start(&self, group: &Group, mut study: Study) -> Running {
        study.title = hex::encode(guild_random());
        let administrator = group.administrator();
        let proposal = group.proposal(study);
        self.service
            .propose(&administrator, proposal.bytes())
            .await
            .unwrap();
        let mut seats = Vec::new();
        let mut approvals = Vec::new();
        for member in &group.list.members {
            let number = (1..=100).find(|number| Identity::from(&key(*number)) == member.identity);
            let key = key(number.unwrap());
            let (approval, prepared) = approve(proposal.id(), &key);
            let seat = Seat {
                caller: group.caller(&key),
                key,
                prepared,
            };
            self.service
                .approve(&seat.caller, &proposal.id(), approval.bytes())
                .await
                .unwrap();
            seats.push(seat);
            approvals.push(approval);
        }
        let roster = Roster::new(proposal.id(), &approvals);
        let roster = Verified::sign(roster, &key(ADMINISTRATOR)).unwrap();
        self.service
            .start(&administrator, &proposal.id(), roster.bytes())
            .await
            .unwrap();
        let id = proposal.id();
        let frozen =
            FrozenGroup::new(&group.charter, &group.list, proposal, &roster, approvals).unwrap();
        Running { id, frozen, seats }
    }

    async fn phase(&self, caller: &Caller, study: &ProposalId) -> Phase {
        let status = self.service.status(caller).await.unwrap();
        let found = status.studies.iter().find(|found| found.proposal == *study);
        found.unwrap().state
    }

    /// Sends the messages of one attempt. Each number says how many members take part in an exchange.
    async fn attempt(
        &self,
        running: &mut Running,
        sum: SumId,
        session: &Session,
        present: [usize; 4],
        values: &[Vec<i128>],
    ) {
        let [sharing, contributing, confirming, revealing] = present;
        let id = running.id;
        let service = &self.service;
        let mut shared = Vec::new();
        for seat in &mut running.seats[..sharing] {
            let prepared = seat.prepared.remove(&sum).unwrap();
            let (state, shares) = prepared
                .share(&seat.key, session, &mut system_random())
                .unwrap();
            service
                .receive(&seat.caller, &id, sum, Message::Shares, shares.to_bytes())
                .await
                .unwrap();
            shared.push(state);
        }
        self.next(sharing == running.seats.len()).await;
        let mut contributed = Vec::new();
        let seats = &running.seats;
        for ((seat, state), values) in seats.iter().zip(shared).zip(values).take(contributing) {
            let delivery = service.delivery(&seat.caller, &id, sum).await.unwrap();
            let delivery = Delivery::from_bytes(session, &delivery).unwrap();
            let (state, contribution) = state
                .contribute(&seat.key, session, &delivery, values)
                .unwrap();
            let contribution = contribution.to_bytes();
            service
                .receive(&seat.caller, &id, sum, Message::Contribution, contribution)
                .await
                .unwrap();
            contributed.push(state);
        }
        self.next(contributing == sharing).await;
        let mut confirmed = Vec::new();
        for (seat, state) in seats.iter().zip(contributed).take(confirming) {
            let list = service.contributors(&seat.caller, &id, sum).await.unwrap();
            let list = Members::from_bytes(&list, session.size()).unwrap();
            assert_eq!(list.len(), contributing);
            let (state, confirmation) = state.confirm(&seat.key, session, list).unwrap();
            let confirmation = confirmation.to_bytes().to_vec();
            service
                .receive(&seat.caller, &id, sum, Message::Confirmation, confirmation)
                .await
                .unwrap();
            confirmed.push(state);
        }
        self.service.work().await.unwrap();
        for (seat, state) in seats.iter().zip(confirmed).take(revealing) {
            let signatures = service.confirmations(&seat.caller, &id, sum).await.unwrap();
            let signatures = Confirmations::from_bytes(session, &signatures).unwrap();
            let (_, reveal) = state.reveal(session, &signatures).unwrap();
            let reveal = reveal.to_bytes().to_vec();
            service
                .receive(&seat.caller, &id, sum, Message::Reveal, reveal)
                .await
                .unwrap();
        }
        self.service.work().await.unwrap();
    }

    async fn next(&self, everybody: bool) {
        self.wait(if everybody { 0 } else { i64::from(SECONDS) })
            .await;
    }

    /// Checks a total like a member does.
    async fn total(
        &self,
        running: &Running,
        sum: SumId,
        session: &Session,
        member: usize,
    ) -> (Vec<i128>, Basis) {
        let caller = &running.seats[member].caller;
        let service = &self.service;
        let opening = service.opening(caller, &running.id, sum).await.unwrap();
        let opening = Opening::from_bytes(session, &opening).unwrap();
        let mut check = Waiting::without_signature(session)
            .check(session, &opening)
            .unwrap();
        for position in opening.contributors().iter() {
            let bytes = service
                .contribution(caller, &running.id, sum, position)
                .await
                .unwrap();
            let contribution = Contribution::from_bytes(session, &bytes).unwrap();
            check.add(position, &contribution).unwrap();
        }
        let total = check.finish().unwrap();
        (total.values().to_vec(), total.basis())
    }
}

struct Group {
    id: GroupId,
    charter: Verified<Charter>,
    list: Verified<MemberList>,
}

impl Group {
    fn caller(&self, key: &SigningKey) -> Caller {
        Caller {
            group: self.id,
            identity: key.into(),
            administrator: false,
        }
    }

    fn administrator(&self) -> Caller {
        Caller {
            administrator: true,
            ..self.caller(&key(ADMINISTRATOR))
        }
    }

    fn proposal(&self, study: Study) -> Verified<Proposal> {
        let proposal = Proposal {
            group: self.id,
            members: self.list.id(),
            study,
            approval_end: START + 30 * DAY,
            exchange_seconds: SECONDS,
        };
        Verified::sign(proposal, &key(ADMINISTRATOR)).unwrap()
    }
}

fn approve(
    proposal: ProposalId,
    key: &SigningKey,
) -> (Verified<Approval>, BTreeMap<SumId, Prepared>) {
    let mut prepared = BTreeMap::new();
    let mut keys = Vec::new();
    for sum in ALL {
        let (state, public) = Prepared::new(key, sum.context(&proposal), &mut system_random());
        prepared.insert(sum, state);
        keys.push(public);
    }
    let approval = Approval {
        proposal,
        member: key.into(),
        keys,
    };
    (Verified::sign(approval, key).unwrap(), prepared)
}

struct Seat {
    key: SigningKey,
    caller: Caller,
    prepared: BTreeMap<SumId, Prepared>,
}

struct Running {
    id: ProposalId,
    frozen: FrozenGroup,
    seats: Vec<Seat>,
}

impl Running {
    /// Each member has one row for each month, except in the first month, where only some members have one.
    fn tables(&self, in_first_month: usize) -> Vec<Table> {
        let study = &self.frozen.proposal().study;
        (0..self.seats.len())
            .map(|member| {
                let first = i32::from(member >= in_first_month);
                let rows = (first..6).map(|month| Row {
                    period: study.first_period.plus(month),
                    levels: Vec::new(),
                    values: vec![Some(100 * (member as i64 + 1) + i64::from(month))],
                });
                Table::new(study, rows.collect()).unwrap()
            })
            .collect()
    }

    fn counts(&self, tables: &[Table]) -> Vec<Vec<i128>> {
        let study = &self.frozen.proposal().study;
        let of = |table| counts(study, table).unwrap();
        tables.iter().map(of).collect()
    }
}

fn add<'a>(numbers: impl IntoIterator<Item = &'a Vec<i128>>) -> Vec<i128> {
    let mut numbers = numbers.into_iter();
    let first = numbers.next().unwrap().clone();
    numbers.fold(first, |mut total, numbers| {
        for (total, number) in total.iter_mut().zip(numbers) {
            *total += number;
        }
        total
    })
}

fn answer<T: std::fmt::Debug>(result: Result<T, Error>) -> ServerError {
    result.unwrap_err().answer()
}

const COUNTS: SumId = ALL[0];
const COUNTS_AGAIN: SumId = ALL[1];
const VALUES: SumId = ALL[2];
const VALUES_AGAIN: SumId = ALL[3];

#[tokio::test]
async fn a_study_gives_the_totals_and_forgets_the_contributions() {
    let mut server = Server::new(Limits::default()).await;
    let group = server.group(6).await;
    let mut running = server.start(&group, study()).await;
    let tables = running.tables(6);
    let own = running.counts(&tables);
    let session = running.frozen.counts_session(COUNTS.attempt).unwrap();
    server
        .attempt(&mut running, COUNTS, &session, [6; 4], &own)
        .await;
    let (total, basis) = server.total(&running, COUNTS, &session, 0).await;
    assert_eq!(total, add(&own));

    server.restart().await;
    let study = running.frozen.proposal().study.clone();
    let selection = select(&study, &total, 0).unwrap();
    let session = running
        .frozen
        .values_session(VALUES.attempt, basis, &selection)
        .unwrap();
    let own: Vec<_> = tables
        .iter()
        .map(|table| values(&study, table, &selection).unwrap())
        .collect();
    server
        .attempt(&mut running, VALUES, &session, [6; 4], &own)
        .await;
    let (total, _) = server.total(&running, VALUES, &session, 5).await;
    assert_eq!(total, add(&own));

    let caller = running.seats[0].caller;
    assert_eq!(server.phase(&caller, &running.id).await, Phase::Done);
    let protected = server
        .service
        .contribution(&caller, &running.id, VALUES, 0)
        .await
        .unwrap();
    let sample = &protected[64..128];
    let on_disk = |server: &Server| server.disk().windows(64).any(|part| part == sample);
    assert!(on_disk(&server), "the search finds what is there");
    for seat in &running.seats {
        let finished = server.service.finish(&seat.caller, &running.id).await;
        finished.unwrap();
    }
    server.service.work().await.unwrap();
    assert!(!on_disk(&server), "deleted content leaves the disk");
    let gone = server.service.opening(&caller, &running.id, VALUES).await;
    assert_eq!(answer(gone), ServerError::NotNow);
}

#[tokio::test]
async fn members_can_leave_at_each_exchange() {
    let server = Server::new(Limits::default()).await;
    let group = server.group(9).await;
    let mut running = server.start(&group, study()).await;
    let tables = running.tables(9);
    let own = running.counts(&tables);
    let session = running.frozen.counts_session(COUNTS.attempt).unwrap();
    assert_eq!(session.threshold(), 7);
    server
        .attempt(&mut running, COUNTS, &session, [9, 8, 7, 7], &own)
        .await;
    let (total, _) = server.total(&running, COUNTS, &session, 8).await;
    assert_eq!(total, add(&own[..8]));
}

#[tokio::test]
async fn attack_a_small_part_after_a_member_leaves() {
    let server = Server::new(Limits::default()).await;
    let group = server.group(7).await;
    let mut running = server.start(&group, study()).await;
    // Exactly the minimum of organizations has a row in the first month.
    let tables = running.tables(5);
    let own = running.counts(&tables);
    let session = running.frozen.counts_session(COUNTS.attempt).unwrap();
    server
        .attempt(&mut running, COUNTS, &session, [7; 4], &own)
        .await;
    let (total, basis) = server.total(&running, COUNTS, &session, 0).await;
    let study = running.frozen.proposal().study.clone();
    let everything = select(&study, &total, 0).unwrap();
    let without_first_month = select(&study, &total, 1).unwrap();
    assert_ne!(everything, without_first_month);

    let session = running
        .frozen
        .values_session(VALUES.attempt, basis, &everything)
        .unwrap();
    let own: Vec<_> = tables
        .iter()
        .map(|table| values(&study, table, &everything).unwrap())
        .collect();
    server
        .attempt(&mut running, VALUES, &session, [7, 6, 0, 0], &own)
        .await;
    let caller = running.seats[0].caller;
    let Phase::Frozen(progress) = server.phase(&caller, &running.id).await else {
        panic!("the study continues");
    };
    assert_eq!(progress.sum, VALUES_AGAIN);
    assert_eq!(progress.assumed_lost, 1);
    assert_eq!(progress.exchange, Exchange::Share);

    let session = running
        .frozen
        .values_session(VALUES_AGAIN.attempt, basis, &without_first_month)
        .unwrap();
    let own: Vec<_> = tables
        .iter()
        .map(|table| values(&study, table, &without_first_month).unwrap())
        .collect();
    server
        .attempt(&mut running, VALUES_AGAIN, &session, [6; 4], &own)
        .await;
    assert_eq!(server.phase(&caller, &running.id).await, Phase::Done);
    let (total, _) = server.total(&running, VALUES_AGAIN, &session, 6).await;
    assert_eq!(total, add(&own[..6]));
}

#[tokio::test]
async fn two_failed_attempts_end_a_study() {
    let server = Server::new(Limits::default()).await;
    let group = server.group(6).await;
    let running = server.start(&group, study()).await;
    let caller = running.seats[0].caller;
    server.wait(i64::from(SECONDS)).await;
    let Phase::Frozen(progress) = server.phase(&caller, &running.id).await else {
        panic!("the study continues");
    };
    assert_eq!(progress.sum, COUNTS_AGAIN);
    server.wait(i64::from(SECONDS)).await;
    let failed = Phase::Failed {
        reason: Failure::TooFewMembers,
    };
    assert_eq!(server.phase(&caller, &running.id).await, failed);
}

#[tokio::test]
async fn attack_wrong_messages() {
    let server = Server::new(Limits::default()).await;
    let group = server.group(6).await;
    let mut running = server.start(&group, study()).await;
    let id = running.id;
    let session = running.frozen.counts_session(COUNTS.attempt).unwrap();
    let service = &server.service;
    let seat = &mut running.seats[0];
    let prepared = seat.prepared.remove(&COUNTS).unwrap();
    let (_, shares) = prepared
        .share(&seat.key, &session, &mut system_random())
        .unwrap();
    let shares = shares.to_bytes();
    let send = |sum, kind, body: &[u8]| {
        service.receive(&running.seats[0].caller, &id, sum, kind, body.to_vec())
    };
    let short = send(COUNTS, Message::Shares, &shares[1..]).await;
    assert_eq!(answer(short), ServerError::Invalid);
    let early = send(COUNTS, Message::Contribution, &[]).await;
    assert_eq!(answer(early), ServerError::NotNow);
    let other_sum = send(VALUES, Message::Shares, &shares).await;
    assert_eq!(answer(other_sum), ServerError::NotNow);
    send(COUNTS, Message::Shares, &shares).await.unwrap();
    send(COUNTS, Message::Shares, &shares).await.unwrap();
    let mut other = shares.clone();
    other[0] ^= 1;
    let second = send(COUNTS, Message::Shares, &other).await;
    assert_eq!(answer(second), ServerError::Conflict);
    let refusal = send(COUNTS, Message::Refusal, b"because").await;
    assert_eq!(answer(refusal), ServerError::Invalid);

    let stranger = group.caller(&key(150));
    let hidden = service
        .receive(&stranger, &id, COUNTS, Message::Shares, shares.clone())
        .await;
    assert_eq!(answer(hidden), ServerError::NotFound);
    let mut other_group = running.seats[1].caller;
    other_group.group = GroupId([0; 32]);
    let hidden = service
        .receive(&other_group, &id, COUNTS, Message::Shares, shares)
        .await;
    assert_eq!(answer(hidden), ServerError::NotFound);
    let early = service.delivery(&running.seats[0].caller, &id, COUNTS);
    assert_eq!(answer(early.await), ServerError::NotNow);
}

#[tokio::test]
async fn enough_refusals_end_a_study() {
    let server = Server::new(Limits::default()).await;
    let group = server.group(6).await;
    let running = server.start(&group, study()).await;
    for sum in [COUNTS, COUNTS_AGAIN] {
        for seat in &running.seats[..2] {
            server
                .service
                .receive(&seat.caller, &running.id, sum, Message::Refusal, Vec::new())
                .await
                .unwrap();
        }
        server.service.work().await.unwrap();
    }
    let failed = Phase::Failed {
        reason: Failure::Refused,
    };
    let caller = &running.seats[5].caller;
    assert_eq!(server.phase(caller, &running.id).await, failed);
}

#[tokio::test]
async fn a_study_without_a_start_ends() {
    let server = Server::new(Limits::default()).await;
    let group = server.group(6).await;
    let administrator = group.administrator();
    let proposal = group.proposal(study());
    let member = key(1);
    server
        .service
        .propose(&administrator, proposal.bytes())
        .await
        .unwrap();
    let (approval, _) = approve(proposal.id(), &member);
    let caller = group.caller(&member);
    let id = proposal.id();
    let approve = || server.service.approve(&caller, &id, approval.bytes());
    approve().await.unwrap();
    approve().await.unwrap();
    let phase = server.phase(&caller, &proposal.id()).await;
    assert_eq!(phase, Phase::Open { approvals: 1 });
    server.wait(30 * DAY).await;
    let failed = Phase::Failed {
        reason: Failure::TooFewApprovals,
    };
    assert_eq!(server.phase(&caller, &proposal.id()).await, failed);
}

#[tokio::test]
async fn only_the_administrator_manages() {
    let server = Server::new(Limits::default()).await;
    let group = server.group(6).await;
    let service = &server.service;
    let member = group.caller(&key(1));
    let proposal = group.proposal(study());
    let forbidden = ServerError::Forbidden;
    assert_eq!(
        answer(service.propose(&member, proposal.bytes()).await),
        forbidden
    );
    assert_eq!(
        answer(service.add_list(&member, group.list.bytes()).await),
        forbidden
    );
    assert_eq!(answer(service.requests(&member).await), forbidden);
    // A member that says it is the administrator has no signature for it.
    let liar = Caller {
        administrator: true,
        ..member
    };
    assert_eq!(
        answer(service.propose(&liar, proposal.bytes()).await),
        ServerError::Invalid
    );
    let mut old = group.list.clone().into_content();
    old.members.pop();
    let old = Verified::sign(old, &key(ADMINISTRATOR)).unwrap();
    let again = service.add_list(&group.administrator(), old.bytes()).await;
    assert_eq!(answer(again), ServerError::Conflict);
}

#[tokio::test]
async fn a_server_that_came_back_from_an_old_copy_takes_the_newest_list() {
    let server = Server::new(Limits::default()).await;
    let group = server.group(6).await;
    let administrator = group.administrator();
    let add = async |version: u32, size: usize| {
        let mut list = group.list.clone().into_content();
        list.version = version;
        list.members.truncate(size);
        let signed = Verified::sign(list, &key(ADMINISTRATOR)).unwrap();
        let added = server.service.add_list(&administrator, signed.bytes());
        added.await.map_err(|error| error.answer())
    };
    assert_eq!(add(4, 6).await, Ok(()));
    assert_eq!(add(3, 6).await, Err(ServerError::Conflict));
    assert_eq!(add(4, 5).await, Err(ServerError::Conflict));
}

#[tokio::test]
async fn a_group_cannot_fill_the_server_with_lists() {
    let limits = Limits {
        lists: 2,
        ..Limits::default()
    };
    let server = Server::new(limits).await;
    let group = server.group(6).await;
    let mut list = group.list.clone().into_content();
    for expected in [Ok(()), Err(ServerError::Full)] {
        list.version += 1;
        let signed = Verified::sign(list.clone(), &key(ADMINISTRATOR)).unwrap();
        let added = server
            .service
            .add_list(&group.administrator(), signed.bytes())
            .await;
        assert_eq!(added.map_err(|error| error.answer()), expected);
    }
}

#[tokio::test]
async fn an_invitation_works_for_one_organization() {
    let server = Server::new(Limits {
        invitations: 1,
        ..Limits::default()
    })
    .await;
    let group = server.group(3).await;
    let service = &server.service;
    let administrator = group.administrator();
    let invite = |name: &str| {
        Invitation::new(ADDRESS, group.id, name.to_owned(), &mut system_random()).unwrap()
    };
    let (invitation, other) = (invite("Shop 7"), invite("Shop 8"));
    let request = invitation.accept(&key(7)).unwrap();
    let early = service.join(&group.id, request.bytes()).await;
    assert_eq!(answer(early), ServerError::NotFound);
    service
        .invite(&administrator, &invitation.id())
        .await
        .unwrap();
    let full = service.invite(&administrator, &other.id()).await;
    assert_eq!(answer(full), ServerError::Full);
    service.join(&group.id, request.bytes()).await.unwrap();
    service.join(&group.id, request.bytes()).await.unwrap();
    let thief = invitation.accept(&key(9)).unwrap();
    let second = service.join(&group.id, thief.bytes()).await;
    assert_eq!(answer(second), ServerError::Conflict);
    assert_eq!(service.status(&administrator).await.unwrap().waiting, 1);
    let requests = service.requests(&administrator).await.unwrap();
    assert_eq!(requests, [request.bytes().to_vec()]);
    service
        .remove_invitation(&administrator, &invitation.id())
        .await
        .unwrap();
    assert_eq!(service.status(&administrator).await.unwrap().waiting, 0);
}

#[tokio::test]
async fn a_login_needs_the_key_of_a_member() {
    let server = Server::new(Limits::default()).await;
    let group = server.group(3).await;
    let service = &server.service;
    let address: url::Url = ADDRESS.parse().unwrap();
    let login = |number| {
        let nonce = service.challenge(&group.id);
        Login::new(&key(number), &address, &group.id, nonce)
    };
    let token = service.login(&group.id, &login(1)).await.unwrap();
    let caller = service.caller(&group.id, &hex::encode(token)).unwrap();
    assert_eq!(caller, group.caller(&key(1)));
    let other_group = service.caller(&GroupId([0; 32]), &hex::encode(token));
    assert_eq!(answer(other_group), ServerError::Login);
    let stranger = service.login(&group.id, &login(9)).await;
    assert_eq!(answer(stranger), ServerError::Forbidden);
    let administrator = service.login(&group.id, &login(ADMINISTRATOR)).await;
    let token = hex::encode(administrator.unwrap());
    assert!(service.caller(&group.id, &token).unwrap().administrator);
    let old = login(1);
    server.wait(120).await;
    assert_eq!(
        answer(service.login(&group.id, &old).await),
        ServerError::Login
    );
}

#[tokio::test]
async fn a_group_needs_the_code_of_the_operator() {
    let server = Server::new(Limits {
        groups: 1,
        ..Limits::default()
    })
    .await;
    server.group(3).await;
    let charter = Charter::new("Other".to_owned(), &key(5), &mut system_random());
    let charter = Verified::sign(charter, &key(5)).unwrap();
    let create = |code: Option<&str>| {
        let new = NewGroup {
            code: code.map(str::to_owned),
            charter: charter.bytes().to_vec(),
        };
        let service = &server.service;
        async move { answer(service.create_group(&new).await) }
    };
    assert_eq!(create(None).await, ServerError::Forbidden);
    assert_eq!(create(Some("wrong")).await, ServerError::Forbidden);
    assert_eq!(create(Some(CODE)).await, ServerError::Full);
}

#[test]
fn each_message_limit_fits_the_largest_group() {
    assert_eq!(Sum::Counts, COUNTS.sum);
    let largest = 16 * guild_secagg::MAX_LENGTH + 64;
    assert!(Service::message_limit(Message::Contribution) >= largest);
}

#[tokio::test]
async fn the_signed_approvals_go_to_the_group_of_a_study_and_to_nobody_outside() {
    let server = Server::new(Limits::default()).await;
    let group = server.group(6).await;
    let other = server.group(6).await;
    let running = server.start(&group, study()).await;
    let service = &server.service;
    // The app shows only how many approved, but the program of a member gets every signed approval.
    let member = &running.seats[0].caller;
    let approvals = service.approvals(member, &running.id).await.unwrap();
    assert_eq!(approvals.len(), running.seats.len());
    let signers = approvals.iter().map(|approval| {
        let approval: Verified<Approval> = Verified::open(approval).unwrap();
        approval.member
    });
    let seats = running.seats.iter().map(|seat| Identity::from(&seat.key));
    assert_eq!(
        signers.collect::<std::collections::BTreeSet<_>>(),
        seats.collect()
    );
    // An organization of another group on the same server does not learn that the study exists.
    for outsider in [other.caller(&key(1)), other.administrator()] {
        let refused = service.approvals(&outsider, &running.id).await;
        assert_eq!(answer(refused), ServerError::NotFound);
    }
}
