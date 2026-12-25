//! What members and administrators can ask for. It checks every document and message, and knows nothing about HTTP.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use guild_compute::{Selection, check_size, select};
use guild_protocol::{
    Approval, Charter, Document, Exchange, FrozenGroup, GroupId, GroupStatus, InvitationId,
    JoinRequest, ListId, Login, MemberList, Message, NONCE, NewGroup, Phase, Progress, Proposal,
    ProposalId, Roster, ServerError, StudyStatus, Sum, SumId, Verified, hex, limits,
};
use guild_secagg::{
    Basis, Confirmation, Confirmations, Contribution, Identity, Members, Reveal, Session, Shares,
    deliver, system_random,
};
use sha2::{Digest, Sha256};
use sqlx::{SqliteConnection, SqlitePool};
use tokio::sync::Notify;

use crate::config::{Config, Creation, Limits};
use crate::lifecycle::{Arrived, State, Step};
use crate::limits::lock;
use crate::logins::{Caller, Logins};
use crate::{Error, Result, store};

/// Gives the time in seconds since 1970. Tests move it.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The clock of the machine.
pub fn system_clock() -> Clock {
    Arc::new(|| jiff::Timestamp::now().as_second())
}

const DAY: i64 = 24 * 60 * 60;
/// Sessions that stay in memory. The database can make each one again.
const SESSIONS: usize = 8;
/// Studies in one answer about the state of a group.
const STUDIES: u32 = 200;

/// The first sum, as the second one needs it.
#[derive(Debug)]
pub(crate) struct First {
    pub(crate) counts: Vec<i128>,
    pub(crate) selection: Selection,
    pub(crate) contributors: Members,
}

/// One attempt with everything to check its messages.
#[derive(Debug)]
pub(crate) struct Active {
    pub(crate) proposal: Verified<Proposal>,
    pub(crate) session: Session,
    /// Only for a sum of values.
    pub(crate) first: Option<First>,
}

type ActiveKey = (ProposalId, SumId, u32);

/// The server without its network.
pub struct Service {
    pub(crate) pool: SqlitePool,
    pub(crate) clock: Clock,
    pub(crate) limits: Limits,
    address: url::Url,
    creation: Creation,
    logins: Logins,
    active: Mutex<VecDeque<(ActiveKey, Arc<Active>)>>,
    /// Studies with a new message.
    pub(crate) changed: Mutex<BTreeSet<ProposalId>>,
    pub(crate) wake: Notify,
    /// Whether the write-ahead log can still have deleted content.
    pub(crate) dirty_log: AtomicBool,
}

fn open<T: Document>(bytes: &[u8], signer: Option<&Identity>) -> Result<Verified<T>> {
    match signer {
        Some(signer) => Verified::open_from(bytes, signer),
        None => Verified::open(bytes),
    }
    .map_err(|_| ServerError::Invalid.into())
}

/// Opens a document that the server checked before it stored it.
fn stored<T: Document>(bytes: &[u8], signer: Option<&Identity>) -> Result<Verified<T>> {
    open(bytes, signer).map_err(|_| Error::Broken("a stored document is not valid"))
}

/// A message or document can arrive twice, because an answer can get lost. The same content is fine, and another one is not.
fn repeated(old: &[u8], new: &[u8]) -> Result<()> {
    if old == new {
        Ok(())
    } else {
        Err(ServerError::Conflict.into())
    }
}

fn need(allowed: bool, error: ServerError) -> Result<()> {
    if allowed { Ok(()) } else { Err(error.into()) }
}

/// Runs a calculation outside the threads that answer requests.
pub(crate) async fn calculate<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| Error::Stopped)
}

impl Service {
    /// Opens the database and starts without logins.
    ///
    /// # Errors
    ///
    /// Fails when the database cannot be used.
    pub async fn new(config: &Config, clock: Clock) -> Result<Self> {
        let service = Self {
            pool: store::open(&config.database).await?,
            clock,
            limits: config.limits,
            address: config.address.clone(),
            creation: config.creation.clone(),
            logins: Logins::new(&mut system_random()),
            active: Mutex::default(),
            changed: Mutex::default(),
            wake: Notify::new(),
            dirty_log: AtomicBool::new(true),
        };
        let mut db = service.pool.acquire().await?;
        let running = store::running_studies(&mut db).await?;
        lock(&service.changed).extend(running);
        drop(db);
        Ok(service)
    }

