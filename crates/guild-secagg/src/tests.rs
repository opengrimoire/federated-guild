//! A small group that runs the protocol in memory, for the tests of what works and of what must fail.

mod attacks;
mod vectors;
mod works;

use std::collections::{BTreeMap, BTreeSet};

use chacha20::ChaCha20Rng;
use rand_core::{Rng, SeedableRng};

use crate::*;

pub(super) const CONTEXT: [u8; 32] = [7; 32];

pub(super) fn random(seed: u64) -> ChaCha20Rng {
    ChaCha20Rng::seed_from_u64(seed)
}

/// Identity keys in the order of the group.
pub(super) fn identity_keys(size: usize, rng: &mut ChaCha20Rng) -> Vec<SigningKey> {
    let mut keys: Vec<_> = (0..size)
        .map(|_| {
            let mut secret = [0; 32];
            rng.fill_bytes(&mut secret);
            SigningKey::from_bytes(&secret)
        })
        .collect();
    keys.sort_by_key(|key| Identity::from(key));
    keys
}

pub(super) fn allowed(keys: &[SigningKey]) -> BTreeSet<Identity> {
    keys.iter().map(Identity::from).collect()
}

pub(super) fn terms(size: usize, length: usize, bound: u128) -> Terms {
    Terms {
        context: CONTEXT,
        basis: None,
        bounds: vec![Bounds::symmetric(bound).unwrap(); length],
        minimum_group: size,
        minimum_contributors: MIN_CONTRIBUTORS,
    }
}

/// A group after exchange 1.
pub(super) struct Group {
    pub keys: Vec<SigningKey>,
    pub session: Session,
    pub states: Vec<Prepared>,
    pub rng: ChaCha20Rng,
}

pub(super) fn prepare(terms: Terms, keys: Vec<SigningKey>, mut rng: ChaCha20Rng) -> Group {
    let (states, messages): (Vec<_>, Vec<_>) = keys
        .iter()
        .map(|key| Prepared::new(key, terms.context, &mut rng))
        .unzip();
    let session = Session::new(terms, &allowed(&keys), messages).unwrap();
    Group {
        keys,
        session,
        states,
        rng,
    }
}

pub(super) fn group(terms: Terms, seed: u64) -> Group {
    let mut rng = random(seed);
    let keys = identity_keys(terms.minimum_group, &mut rng);
    prepare(terms, keys, rng)
}

/// A group after exchange 2.
pub(super) struct SharedGroup {
    pub keys: Vec<SigningKey>,
    pub session: Session,
    pub states: BTreeMap<usize, Shared>,
    pub shares: BTreeMap<usize, Shares>,
}

impl Group {
    /// Exchange 2, only with the members of the set.
    pub fn share(self, present: Members) -> SharedGroup {
        let Self {
            keys,
            session,
            states,
            mut rng,
        } = self;
        let mut after = BTreeMap::new();
        let mut shares = BTreeMap::new();
        for (position, state) in states.into_iter().enumerate() {
            if present.contains(position) {
                let (state, message) = state.share(&keys[position], &session, &mut rng).unwrap();
                after.insert(position, state);
                shares.insert(position, message);
            }
        }
        SharedGroup {
            keys,
            session,
            states: after,
            shares,
        }
    }
}

/// A group after exchange 3.
pub(super) struct ContributedGroup {
    pub keys: Vec<SigningKey>,
    pub session: Session,
    pub present: Members,
    pub states: BTreeMap<usize, Contributed>,
    pub contributions: BTreeMap<usize, Contribution>,
}

impl SharedGroup {
    pub fn present(&self) -> Members {
        self.shares.keys().copied().collect()
    }

    pub fn delivery(&self, receiver: usize) -> Delivery {
        deliver(&self.session, &self.shares, receiver).unwrap()
    }

    /// Exchange 3, only with the members of the set.
    pub fn contribute(mut self, contributors: Members, values: &[Vec<i128>]) -> ContributedGroup {
        let present = self.present();
        let mut states = BTreeMap::new();
        let mut contributions = BTreeMap::new();
        for position in contributors.iter() {
            let delivery = self.delivery(position);
            let state = self.states.remove(&position).unwrap();
            let (state, message) = state
                .contribute(
                    &self.keys[position],
                    &self.session,
                    &delivery,
                    &values[position],
                )
                .unwrap();
            states.insert(position, state);
            contributions.insert(position, message);
        }
        ContributedGroup {
            keys: self.keys,
            session: self.session,
            present,
            states,
            contributions,
        }
    }
}

/// A group after exchange 4.
pub(super) struct ConfirmedGroup {
    pub session: Session,
    pub present: Members,
    pub contributors: Members,
    pub states: BTreeMap<usize, Confirmed>,
    pub contributions: BTreeMap<usize, Contribution>,
    pub confirmations: Confirmations,
}

impl ContributedGroup {
    pub fn contributors(&self) -> Members {
        self.contributions.keys().copied().collect()
    }

    /// Exchange 4, only with the members of the set.
    pub fn confirm(mut self, signers: Members) -> ConfirmedGroup {
        let contributors = self.contributors();
        let mut states = BTreeMap::new();
        let mut signatures = Vec::new();
        for position in signers.iter() {
            let state = self.states.remove(&position).unwrap();
            let (state, signature) = state
                .confirm(&self.keys[position], &self.session, contributors)
                .unwrap();
            states.insert(position, state);
            signatures.push((position, signature));
        }
        ConfirmedGroup {
            session: self.session,
            present: self.present,
            contributors,
            states,
            contributions: self.contributions,
            confirmations: Confirmations::new(signatures).unwrap(),
        }
    }
}

/// A finished group.
pub(super) struct Finished {
    pub session: Session,
    pub waiting: BTreeMap<usize, Waiting>,
    pub contributions: BTreeMap<usize, Contribution>,
    pub reveals: BTreeMap<usize, Reveal>,
    pub opening: Result<Opening, Error>,
}

impl ConfirmedGroup {
    /// Exchange 5, only with the members of the set.
    pub fn reveal(mut self, revealers: Members) -> Finished {
        let mut waiting = BTreeMap::new();
        let mut reveals = BTreeMap::new();
        for position in revealers.iter() {
            let state = self.states.remove(&position).unwrap();
            let (state, reveal) = state.reveal(&self.session, &self.confirmations).unwrap();
            waiting.insert(position, state);
            reveals.insert(position, reveal);
        }
        let opening = recover(
            &self.session,
            self.present,
            self.contributors,
            self.confirmations,
            &reveals,
        );
        Finished {
            session: self.session,
            waiting,
            contributions: self.contributions,
            reveals,
            opening,
        }
    }
}

/// Calculates the total as a member or the server does it.
pub(super) fn check(
    waiting: &Waiting,
    session: &Session,
    opening: &Opening,
    contributions: &BTreeMap<usize, Contribution>,
) -> Result<CheckedTotal, Error> {
    let mut check = waiting.check(session, opening)?;
    for (position, contribution) in contributions {
        check.add(*position, contribution)?;
    }
    check.finish()
}

impl Finished {
    pub fn total(&self) -> Result<CheckedTotal, Error> {
        check(
            &Waiting::without_signature(&self.session),
            &self.session,
            self.opening.as_ref().map_err(|error| *error)?,
            &self.contributions,
        )
    }
}
