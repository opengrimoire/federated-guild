//! The part of one member in a study that runs.
//!
//! Each call looks at the state on the server and does everything that is possible now. A new state goes to the disk together with its message, and only then the message leaves. After a crash the same bytes leave again, so the server never sees two different messages of one member for the same place.

use std::collections::BTreeSet;

use guild_compute::{
    ComputeError, Refusal, Release, Selection, Table, counts, members_refusal, outcome,
    own_outcome, refusal, select, values,
};
use guild_protocol::{
    Approval, Attempt, Exchange, Failure, FrozenGroup, Message, Opened, Phase, Progress,
    ProposalId, ServerError, StudyStatus, Sum, SumId, Verified, hex,
};
use guild_secagg::{
    CheckedTotal, Confirmations, Confirmed, Contributed, Contribution, Delivery, Identity, Members,
    Opening, Prepared, Session, Shared, SigningKey, Waiting, system_random,
};

use crate::client::Client;
use crate::lifecycle::{Stop, StudyState};
use crate::store::{
    self, AttemptState, CountGroup, CountsTotal, Group, Numbers, Origin, Snapshot, Stage, Start,
    Store, Study, StudyResult,
};
use crate::transport::Transport;
use crate::{Error, Result};

/// One study with everything that a member needs to work on it.
pub(crate) struct Worker<'a, T> {
    pub store: &'a Store,
    pub client: &'a Client<'a, T>,
    pub group: &'a Group,
    pub key: &'a SigningKey,
    /// The time in seconds since 1970.
    pub now: i64,
}

/// Whether the server gave a final answer, so the same request would get it again.
pub(crate) fn is_definite(error: &Error) -> bool {
    matches!(
        error,
        Error::Server(
            ServerError::Forbidden
                | ServerError::NotFound
                | ServerError::Conflict
                | ServerError::NotNow
                | ServerError::Invalid
                | ServerError::TooLarge
                | ServerError::Full
        )
    )
}

/// Accepts that the server does not need something any more.
fn unless_definite(answer: Result<()>) -> Result<()> {
    answer.or_else(|error| {
        if is_definite(&error) {
            Ok(())
        } else {
            Err(error)
        }
    })
}

fn names(session: &Session, members: Members) -> BTreeSet<String> {
    members_of(session.identities(members))
}

/// The names of members in the history.
fn members_of(identities: impl IntoIterator<Item = Identity>) -> BTreeSet<String> {
    let identities = identities.into_iter();
    identities.map(|identity| hex::encode(identity.0)).collect()
}

/// Whether the history of this member allows a study with this group. The answer is about a group that stays complete.
pub(crate) async fn expected_stop(
    store: &Store,
    db: &mut sqlx::SqliteConnection,
    study: &Study,
    members: BTreeSet<Identity>,
) -> Result<Option<Refusal>> {
    counts_stop(store, db, study, None, &members_of(members)).await
}

/// Whether this member may help to open the counts of these members, after everything that it knows: the counts and results of other studies, and the other attempts of this one.
async fn counts_stop(
    store: &Store,
    db: &mut sqlx::SqliteConnection,
    study: &Study,
    sum: Option<SumId>,
    members: &BTreeSet<String>,
) -> Result<Option<Refusal>> {
    let sources = store.snapshot(db, &study.id).await?.sources;
    let counts = store
        .count_groups(db, sum.map(|sum| (&study.id, sum)))
        .await?;
    let releases = store.releases(db).await?;
    let earlier = counts.iter().map(CountGroup::known);
    let earlier = earlier.chain(releases.iter().map(Release::group));
    Ok(members_refusal(earlier, &study.proposal.study, &sources, members).err())
}

/// A sum with its session, and with what the second sum continues.
struct Active {
    sum: SumId,
    assumed_lost: u32,
    session: Session,
    /// Only for a sum of values.
    basis: Option<(CountsTotal, Selection)>,
}