    /// Closes the database.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    pub(crate) fn now(&self) -> i64 {
        (self.clock)()
    }

    pub(crate) async fn write(&self) -> Result<sqlx::Transaction<'static, sqlx::Sqlite>> {
        Ok(self.pool.begin_with("BEGIN IMMEDIATE").await?)
    }

    fn announce(&self, proposal: ProposalId) {
        lock(&self.changed).insert(proposal);
        self.wake.notify_one();
    }

    // Groups and logins.

    /// Creates a group.
    ///
    /// # Errors
    ///
    /// Fails without the correct code, with a wrong charter, or when the server is full.
    pub async fn create_group(&self, new: &NewGroup) -> Result<GroupId> {
        if let Creation::Code(expected) = &self.creation {
            // The hashes hide how much of the code is correct.
            let given = new.code.as_deref().unwrap_or_default();
            need(
                Sha256::digest(given) == Sha256::digest(expected),
                ServerError::Forbidden,
            )?;
        }
        let charter: Verified<Charter> = open(&new.charter, None)?;
        let mut db = self.write().await?;
        if let Some(old) = store::charter(&mut db, &charter.id()).await? {
            repeated(&old, charter.bytes())?;
            return Ok(charter.id());
        }
        need(
            store::count_groups(&mut db).await? < self.limits.groups,
            ServerError::Full,
        )?;
        store::add_group(&mut db, &charter.id(), charter.bytes()).await?;
        db.commit().await?;
        Ok(charter.id())
    }

    /// The signed charter of a group. Its hash is the name, so only somebody who knows the group can ask.
    ///
    /// # Errors
    ///
    /// Fails when the group does not exist.
    pub async fn charter(&self, group: &GroupId) -> Result<Vec<u8>> {
        let mut db = self.pool.acquire().await?;
        Ok(store::charter(&mut db, group)
            .await?
            .ok_or(ServerError::NotFound)?)
    }

    async fn administrator(&self, db: &mut SqliteConnection, group: &GroupId) -> Result<Identity> {
        let charter = store::charter(db, group)
            .await?
            .ok_or(ServerError::NotFound)?;
        Ok(stored::<Charter>(&charter, None)?.administrator)
    }

    /// Stores the answer to an invitation.
    ///
    /// # Errors
    ///
    /// Fails when the invitation does not exist, or already has another answer.
    pub async fn join(&self, group: &GroupId, request: &[u8]) -> Result<()> {
        let request: Verified<JoinRequest> = open(request, None)?;
        need(request.group == *group, ServerError::Invalid)?;
        let mut db = self.write().await?;
        match store::invitation(&mut db, group, &request.invitation).await? {
            None => Err(ServerError::NotFound.into()),
            Some(Some(old)) => repeated(&old, request.bytes()),
            Some(None) => {
                store::answer_invitation(&mut db, &request.invitation, request.bytes()).await?;
                Ok(db.commit().await?)
            }
        }
    }

    /// A random number for a login. It does not say whether the group exists.
    pub fn challenge(&self, group: &GroupId) -> [u8; NONCE] {
        self.logins.nonce(group, self.now())
    }

    /// Checks a login and gives a token.
    ///
    /// # Errors
    ///
    /// Fails when the signature is wrong or old, or the key is not in the newest member list.
    pub async fn login(&self, group: &GroupId, login: &Login) -> Result<[u8; 32]> {
        let now = self.now();
        need(
            self.logins.knows(&login.nonce, group, now) && login.verify(&self.address, group),
            ServerError::Login,
        )?;
        let mut db = self.pool.acquire().await?;
        let administrator = self.administrator(&mut db, group).await? == login.identity;
        if !administrator {
            let member = match store::newest_list(&mut db, group).await? {
                Some((list, _)) => store::is_member(&mut db, &list, &login.identity).await?,
                None => false,
            };
            need(member, ServerError::Forbidden)?;
        }
        let caller = Caller {
            group: *group,
            identity: login.identity,
            administrator,
        };
        Ok(self.logins.enter(caller, now, &mut system_random()))
    }

    /// Who has a token.
    ///
    /// # Errors
    ///
    /// Fails when the token is unknown, too old or for another group.
    pub fn caller(&self, group: &GroupId, token: &str) -> Result<Caller> {
        Ok(hex::decode(token)
            .and_then(|token| self.logins.caller(&token, self.now()))
            .filter(|caller| caller.group == *group)
            .ok_or(ServerError::Login)?)
    }

    // The member list.

    /// A version of the member list.
    ///
    /// # Errors
    ///
    /// Fails when it is not a list of this group.
    pub async fn list(&self, caller: &Caller, list: &ListId) -> Result<Vec<u8>> {
        let mut db = self.pool.acquire().await?;
        Ok(store::list(&mut db, &caller.group, list)
            .await?
            .ok_or(ServerError::NotFound)?)
    }

    /// Adds a newer version of the member list.
    ///
    /// Some versions can be missing: a server that came back from an old copy gets only the newest one.
    ///
    /// # Errors
    ///
    /// Fails when the administrator did not sign it, when it is not newer than the last one, or when the group has too many versions.
    pub async fn add_list(&self, caller: &Caller, list: &[u8]) -> Result<()> {
        need(caller.administrator, ServerError::Forbidden)?;
        let list: Verified<MemberList> = open(list, Some(&caller.identity))?;
        need(list.group == caller.group, ServerError::Invalid)?;
        let mut db = self.write().await?;
        if let Some(old) = store::list(&mut db, &caller.group, &list.id()).await? {
            return repeated(&old, list.bytes());
        }
        let next = store::newest_list(&mut db, &caller.group)
            .await?
            .map_or(1, |(_, version)| version.saturating_add(1));
        need(list.version >= next, ServerError::Conflict)?;
        need(list.version <= self.limits.lists, ServerError::Full)?;
        store::add_list(
            &mut db,
            &caller.group,
            &list.id(),
            list.version,
            list.bytes(),
            list.members.iter().map(|member| member.identity),
        )
        .await?;
        Ok(db.commit().await?)
    }

    /// Allows one answer to an invitation.
    ///
    /// # Errors
    ///
    /// Fails for a member, or when the group has too many invitations.
    pub async fn invite(&self, caller: &Caller, invitation: &InvitationId) -> Result<()> {
        need(caller.administrator, ServerError::Forbidden)?;
        let mut db = self.write().await?;
        if store::invitation(&mut db, &caller.group, invitation)
            .await?
            .is_some()
        {
            return Ok(());
        }
        let (all, _) = store::count_invitations(&mut db, &caller.group).await?;
        need(all < self.limits.invitations, ServerError::Full)?;
        store::add_invitation(&mut db, &caller.group, invitation).await?;
        Ok(db.commit().await?)
    }

    /// Removes an invitation and its answer.
    ///
    /// # Errors
    ///
    /// Fails for a member.
    pub async fn remove_invitation(
        &self,
        caller: &Caller,
        invitation: &InvitationId,
    ) -> Result<()> {
        need(caller.administrator, ServerError::Forbidden)?;
        let mut db = self.write().await?;
        store::remove_invitation(&mut db, &caller.group, invitation).await?;
        Ok(db.commit().await?)
    }

    /// The answers to the invitations.
    ///
    /// # Errors
    ///
    /// Fails for a member.
    pub async fn requests(&self, caller: &Caller) -> Result<Vec<Vec<u8>>> {
        need(caller.administrator, ServerError::Forbidden)?;
        let mut db = self.pool.acquire().await?;
        store::requests(&mut db, &caller.group).await
    }

    // Studies.

    /// The state of a group and its studies.
    ///
    /// # Errors
    ///
    /// Fails when the database fails.
    pub async fn status(&self, caller: &Caller) -> Result<GroupStatus> {
        let mut db = self.pool.begin().await?;
        let members = store::newest_list(&mut db, &caller.group).await?;
        let waiting = if caller.administrator {
            store::count_invitations(&mut db, &caller.group).await?.1
        } else {
            0
        };
        let identity = (!caller.administrator).then_some(&caller.identity);
        let mut studies = Vec::new();
        for study in store::visible_studies(&mut db, &caller.group, identity, STUDIES).await? {
            let state = match study.state {
                State::Open => Phase::Open {
                    approvals: store::count_approvals(&mut db, &study.id).await?,
                },
                State::Running(step) => Phase::Frozen(self.progress(&step)),
                State::Done => Phase::Done,
                State::Failed { reason } => Phase::Failed { reason },
            };
            studies.push(StudyStatus {
                proposal: study.id,
                state,
                opened: store::opened(&mut db, &study.id).await?,
            });
        }
        Ok(GroupStatus {
            members: members.map(|(list, _)| list),
            waiting,
            studies,
        })
    }

    fn progress(&self, step: &Step) -> Progress {
        let left = step.due.saturating_sub(self.now()).max(0);
        Progress {
            sum: step.sum,
            assumed_lost: step.assumed_lost,
            exchange: step.exchange,
            seconds_left: u32::try_from(left).unwrap_or(u32::MAX),
        }
    }

    /// Finds a study that the caller can see.
    async fn visible(
        &self,
        db: &mut SqliteConnection,
        caller: &Caller,
        proposal: &ProposalId,
    ) -> Result<store::Study> {
        let study = store::study(db, proposal)
            .await?
            .filter(|study| study.group == caller.group)
            .ok_or(ServerError::NotFound)?;
        let visible =
            caller.administrator || store::is_member(db, &study.list, &caller.identity).await?;
        need(visible, ServerError::NotFound)?;
        Ok(study)
    }

    /// Adds a study and opens it for approval.
    ///
    /// # Errors
    ///
    /// Fails when the administrator did not sign it, it does not fit the newest member list, or a limit is reached.
    pub async fn propose(&self, caller: &Caller, proposal: &[u8]) -> Result<()> {
        need(caller.administrator, ServerError::Forbidden)?;
        let proposal: Verified<Proposal> = open(proposal, Some(&caller.identity))?;
        need(proposal.group == caller.group, ServerError::Invalid)?;
        let mut db = self.write().await?;
        if let Some(old) = store::proposal(&mut db, &proposal.id()).await? {
            return repeated(&old, proposal.bytes());
        }
        let now = self.now();
        let latest = now.saturating_add(i64::from(self.limits.approval_days) * DAY);
        need(
            proposal.approval_end > now && proposal.approval_end <= latest,
            ServerError::Invalid,
        )?;
        let (list, _) = store::newest_list(&mut db, &caller.group)
            .await?
            .ok_or(ServerError::Conflict)?;
        need(proposal.members == list, ServerError::Conflict)?;
        let document = store::list(&mut db, &caller.group, &list)
            .await?
            .ok_or(Error::Broken("a list is missing"))?;
        let members = stored::<MemberList>(&document, Some(&caller.identity))?
            .members
            .len();
        let members = u32::try_from(members).unwrap_or(u32::MAX);
        need(
            members >= proposal.study.rules.min_group
                && check_size(&proposal.study, members).is_ok(),
            ServerError::Invalid,
        )?;
        let (all, open) = store::count_studies(&mut db, &caller.group).await?;
        need(
            all < self.limits.studies && open < self.limits.open_studies,
            ServerError::Full,
        )?;
        let study = store::Study {
            id: proposal.id(),
            group: caller.group,
            list,
            state: State::Open,
        };
        store::add_study(&mut db, &study, proposal.bytes(), proposal.approval_end).await?;
        Ok(db.commit().await?)
    }

    /// The signed proposal of a study.
    ///
    /// # Errors
    ///
    /// Fails when the caller cannot see the study.
    pub async fn proposal(&self, caller: &Caller, proposal: &ProposalId) -> Result<Vec<u8>> {
        let mut db = self.pool.acquire().await?;
        self.visible(&mut db, caller, proposal).await?;
        Ok(store::proposal(&mut db, proposal)
            .await?
            .ok_or(ServerError::NotFound)?)
    }

    /// Stores the approval of the caller.
    ///
    /// # Errors
    ///
    /// Fails when the caller cannot take part, or the time for the approval ended.
    pub async fn approve(
        &self,
        caller: &Caller,
        proposal: &ProposalId,
        approval: &[u8],
    ) -> Result<()> {
        let approval: Verified<Approval> = open(approval, Some(&caller.identity))?;
        need(approval.proposal == *proposal, ServerError::Invalid)?;
        let mut db = self.write().await?;
        let study = self.visible(&mut db, caller, proposal).await?;
        need(
            store::is_member(&mut db, &study.list, &caller.identity).await?,
            ServerError::Forbidden,
        )?;
        if let Some(old) = store::approval(&mut db, proposal, &caller.identity).await? {
            return repeated(&old, approval.bytes());
        }
        let document = store::proposal(&mut db, proposal)
            .await?
            .ok_or(ServerError::NotFound)?;
        let end = self.read_proposal(&mut db, &document).await?.approval_end;
        need(
            study.state == State::Open && self.now() < end,
            ServerError::NotNow,
        )?;
        store::add_approval(&mut db, proposal, &caller.identity, approval.bytes()).await?;
        Ok(db.commit().await?)
    }

    /// Opens a stored proposal with the key of its group.
    pub(crate) async fn read_proposal(
        &self,
        db: &mut SqliteConnection,
        document: &[u8],
    ) -> Result<Verified<Proposal>> {
        // The signature needs the key of the group, and the group is inside. The server only stored it after this same check.
        let json = document
            .get(64..)
            .ok_or(Error::Broken("a proposal is too short"))?;
        let proposal: Proposal =
            serde_json::from_slice(json).map_err(|_| Error::Broken("a proposal is not valid"))?;
        let administrator = self.administrator(db, &proposal.group).await?;
        stored(document, Some(&administrator))
    }

    /// The approvals of a study.
    ///
    /// # Errors
    ///
    /// Fails when the caller cannot see the study.
    pub async fn approvals(&self, caller: &Caller, proposal: &ProposalId) -> Result<Vec<Vec<u8>>> {
        let mut db = self.pool.acquire().await?;
        self.visible(&mut db, caller, proposal).await?;
        store::approvals(&mut db, proposal).await
    }

    /// The signed roster of a study.
    ///
    /// # Errors
    ///
    /// Fails when the study did not start or the caller cannot see it.
    pub async fn roster(&self, caller: &Caller, proposal: &ProposalId) -> Result<Vec<u8>> {
        let mut db = self.pool.acquire().await?;
        self.visible(&mut db, caller, proposal).await?;
        Ok(store::roster(&mut db, proposal)
            .await?
            .ok_or(ServerError::NotFound)?)
    }

    async fn frozen(
        &self,
        db: &mut SqliteConnection,
        study: &store::Study,
        roster: &[u8],
    ) -> Result<FrozenGroup> {
        let missing = Error::Broken("a document of a study is missing");
        let charter = store::charter(db, &study.group).await?;
        let list = store::list(db, &study.group, &study.list).await?;
        let proposal = store::proposal(db, &study.id).await?;
        let (Some(charter), Some(list), Some(proposal)) = (charter, list, proposal) else {
            return Err(missing);
        };
        let approvals = store::approvals(db, &study.id).await?;
        let roster = roster.to_vec();
        calculate(move || {
            let charter: Verified<Charter> = stored(&charter, None)?;
            let administrator = charter.administrator;
            let list = stored(&list, Some(&administrator))?;
            let proposal = stored(&proposal, Some(&administrator))?;
            let roster: Verified<Roster> = open(&roster, Some(&administrator))?;
            let chosen = roster.identities();
            let approvals = approvals
                .iter()
                .map(|approval| stored::<Approval>(approval, None))
                .filter(|approval| {
                    approval
                        .as_ref()
                        .map_or(true, |approval| chosen.contains(&approval.member))
                })
                .collect::<Result<_>>()?;
            FrozenGroup::new(&charter, &list, proposal, &roster, approvals)
                .map_err(|_| ServerError::Invalid.into())
        })
        .await?
    }

    /// Starts a study with a signed roster.
    ///
    /// # Errors
    ///
    /// Fails when the roster does not fit the approvals, or the study is not open.
    pub async fn start(&self, caller: &Caller, proposal: &ProposalId, roster: &[u8]) -> Result<()> {
        need(caller.administrator, ServerError::Forbidden)?;
        let mut db = self.write().await?;
        let study = self.visible(&mut db, caller, proposal).await?;
        if let Some(old) = store::roster(&mut db, proposal).await? {
            return repeated(&old, roster);
        }
        need(study.state == State::Open, ServerError::NotNow)?;
        let frozen = self.frozen(&mut db, &study, roster).await?;
        let sum = SumId::ALL[0];
        need(
            frozen.counts_session(sum.attempt).is_ok(),
            ServerError::Invalid,
        )?;
        let due = self
            .now()
            .saturating_add(i64::from(frozen.proposal().exchange_seconds));
        store::set_roster(&mut db, proposal, roster).await?;
        store::set_state(&mut db, proposal, &State::start(sum, 0, due), Some(due)).await?;
        Ok(db.commit().await?)
    }

    /// Ends a study that has not started.
    ///
    /// # Errors
    ///
    /// Fails for a member, or when the study is not open.
    pub async fn withdraw(&self, caller: &Caller, proposal: &ProposalId) -> Result<()> {
        need(caller.administrator, ServerError::Forbidden)?;
        let mut db = self.write().await?;
        let study = self.visible(&mut db, caller, proposal).await?;
        let withdrawn = State::Failed {
            reason: guild_protocol::Failure::Withdrawn,
        };
        if study.state == withdrawn {
            return Ok(());
        }
        need(study.state == State::Open, ServerError::NotNow)?;
        store::set_state(&mut db, proposal, &withdrawn, None).await?;
        Ok(db.commit().await?)
    }

    // The sums.

    /// Everything to check the messages of an attempt.
    pub(crate) async fn active(
        &self,
        db: &mut SqliteConnection,
        study: &store::Study,
        sum: SumId,
        assumed_lost: u32,
    ) -> Result<Arc<Active>> {
        let key = (study.id, sum, assumed_lost);
        if let Some((_, active)) = lock(&self.active).iter().find(|(old, _)| *old == key) {
            return Ok(Arc::clone(active));
        }
        let roster = store::roster(db, &study.id)
            .await?
            .ok_or(ServerError::NotNow)?;
        let frozen = self.frozen(db, study, &roster).await?;
        let counts = match sum.sum {
            Sum::Counts => None,
            Sum::Values => Some(
                store::counts(db, &study.id)
                    .await?
                    .ok_or(ServerError::NotNow)?,
            ),
        };
        let active = calculate(move || -> Result<Active> {
            let failed = |_| Error::Broken("the sum of a study cannot start");
            let (session, first) = match counts {
                None => (frozen.counts_session(sum.attempt).map_err(failed)?, None),
                Some((basis, counts)) => {
                    let basis =
                        Basis::from_bytes(&basis).map_err(|_| Error::Broken("a basis is wrong"))?;
                    let contributors = basis.contributors();
                    let selection = select(&frozen.proposal().study, &counts, assumed_lost)
                        .map_err(|_| Error::Broken("a sum of values has no part"))?;
                    let session = frozen
                        .values_session(sum.attempt, basis, &selection)
                        .map_err(failed)?;
                    let first = First {
                        counts,
                        selection,
                        contributors,
                    };
                    (session, Some(first))
                }
            };
            Ok(Active {
                proposal: frozen.proposal().clone(),
                session,
                first,
            })
        })
        .await??;
        let active = Arc::new(active);
        let mut cache = lock(&self.active);
        if cache.len() >= SESSIONS {
            cache.pop_front();
        }
        cache.push_back((key, Arc::clone(&active)));
        Ok(active)
    }

    /// The step of a study, when it works on one exact attempt.
    fn step(study: &store::Study, sum: SumId) -> Result<Step> {
        match study.state {
            State::Running(step) if step.sum == sum => Ok(step),
            _ => Err(ServerError::NotNow.into()),
        }
    }

    /// The largest content of a message in this server.
    pub const fn message_limit(kind: Message) -> usize {
        match kind {
            Message::Shares | Message::Reveal => 64 * 1024,
            Message::Contribution => {
                size_of::<u128>() * guild_secagg::MAX_LENGTH + 64 * limits::MEMBERS
            }
            Message::Confirmation => 64,
            Message::Refusal => 0,
        }
    }

    /// Stores a message of a member of a running study.
    ///
    /// # Errors
    ///
    /// Fails when the message is wrong, late or different from an earlier one of the same member.
    pub async fn receive(
        &self,
        caller: &Caller,
        proposal: &ProposalId,
        sum: SumId,
        kind: Message,
        body: Vec<u8>,
    ) -> Result<()> {
        let mut db = self.pool.acquire().await?;
        let study = self.visible(&mut db, caller, proposal).await?;
        let step = Self::step(&study, sum)?;
        let active = self.active(&mut db, &study, sum, step.assumed_lost).await?;
        let sender = active
            .session
            .position(&caller.identity)
            .filter(|position| active.session.eligible().contains(*position))
            .ok_or(ServerError::Forbidden)?;
        // These sets do not change after the exchange that needs them starts.
        let arrived = store::arrived(&mut db, proposal, sum).await?;
        drop(db);
        need(
            accepts(step.exchange, &arrived, kind, sender),
            ServerError::NotNow,
        )?;
        let body = calculate(move || {
            check_message(&active.session, &arrived, kind, sender, &body).then_some(body)
        })
        .await?
        .ok_or(ServerError::Invalid)?;

        let mut db = self.write().await?;
        let now = store::study(&mut db, proposal)
            .await?
            .ok_or(ServerError::NotFound)?;
        let now = Self::step(&now, sum)?;
        if let Some(old) = store::message(&mut db, proposal, sum, kind, sender).await? {
            return repeated(&old, &body);
        }
        let arrived = store::arrived(&mut db, proposal, sum).await?;
        need(
            accepts(now.exchange, &arrived, kind, sender),
            ServerError::NotNow,
        )?;
        store::add_message(&mut db, proposal, sum, kind, sender, &body).await?;
        db.commit().await?;
        self.announce(*proposal);
        Ok(())
    }

    /// Finds an attempt that runs, and the position of the caller in it.
    async fn running(
        &self,
        db: &mut SqliteConnection,
        caller: &Caller,
        proposal: &ProposalId,
        sum: SumId,
        from: Exchange,
    ) -> Result<(Arc<Active>, Arrived, usize)> {
        let study = self.visible(db, caller, proposal).await?;
        let step = Self::step(&study, sum)?;
        need(step.exchange >= from, ServerError::NotNow)?;
        let active = self.active(db, &study, sum, step.assumed_lost).await?;
        let position = active
            .session
            .position(&caller.identity)
            .ok_or(ServerError::Forbidden)?;
        let arrived = store::arrived(db, proposal, sum).await?;
        Ok((active, arrived, position))
    }

    /// The pieces that the others encrypted for the caller.
    ///
    /// # Errors
    ///
    /// Fails before all pieces arrived, or when the caller sent none.
    pub async fn delivery(
        &self,
        caller: &Caller,
        proposal: &ProposalId,
        sum: SumId,
    ) -> Result<Vec<u8>> {
        let mut db = self.pool.begin().await?;
        let (active, arrived, position) = self
            .running(&mut db, caller, proposal, sum, Exchange::Contribute)
            .await?;
        need(arrived.shares.contains(position), ServerError::NotNow)?;
        let messages = store::messages(&mut db, proposal, sum, Message::Shares).await?;
        drop(db);
        let wrong = || Error::Broken("stored pieces are wrong");
        let shares = messages
            .into_iter()
            .map(|(sender, body)| Ok((sender, Shares::from_bytes(&active.session, &body)?)))
            .collect::<Result<BTreeMap<_, _>, guild_secagg::Error>>()
            .map_err(|_| wrong())?;
        let delivery = deliver(&active.session, &shares, position).map_err(|_| wrong())?;
        Ok(delivery.to_bytes())
    }

    /// The set of the members whose protected numbers arrived in time.
    ///
    /// # Errors
    ///
    /// Fails before that exchange ends.
    pub async fn contributors(
        &self,
        caller: &Caller,
        proposal: &ProposalId,
        sum: SumId,
    ) -> Result<Vec<u8>> {
        let mut db = self.pool.begin().await?;
        let (_, arrived, _) = self
            .running(&mut db, caller, proposal, sum, Exchange::Confirm)
            .await?;
        Ok(arrived.contributions.to_bytes().to_vec())
    }

    /// The signatures of the list of contributors.
    ///
    /// # Errors
    ///
    /// Fails before enough members signed.
    pub async fn confirmations(
        &self,
        caller: &Caller,
        proposal: &ProposalId,
        sum: SumId,
    ) -> Result<Vec<u8>> {
        let mut db = self.pool.begin().await?;
        self.running(&mut db, caller, proposal, sum, Exchange::Reveal)
            .await?;
        let messages = store::messages(&mut db, proposal, sum, Message::Confirmation).await?;
        Ok(read_confirmations(&messages)?.to_bytes())
    }

    /// Whether the caller was in the group of a study.
    async fn took_part(
        &self,
        db: &mut SqliteConnection,
        caller: &Caller,
        proposal: &ProposalId,
    ) -> Result<(store::Study, usize)> {
        let study = self.visible(db, caller, proposal).await?;
        let roster = store::roster(db, proposal)
            .await?
            .ok_or(ServerError::NotNow)?;
        let administrator = self.administrator(db, &study.group).await?;
        let roster = stored::<Roster>(&roster, Some(&administrator))?.identities();
        need(roster.contains(&caller.identity), ServerError::Forbidden)?;
        Ok((study, roster.len()))
    }

    /// The secrets that open a total.
    ///
    /// # Errors
    ///
    /// Fails when the total is not open, or the caller was not in the group of the study.
    pub async fn opening(
        &self,
        caller: &Caller,
        proposal: &ProposalId,
        sum: SumId,
    ) -> Result<Vec<u8>> {
        let mut db = self.pool.begin().await?;
        self.took_part(&mut db, caller, proposal).await?;
        Ok(store::opening(&mut db, proposal, sum)
            .await?
            .ok_or(ServerError::NotNow)?)
    }

    /// The protected numbers of one member. Everybody in the group adds them again to check the total.
    ///
    /// # Errors
    ///
    /// Fails when the total is not open, or the caller was not in the group of the study.
    pub async fn contribution(
        &self,
        caller: &Caller,
        proposal: &ProposalId,
        sum: SumId,
        position: usize,
    ) -> Result<Vec<u8>> {
        let mut db = self.pool.begin().await?;
        self.took_part(&mut db, caller, proposal).await?;
        store::opening(&mut db, proposal, sum)
            .await?
            .ok_or(ServerError::NotNow)?;
        Ok(
            store::message(&mut db, proposal, sum, Message::Contribution, position)
                .await?
                .ok_or(ServerError::NotFound)?,
        )
    }

    /// Notes that the caller needs nothing more of a study that is over. After everybody said it, the server deletes the content.
    ///
    /// # Errors
    ///
    /// Fails when the study is not over, or the caller was not in its group.
    pub async fn finish(&self, caller: &Caller, proposal: &ProposalId) -> Result<()> {
        let mut db = self.write().await?;
        let (study, size) = self.took_part(&mut db, caller, proposal).await?;
        need(study.state.is_over(), ServerError::NotNow)?;
        let finished = store::finish(&mut db, proposal, &caller.identity).await?;
        if usize::try_from(finished).is_ok_and(|finished| finished >= size) {
            store::set_state(&mut db, proposal, &study.state, Some(self.now())).await?;
        }
        db.commit().await?;
        self.announce(*proposal);
        Ok(())
    }
}

