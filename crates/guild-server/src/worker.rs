//! The only owner of the steps of a study. The requests store messages, and this part decides what they change.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use guild_compute::{select, still_enough};
use guild_protocol::{Exchange, Failure, Message, Opened, ProposalId, Sum, SumId};
use guild_secagg::{Contribution, Members, Opening, Reveal, Waiting, recover};
use sqlx::SqliteConnection;
use tokio::sync::mpsc;

use crate::lifecycle::{Arrived, Move, Needed, State, Step, after_failure, next_move, overdue};
use crate::limits::lock;
use crate::service::{Active, Service, calculate, read_confirmations};
use crate::store::{Study, Total};
use crate::{Error, Result, store};

const DAY: i64 = 24 * 60 * 60;
/// The numbers of a total, its opening and the basis of the next sum.
type Checked = (Vec<i128>, Vec<u8>, Vec<u8>);
/// How often the server looks for exchanges whose time ended.
const TICK: Duration = Duration::from_secs(1);

fn size(members: Members) -> u32 {
    u32::try_from(members.len()).unwrap_or(u32::MAX)
}

/// How many members of the counts are away in an attempt of the values. A successful attempt can never lose more than the quorum allows, so a larger number would hide cells for nothing.
fn missing(active: &Active, step: &Step, arrived: &Arrived) -> u32 {
    let sent = match step.exchange {
        Exchange::Share => arrived.shares,
        Exchange::Contribute | Exchange::Confirm | Exchange::Reveal => arrived.contributions,
    };
    let eligible = active.session.eligible();
    let most = eligible.len().saturating_sub(active.session.quorum());
    size(eligible.without(sent)).min(u32::try_from(most).unwrap_or(u32::MAX))
}

impl Service {
    /// Works until the program ends.
    pub async fn run(&self, report: impl Fn(&Error)) {
        loop {
            if let Err(error) = self.work().await {
                report(&error);
            }
            tokio::select! {
                () = self.wake.notified() => {}
                () = tokio::time::sleep(TICK) => {}
            }
        }
    }

    /// Moves every study that can move now.
    ///
    /// # Errors
    ///
    /// Returns the last error. A study with an error does not stop the other ones.
    pub async fn work(&self) -> Result<()> {
        let mut db = self.pool.acquire().await?;
        let due = store::due_studies(&mut db, self.now()).await?;
        drop(db);
        lock(&self.changed).extend(due);
        let mut result = Ok(());
        loop {
            let studies = std::mem::take(&mut *lock(&self.changed));
            if studies.is_empty() {
                break;
            }
            for study in studies {
                if let Err(error) = self.advance(&study).await {
                    result = Err(error);
                }
            }
        }
        if self.dirty_log.load(Ordering::Relaxed) && store::forget_deleted(&self.pool).await? {
            self.dirty_log.store(false, Ordering::Relaxed);
        }
        result
    }

    /// Moves one study as far as possible.
    async fn advance(&self, proposal: &ProposalId) -> Result<()> {
        loop {
            let mut db = self.pool.acquire().await?;
            let Some(study) = store::study(&mut db, proposal).await? else {
                return Ok(());
            };
            let moved = match study.state {
                State::Open => {
                    drop(db);
                    self.close_approval(&study).await?;
                    false
                }
                State::Running(step) => {
                    let active = self
                        .active(&mut db, &study, step.sum, step.assumed_lost)
                        .await?;
                    drop(db);
                    self.advance_sum(&study, step, active).await?
                }
                State::Done | State::Failed { .. } => {
                    drop(db);
                    self.forget(proposal).await?;
                    false
                }
            };
            if !moved {
                return Ok(());
            }
        }
    }