impl Active {
    fn new(
        frozen: &FrozenGroup,
        counts: Option<CountsTotal>,
        sum: SumId,
        assumed_lost: u32,
    ) -> Result<Self> {
        if sum.sum == Sum::Counts {
            return Ok(Self {
                sum,
                assumed_lost,
                session: frozen.counts_session(sum.attempt)?,
                basis: None,
            });
        }
        if sum.attempt == Attempt::First && assumed_lost != 0 {
            return Err(Error::Contradiction("a first attempt has lost members"));
        }
        let counts = counts.ok_or(Error::Contradiction("the total of the counts is missing"))?;
        let selection = select(&frozen.proposal().study, &counts.total, assumed_lost)?;
        Ok(Self {
            sum,
            assumed_lost,
            session: frozen.values_session(sum.attempt, counts.basis, &selection)?,
            basis: Some((counts, selection)),
        })
    }

    /// The record of a total of values for the history of this member.
    fn release(&self, study: &Study, snapshot: &Snapshot, members: Members) -> Option<Release> {
        let (counts, selection) = self.basis.as_ref()?;
        let lost = counts
            .basis
            .contributors()
            .len()
            .saturating_sub(members.len());
        Some(Release {
            study: study.proposal.study.clone(),
            sources: snapshot.sources.clone(),
            contributors: names(&self.session, members),
            lost: u32::try_from(lost).unwrap_or(u32::MAX),
            assumed_lost: self.assumed_lost,
            counts: counts.total.clone(),
            selection: selection.clone(),
        })
    }

    /// The state that can check the opened total, from any stage.
    fn waiting(&self, attempt: Option<&AttemptState>) -> Result<Waiting> {
        let session = &self.session;
        Ok(match attempt {
            Some(attempt) => match attempt.stage {
                Stage::Prepared | Stage::Shared | Stage::Contributed => {
                    Waiting::without_signature(session)
                }
                Stage::Confirmed => Confirmed::from_bytes(session, &attempt.state)?.leave(),
                Stage::Waiting | Stage::Refused => Waiting::from_bytes(session, &attempt.state)?,
            },
            None => Waiting::without_signature(session),
        })
    }
}

/// A new state and its message.
struct Move {
    from: Stage,
    to: Stage,
    state: zeroize::Zeroizing<Vec<u8>>,
    message: Vec<u8>,
}