/// Whether a kind of message from a member can arrive now.
fn accepts(exchange: Exchange, arrived: &Arrived, kind: Message, sender: usize) -> bool {
    match kind {
        Message::Shares => exchange == Exchange::Share,
        Message::Contribution => {
            exchange == Exchange::Contribute && arrived.shares.contains(sender)
        }
        // A slow member can still sign and reveal while the others reveal.
        Message::Confirmation => {
            exchange >= Exchange::Confirm && arrived.contributions.contains(sender)
        }
        Message::Reveal => exchange == Exchange::Reveal && arrived.confirmations.contains(sender),
        Message::Refusal => true,
    }
}

/// Checks the content of a message.
fn check_message(
    session: &Session,
    arrived: &Arrived,
    kind: Message,
    sender: usize,
    body: &[u8],
) -> bool {
    match kind {
        Message::Shares => Shares::from_bytes(session, body).is_ok(),
        Message::Contribution => Contribution::from_bytes(session, body)
            .is_ok_and(|contribution| contribution.verify(session, sender).is_ok()),
        Message::Confirmation => Confirmation::from_bytes(body).is_ok_and(|confirmation| {
            confirmation
                .verify(session, sender, arrived.shares, arrived.contributions)
                .is_ok()
        }),
        Message::Reveal => {
            // Pieces for other owners would leave the total without enough pieces.
            body.starts_with(&arrived.shares.to_bytes())
                && Reveal::from_bytes(session, body).is_ok()
        }
        Message::Refusal => body.is_empty(),
    }
}

/// Reads stored signatures.
pub(crate) fn read_confirmations(messages: &[(usize, Vec<u8>)]) -> Result<Confirmations> {
    let signatures = messages
        .iter()
        .map(|(sender, body)| Ok((*sender, Confirmation::from_bytes(body)?)))
        .collect::<Result<Vec<_>, guild_secagg::Error>>();
    signatures
        .and_then(Confirmations::new)
        .map_err(|_| Error::Broken("stored signatures are wrong"))
}