    async fn close_approval(&self, study: &Study) -> Result<()> {
        let mut db = self.write().await?;
        let still = store::study(&mut db, &study.id).await?;
        let Some(document) = store::proposal(&mut db, &study.id).await? else {
            return Ok(());
        };
        if still.is_none_or(|still| still.state != State::Open) {
            return Ok(());
        }
        let proposal = self.read_proposal(&mut db, &document).await?;
        let approvals = store::count_approvals(&mut db, &study.id).await?;
        let grace = i64::from(self.limits.start_days) * DAY;
        let (end, now) = (proposal.approval_end, self.now());
        if now < end {
            return Ok(());
        }
        let state = overdue(approvals, proposal.study.rules.min_group, end, grace, now);
        let due = (!state.is_over()).then(|| end.saturating_add(grace));
        store::set_state(&mut db, &study.id, &state, due).await?;
        Ok(db.commit().await?)
    }

    /// Deletes the content of a study that is over, when its time ended or nobody needs it.
    async fn forget(&self, proposal: &ProposalId) -> Result<()> {
        let mut db = self.write().await?;
        if !store::due_studies(&mut db, self.now())
            .await?
            .contains(proposal)
        {
            return Ok(());
        }
        store::purge(&mut db, proposal).await?;
        db.commit().await?;
        self.dirty_log.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// Stores a new state with the time of its next look.
    async fn enter(
        &self,
        db: &mut SqliteConnection,
        proposal: &ProposalId,
        state: &State,
    ) -> Result<()> {
        let due = match state {
            State::Running(step) => step.due,
            _ => self
                .now()
                .saturating_add(i64::from(self.limits.retention_days) * DAY),
        };
        store::set_state(db, proposal, state, Some(due)).await
    }

    /// Decides about one step. Returns whether the study moved.
    async fn advance_sum(&self, study: &Study, step: Step, active: Arc<Active>) -> Result<bool> {
        let mut db = self.write().await?;
        if store::study(&mut db, &study.id).await?.as_ref() != Some(study) {
            return Ok(true);
        }
        let arrived = store::arrived(&mut db, &study.id, step.sum).await?;
        let needed = Needed {
            eligible: active.session.eligible(),
            quorum: active.session.quorum(),
            threshold: active.session.threshold(),
        };
        let due = self
            .now()
            .saturating_add(i64::from(active.proposal.exchange_seconds));
        let reason = match next_move(&step, &needed, &arrived, self.now()) {
            Move::Stay => return Ok(false),
            Move::Open => {
                drop(db);
                return self.open_total(study, step, active, arrived).await;
            }
            Move::Next(exchange) => {
                if exchange != Exchange::Confirm || enough(&active, &step, &arrived) {
                    let state = State::Running(Step {
                        exchange,
                        due,
                        ..step
                    });
                    self.enter(&mut db, &study.id, &state).await?;
                    db.commit().await?;
                    return Ok(true);
                }
                Failure::TooFewMembers
            }
            Move::Fail(reason) => reason,
        };
        self.fail(&mut db, study, &step, reason, &active, &arrived)
            .await?;
        db.commit().await?;
        self.dirty_log.store(true, Ordering::Relaxed);
        Ok(true)
    }

    /// Ends an attempt, and starts the next one when there is one. The messages of a failed attempt disappear at once.
    async fn fail(
        &self,
        db: &mut SqliteConnection,
        study: &Study,
        step: &Step,
        reason: Failure,
        active: &Active,
        arrived: &Arrived,
    ) -> Result<()> {
        store::remove_attempt(db, &study.id, step.sum).await?;
        let due = self
            .now()
            .saturating_add(i64::from(active.proposal.exchange_seconds));
        let mut state = after_failure(step, reason, missing(active, step, arrived), due);
        if let (State::Running(next), Some(first)) = (state, &active.first)
            && select(&active.proposal.study, &first.counts, next.assumed_lost).is_err()
        {
            state = State::Failed {
                reason: Failure::NothingVisible,
            };
        }
        self.enter(db, &study.id, &state).await
    }

    /// Opens a total, checks it like a member, and continues with the study.
    async fn open_total(
        &self,
        study: &Study,
        step: Step,
        active: Arc<Active>,
        arrived: Arrived,
    ) -> Result<bool> {
        let checked = self.check_total(study, step, &active, &arrived).await?;
        let mut db = self.write().await?;
        if store::study(&mut db, &study.id).await?.as_ref() != Some(study) {
            return Ok(true);
        }
        match checked {
            None => {
                self.fail(&mut db, study, &step, Failure::Damaged, &active, &arrived)
                    .await?;
            }
            Some((values, opening, basis)) => {
                let counts = matches!(step.sum.sum, Sum::Counts).then_some(values);
                let state = match &counts {
                    None => State::Done,
                    Some(counts) if select(&active.proposal.study, counts, 0).is_ok() => {
                        let due = self
                            .now()
                            .saturating_add(i64::from(active.proposal.exchange_seconds));
                        State::start(
                            SumId::new(Sum::Values, guild_protocol::Attempt::First),
                            0,
                            due,
                        )
                    }
                    Some(_) => State::Failed {
                        reason: Failure::NothingVisible,
                    },
                };
                let total = Total {
                    opened: Opened {
                        sum: step.sum,
                        assumed_lost: step.assumed_lost,
                    },
                    opening,
                    basis,
                    counts,
                };
                store::add_total(&mut db, &study.id, &total).await?;
                store::keep_contributions(&mut db, &study.id, step.sum).await?;
                self.enter(&mut db, &study.id, &state).await?;
            }
        }
        db.commit().await?;
        self.dirty_log.store(true, Ordering::Relaxed);
        Ok(true)
    }

    /// Recovers a total and adds the contributions one by one, so that only one is in memory. Returns nothing when a member sent something wrong.
    async fn check_total(
        &self,
        study: &Study,
        step: Step,
        active: &Arc<Active>,
        arrived: &Arrived,
    ) -> Result<Option<Checked>> {
        let mut db = self.pool.acquire().await?;
        let confirmations = store::messages(&mut db, &study.id, step.sum, Message::Confirmation);
        let confirmations = read_confirmations(&confirmations.await?)?;
        let reveals = store::messages(&mut db, &study.id, step.sum, Message::Reveal).await?;
        let session = Arc::clone(active);
        let arrived = *arrived;
        let opening = calculate(move || -> Result<Opening, guild_secagg::Error> {
            let reveals = reveals
                .iter()
                .map(|(sender, body)| Ok((*sender, Reveal::from_bytes(&session.session, body)?)))
                .collect::<Result<BTreeMap<_, _>, guild_secagg::Error>>()?;
            recover(
                &session.session,
                arrived.shares,
                arrived.contributions,
                confirmations,
                &reveals,
            )
        })
        .await?;
        let Ok(opening) = opening else {
            return Ok(None);
        };
        let (sender, mut receiver) = mpsc::channel::<(usize, Vec<u8>)>(1);
        let session = Arc::clone(active);
        let check = tokio::task::spawn_blocking(move || -> Result<Checked, guild_secagg::Error> {
            let session = &session.session;
            let mut check = Waiting::without_signature(session).check(session, &opening)?;
            while let Some((position, body)) = receiver.blocking_recv() {
                check.add(position, &Contribution::from_bytes(session, &body)?)?;
            }
            let total = check.finish()?;
            Ok((
                total.values().to_vec(),
                opening.to_bytes().to_vec(),
                total.basis().to_bytes(),
            ))
        });
        for position in arrived.contributions.iter() {
            let body = store::message(
                &mut db,
                &study.id,
                step.sum,
                Message::Contribution,
                position,
            )
            .await?
            .ok_or(Error::Broken("a contribution is missing"))?;
            // The check stopped early because of a wrong message, and its result says so.
            if sender.send((position, body)).await.is_err() {
                break;
            }
        }
        drop(sender);
        Ok(check.await.map_err(|_| Error::Stopped)?.ok())
    }
}

/// Whether each visible part keeps enough organizations without the members that left after the counts.
fn enough(active: &Active, step: &Step, arrived: &Arrived) -> bool {
    active.first.as_ref().is_none_or(|first| {
        let lost = size(first.contributors.without(arrived.contributions)).max(step.assumed_lost);
        still_enough(
            &active.proposal.study,
            &first.counts,
            lost,
            &first.selection,
        )
    })
}