impl<T: Transport> Worker<'_, T> {
    async fn change(&self, study: &mut Study, next: StudyState) -> Result<()> {
        let mut db = self.store.write().await?;
        store::change_state(&mut db, &study.id, next).await?;
        db.commit().await?;
        study.state = next;
        Ok(())
    }

    /// Does everything that is possible now.
    pub async fn step(&self, mut study: Study, status: &StudyStatus) -> Result<()> {
        if study.state.is_over() {
            return self.finish(&study).await;
        }
        if let Phase::Failed { reason } = status.state {
            return self.change(&mut study, StudyState::Failed { reason }).await;
        }
        if let Phase::Open { .. } = status.state {
            if study.state == StudyState::Approved && !study.approval_sent {
                return self.send_approval(&study).await;
            }
            return Ok(());
        }
        if !study.state.takes_part() {
            return self.change(&mut study, StudyState::LeftOut).await;
        }
        if study.start.is_none() && !self.start(&mut study).await? {
            return Ok(());
        }
        let start = study.start.as_ref().ok_or(Error::NotNow)?;
        let frozen = FrozenGroup::new(
            &self.group.charter,
            &study.list,
            study.proposal.clone(),
            &start.roster,
            start.approvals.clone(),
        )?;
        for opened in &status.opened {
            if self.open(&mut study, &frozen, *opened).await? {
                return self.finish(&study).await;
            }
        }
        match status.state {
            Phase::Frozen(progress) => self.take_part(&mut study, &frozen, progress).await,
            // The result was there, and it is not any more.
            _ => self.change(&mut study, StudyState::Expired).await,
        }
    }

    /// Says to the server that it can delete the messages.
    async fn finish(&self, study: &Study) -> Result<()> {
        if study.state != StudyState::Done || study.finished {
            return Ok(());
        }
        unless_definite(self.client.finished(&study.id).await)?;
        let mut db = self.store.write().await?;
        store::set_finished(&mut db, &study.id).await?;
        db.commit().await?;
        Ok(())
    }

    /// Whether the server has an approval with the key of this organization that is not the one from here.
    pub async fn is_approved_elsewhere(
        &self,
        study: &ProposalId,
        own: Option<&[u8]>,
    ) -> Result<bool> {
        let me = Identity::from(self.key);
        let approvals = self.client.approvals(study).await?;
        Ok(approvals
            .iter()
            .filter(|approval| Some(approval.as_slice()) != own)
            .filter_map(|approval| Verified::<Approval>::open(approval).ok())
            .any(|approval| approval.member == me && &approval.proposal == study))
    }

    /// Sends an approval that is on the disk.
    pub async fn send_approval(&self, study: &Study) -> Result<()> {
        let approval = study.approval.as_ref().ok_or(Error::NotNow)?;
        let sent = self.client.approve(&study.id, approval).await;
        if matches!(sent, Err(Error::Server(ServerError::Conflict)))
            && self
                .is_approved_elsewhere(&study.id, Some(approval))
                .await?
        {
            let mut db = self.store.write().await?;
            store::change_state(&mut db, &study.id, StudyState::Elsewhere).await?;
            db.commit().await?;
        }
        sent?;
        let mut db = self.store.write().await?;
        store::set_approval_sent(&mut db, &study.id).await?;
        db.commit().await?;
        Ok(())
    }

    /// Accepts the first roster that arrives. It returns false when this member is not in it. When the group is too similar to an earlier one, this member stops before any number leaves, and the next step sends the refusal.
    async fn start(&self, study: &mut Study) -> Result<bool> {
        let administrator = &self.group.charter.administrator;
        let roster = Verified::open_from(&self.client.roster(&study.id).await?, administrator)?;
        let start = self.read_start(study, roster).await?;
        let mut db = self.store.write().await?;
        let Some(start) = start else {
            store::change_state(&mut db, &study.id, StudyState::LeftOut).await?;
            db.commit().await?;
            return Ok(false);
        };
        if !store::set_start(&mut db, &study.id, &start).await? {
            return Err(Error::NotNow);
        }
        if study.state == StudyState::Approved {
            let members = start.roster.identities();
            let refused = expected_stop(self.store, &mut db, study, members).await?;
            let next = refused.map_or(StudyState::Running, |refusal| StudyState::Stopped {
                reason: refusal.into(),
            });
            store::change_state(&mut db, &study.id, next).await?;
            study.state = next;
        }
        db.commit().await?;
        study.start = Some(start);
        Ok(true)
    }

    async fn read_start(
        &self,
        study: &Study,
        roster: Verified<guild_protocol::Roster>,
    ) -> Result<Option<Start>> {
        let me = Identity::from(self.key);
        let Some(entry) = roster.entries.iter().find(|entry| entry.member == me) else {
            return Ok(None);
        };
        let own: Verified<Approval> =
            Verified::open(study.approval.as_ref().ok_or(Error::NotNow)?)?;
        if entry.approval != own.id() {
            return Err(Error::Contradiction("the start has another approval"));
        }
        let identities = roster.identities();
        // Others can send approvals that do not verify, or that arrived too late for the roster.
        let approvals: Vec<Verified<Approval>> = self
            .client
            .approvals(&study.id)
            .await?
            .iter()
            .filter_map(|approval| Verified::<Approval>::open(approval).ok())
            .filter(|approval| identities.contains(&approval.member))
            .collect();
        FrozenGroup::new(
            &self.group.charter,
            &study.list,
            study.proposal.clone(),
            &roster,
            approvals.clone(),
        )?;
        Ok(Some(Start { roster, approvals }))
    }

    // Totals.

    /// Checks a total that the server opened. It returns true when the study ended with it.
    async fn open(&self, study: &mut Study, frozen: &FrozenGroup, opened: Opened) -> Result<bool> {
        let mut db = self.store.read().await?;
        let counts = store::counts(&mut db, &study.id).await?;
        let attempt = self.store.attempt(&mut db, &study.id, opened.sum).await?;
        drop(db);
        if opened.sum.sum == Sum::Counts && counts.is_some() {
            return Ok(false);
        }
        let active = Active::new(frozen, counts, opened.sum, opened.assumed_lost)?;
        let checked = match self.check(study, &active, attempt.as_ref()).await {
            Ok(total) if active.basis.is_none() => self.keep_counts(study, &active, &total).await,
            Ok(total) => self.keep_result(study, &active, &total).await,
            Err(error) => Err(error),
        };
        match checked {
            Ok(()) => Ok(study.state.is_over()),
            // Nobody can repair a total, and another download gives the same bytes.
            Err(Error::Sum(_) | Error::Compute(_)) => {
                let reason = Failure::Damaged;
                self.change(study, StudyState::Failed { reason }).await?;
                Ok(true)
            }
            Err(error) => Err(error),
        }
    }

    async fn check(
        &self,
        study: &Study,
        active: &Active,
        attempt: Option<&AttemptState>,
    ) -> Result<CheckedTotal> {
        let session = &active.session;
        let waiting = active.waiting(attempt)?;
        let opening = self.client.take(&study.id, active.sum, "opening").await?;
        let opening = Opening::from_bytes(session, &opening)?;
        let mut check = waiting.check(session, &opening)?;
        for position in opening.contributors().iter() {
            let bytes = self
                .client
                .contribution(&study.id, active.sum, position)
                .await?;
            check.add(position, &Contribution::from_bytes(session, &bytes)?)?;
        }
        Ok(check.finish()?)
    }

    async fn keep_counts(
        &self,
        study: &Study,
        active: &Active,
        total: &CheckedTotal,
    ) -> Result<()> {
        // A total that no honest group can produce ends the study here.
        match select(&study.proposal.study, total.values(), 0) {
            Ok(_) | Err(ComputeError::TooFewOrganizations | ComputeError::NothingToEstimate) => {}
            Err(error) => return Err(error.into()),
        }
        let mut db = self.store.write().await?;
        let contributors = names(&active.session, total.contributors());
        store::add_count_list(&mut db, &study.id, active.sum, &contributors).await?;
        let counts = CountsTotal {
            basis: total.basis(),
            total: total.values().to_vec(),
        };
        store::add_counts(&mut db, &study.id, &counts).await?;
        db.commit().await?;
        Ok(())
    }

    async fn keep_result(
        &self,
        study: &mut Study,
        active: &Active,
        total: &CheckedTotal,
    ) -> Result<()> {
        let content = &study.proposal.study;
        let (_, selection) = active.basis.as_ref().ok_or(Error::NotNow)?;
        let mut db = self.store.write().await?;
        let snapshot = self.store.snapshot(&mut db, &study.id).await?;
        let release = active
            .release(study, &snapshot, total.contributors())
            .ok_or(Error::NotNow)?;
        // A record that contradicts itself would block every later study.
        release.check()?;
        let group = outcome(content, selection, total.values())?;
        let table = Table::new(content, snapshot.rows)?;
        let result = StudyResult {
            group,
            // An organization can have too few rows for a model of its own.
            own: own_outcome(content, &table).ok(),
        };
        self.store
            .add_release(&mut db, &study.id, active.sum, &release)
            .await?;
        self.store.set_result(&mut db, &study.id, &result).await?;
        store::change_state(&mut db, &study.id, StudyState::Done).await?;
        db.commit().await?;
        study.state = StudyState::Done;
        Ok(())
    }

    // Exchanges.

    async fn take_part(
        &self,
        study: &mut Study,
        frozen: &FrozenGroup,
        progress: Progress,
    ) -> Result<()> {
        let mut db = self.store.read().await?;
        let counts = store::counts(&mut db, &study.id).await?;
        drop(db);
        let active = Active::new(frozen, counts, progress.sum, progress.assumed_lost)?;
        let session = &active.session;
        let is_eligible = session
            .position(&Identity::from(self.key))
            .is_some_and(|position| session.eligible().contains(position));
        let mut db = self.store.write().await?;
        store::forget_before(&mut db, &study.id, active.sum).await?;
        db.commit().await?;
        if !is_eligible {
            return Ok(());
        }
        loop {
            let mut db = self.store.read().await?;
            // The person can stop at any moment. After that, only the refusal leaves.
            let (_, state, _) = store::study_state(&mut db, &study.id)
                .await?
                .ok_or(Error::Unknown)?;
            study.state = state;
            let attempt = self.store.attempt(&mut db, &study.id, active.sum).await?;
            drop(db);
            let Some(attempt) = attempt else {
                return Ok(());
            };
            let is_out = match attempt.stage {
                Stage::Refused => true,
                Stage::Waiting => attempt.sent || attempt.message.is_empty(),
                _ => false,
            };
            if matches!(study.state, StudyState::Stopped { .. }) && !is_out {
                let refused = Move {
                    from: attempt.stage,
                    to: Stage::Refused,
                    state: active.waiting(Some(&attempt))?.to_bytes().into(),
                    message: Vec::new(),
                };
                self.store_move(study, &active, refused).await?;
                continue;
            }
            if !self
                .send(study, &active, &attempt, progress.exchange)
                .await?
            {
                return Ok(());
            }
            let next = self
                .advance(study, &active, attempt, progress.exchange)
                .await?;
            let Some(next) = next else {
                return Ok(());
            };
            if !next {
                // Another program moved it. The next poll continues from there.
                return Ok(());
            }
        }
    }

    async fn store_move(&self, study: &Study, active: &Active, next: Move) -> Result<bool> {
        let mut db = self.store.write().await?;
        let moved = self.write_move(&mut db, study, active, &next).await?;
        db.commit().await?;
        Ok(moved)
    }

    /// Moves the attempt. It returns false when somebody else changed the attempt or the study since this worker read them.
    async fn write_move(
        &self,
        db: &mut sqlx::SqliteConnection,
        study: &Study,
        active: &Active,
        next: &Move,
    ) -> Result<bool> {
        let now = store::study_state(db, &study.id).await?;
        if now.is_none_or(|(_, state, _)| state != study.state) {
            return Ok(false);
        }
        self.store
            .advance(
                db,
                &study.id,
                active.sum,
                (next.from, next.to),
                &next.state,
                &next.message,
            )
            .await
    }

    /// Sends the message of the current stage, if the server does not have it. It returns false when it is too late, so this member is out of the attempt.
    async fn send(
        &self,
        study: &Study,
        active: &Active,
        attempt: &AttemptState,
        exchange: Exchange,
    ) -> Result<bool> {
        let Some(kind) = attempt.stage.message() else {
            return Ok(true);
        };
        let is_empty = attempt.message.is_empty() && kind != Message::Refusal;
        if attempt.sent || is_empty {
            return Ok(true);
        }
        // The answer of the server can be lost after the message arrived. The next request shows whether it did.
        let is_past = match kind {
            Message::Shares => exchange > Exchange::Share,
            Message::Contribution => exchange > Exchange::Contribute,
            _ => false,
        };
        if is_past {
            return Ok(true);
        }
        let in_time = match kind {
            Message::Shares => exchange == Exchange::Share,
            Message::Contribution => exchange == Exchange::Contribute,
            Message::Confirmation => exchange >= Exchange::Confirm,
            Message::Reveal => exchange == Exchange::Reveal,
            Message::Refusal => true,
        };
        if !in_time {
            return Ok(false);
        }
        let answer = self
            .client
            .give(&study.id, active.sum, kind, &attempt.message)
            .await;
        match answer {
            // The exchange ended a moment ago.
            Err(Error::Server(ServerError::NotNow)) if kind != Message::Refusal => {
                return Ok(false);
            }
            answer if kind == Message::Refusal => unless_definite(answer)?,
            answer => answer?,
        }
        let mut db = self.store.write().await?;
        store::set_message_sent(&mut db, &study.id, active.sum, attempt.stage).await?;
        db.commit().await?;
        Ok(true)
    }

    /// Goes to the next stage, when the exchange allows it. `None` means that there is nothing to do now.
    async fn advance(
        &self,
        study: &mut Study,
        active: &Active,
        attempt: AttemptState,
        exchange: Exchange,
    ) -> Result<Option<bool>> {
        let session = &active.session;
        match (attempt.stage, exchange) {
            (Stage::Prepared, Exchange::Share) => {
                let state = Prepared::from_bytes(&attempt.state)?;
                let (state, message) = state.share(self.key, session, &mut system_random())?;
                let next = Move {
                    from: Stage::Prepared,
                    to: Stage::Shared,
                    state: state.to_bytes(),
                    message: message.to_bytes(),
                };
                self.store_move(study, active, next).await.map(Some)
            }
            (Stage::Shared, Exchange::Contribute) => {
                let delivery = self.client.take(&study.id, active.sum, "delivery").await?;
                let delivery = Delivery::from_bytes(session, &delivery)?;
                self.contribute(study, active, &attempt, &delivery)
                    .await
                    .map(Some)
            }
            (Stage::Contributed, Exchange::Confirm | Exchange::Reveal) => {
                self.confirm(study, active, &attempt).await.map(Some)
            }
            (Stage::Confirmed, Exchange::Reveal) => {
                let list = self
                    .client
                    .take(&study.id, active.sum, "confirmations")
                    .await?;
                let list = Confirmations::from_bytes(session, &list)?;
                let (state, message) =
                    Confirmed::from_bytes(session, &attempt.state)?.reveal(session, &list)?;
                let next = Move {
                    from: Stage::Confirmed,
                    to: Stage::Waiting,
                    state: state.to_bytes().into(),
                    message: message.to_bytes().to_vec(),
                };
                self.store_move(study, active, next).await.map(Some)
            }
            _ => Ok(None),
        }
    }

    /// Protects the numbers of this organization, or stops when it sent other ones for the same question.
    ///
    /// This is the last moment for that check. The others can open a total with these numbers even when this member does not sign the list of contributors. The check, the record and the protected message are one transaction, so two studies cannot pass at the same time.
    async fn contribute(
        &self,
        study: &mut Study,
        active: &Active,
        attempt: &AttemptState,
        delivery: &Delivery,
    ) -> Result<bool> {
        let mut db = self.store.read().await?;
        let snapshot = self.store.snapshot(&mut db, &study.id).await?;
        drop(db);
        let content = &study.proposal.study;
        let table = Table::new(content, snapshot.rows)?;
        let numbers = match &active.basis {
            None => counts(content, &table)?,
            Some((_, selection)) => values(content, &table, selection)?,
        };
        let (state, message) = Shared::from_bytes(&attempt.state)?.contribute(
            self.key,
            &active.session,
            delivery,
            &numbers,
        )?;
        let next = Move {
            from: Stage::Shared,
            to: Stage::Contributed,
            state: state.to_bytes(),
            message: message.to_bytes(),
        };
        let origin = Origin {
            study: content.clone(),
            sources: snapshot.sources,
        };

        let mut db = self.store.write().await?;
        let allowed = self
            .store
            .check_sources(&mut db, &study.id, &origin.study, &origin.sources)
            .await?;
        if let Err(refusal) = allowed {
            let next = StudyState::Stopped {
                reason: refusal.into(),
            };
            store::change_state(&mut db, &study.id, next).await?;
            db.commit().await?;
            study.state = next;
            // The attempt did not move. The next round of the caller sends the refusal.
            return Ok(true);
        }
        if !self.write_move(&mut db, study, active, &next).await? {
            return Ok(false);
        }
        let numbers = Numbers {
            selection: active
                .basis
                .as_ref()
                .map(|(_, selection)| selection.clone()),
            numbers,
        };
        self.store
            .add_sent(&mut db, &study.id, active.sum, self.now, &origin, &numbers)
            .await?;
        db.commit().await?;
        Ok(true)
    }

    /// Signs the list of contributors, or refuses when the total would show too much. The check and the record are one transaction, and the signature leaves after it.
    async fn confirm(
        &self,
        study: &mut Study,
        active: &Active,
        attempt: &AttemptState,
    ) -> Result<bool> {
        let session = &active.session;
        let bytes = self
            .client
            .take(&study.id, active.sum, "contributors")
            .await?;
        let members = Members::from_bytes(&bytes, session.size())?;
        let state = Contributed::from_bytes(session, &attempt.state)?;
        let from = Stage::Contributed;
        let left_out = |to| Move {
            from,
            to,
            state: Waiting::without_signature(session).to_bytes().into(),
            message: Vec::new(),
        };
        let (state, message) = match state.confirm(self.key, session, members) {
            Ok(confirmed) => confirmed,
            // The own numbers came too late. The others can go on.
            Err(guild_secagg::Error::Absent) => {
                return self
                    .store_move(study, active, left_out(Stage::Waiting))
                    .await;
            }
            Err(error) => return Err(error.into()),
        };
        let mut db = self.store.write().await?;
        let stop = self.record(&mut db, study, active, members).await?;
        let next = if stop.is_some() {
            left_out(Stage::Refused)
        } else {
            Move {
                from,
                to: Stage::Confirmed,
                state: state.to_bytes(),
                message: message.to_bytes().to_vec(),
            }
        };
        let moved = self.write_move(&mut db, study, active, &next).await?;
        if !moved {
            return Ok(false);
        }
        if let Some(reason) = stop {
            let next = StudyState::Stopped { reason };
            store::change_state(&mut db, &study.id, next).await?;
            study.state = next;
        }
        db.commit().await?;
        Ok(true)
    }

    /// Checks a total against the history and adds it, or returns the reason to refuse.
    async fn record(
        &self,
        db: &mut sqlx::SqliteConnection,
        study: &Study,
        active: &Active,
        members: Members,
    ) -> Result<Option<Stop>> {
        let Some((basis, _)) = &active.basis else {
            let contributors = names(&active.session, members);
            let refused =
                counts_stop(self.store, db, study, Some(active.sum), &contributors).await?;
            if let Some(reason) = refused {
                return Ok(Some(reason.into()));
            }
            store::add_count_list(db, &study.id, active.sum, &contributors).await?;
            return Ok(None);
        };
        let snapshot = self.store.snapshot(db, &study.id).await?;
        let release = active
            .release(study, &snapshot, members)
            .ok_or(Error::NotNow)?;
        if let Err(reason) = store::check_missing(db, &study.id, &release.study).await? {
            return Ok(Some(reason.into()));
        }
        let earlier = self.store.releases(db).await?;
        if let Err(reason) = refusal(&earlier, &release) {
            return Ok(Some(reason.into()));
        }
        // The values also say who has data in the visible parts. A list that is equal to the counts of this study adds nothing to what these counts already show.
        let counted = names(&active.session, basis.basis.contributors());
        let mut counts = self.store.count_groups(db, None).await?;
        counts.retain(|group| group.contributors != counted);
        let earlier = counts.iter().map(CountGroup::known);
        let checked = members_refusal(
            earlier,
            &release.study,
            &release.sources,
            &release.contributors,
        );
        if let Err(reason) = checked {
            return Ok(Some(reason.into()));
        }
        self.store
            .add_release(db, &study.id, active.sum, &release)
            .await?;
        Ok(None)
    }
}
