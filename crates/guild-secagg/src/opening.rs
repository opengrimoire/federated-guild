use zeroize::Zeroizing;

use crate::crypto::{SECRET, Secret, Sign, apply_mask, own_mask_key, pair_mask_key, public_key};
use crate::member::pair_sign;
use crate::messages::{Confirmations, Contribution, Reader};
use crate::{Basis, Error, Members, Session};

/// What the server publishes to the group after exchange 5, so that everybody can calculate the total. The contributions travel apart from it.
#[derive(Clone, PartialEq, Eq)]
pub struct Opening {
    pub(crate) present: Members,
    pub(crate) contributors: Members,
    pub(crate) confirmations: Confirmations,
    /// The seed of the own mask of each contributor.
    pub(crate) seeds: Vec<Secret>,
    /// The mask secret of each member that left before its contribution.
    pub(crate) masks: Vec<Secret>,
}

impl std::fmt::Debug for Opening {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Opening")
            .field("present", &self.present)
            .field("contributors", &self.contributors)
            .finish_non_exhaustive()
    }
}

impl Opening {
    /// The members whose numbers are in the total.
    pub fn contributors(&self) -> Members {
        self.contributors
    }

    /// Writes the message.
    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        let confirmations = self.confirmations.to_bytes();
        let secrets = self.seeds.len() + self.masks.len();
        let mut bytes = Zeroizing::new(Vec::with_capacity(
            2 * Members::BYTES + confirmations.len() + secrets * SECRET,
        ));
        bytes.extend_from_slice(&self.present.to_bytes());
        bytes.extend_from_slice(&self.contributors.to_bytes());
        bytes.extend_from_slice(&confirmations);
        for secret in self.seeds.iter().chain(&self.masks) {
            bytes.extend_from_slice(secret.as_ref());
        }
        bytes
    }

    /// Reads the message. Only an [`OpeningCheck`] says whether it is correct.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong or somebody is outside the group.
    pub fn from_bytes(session: &Session, bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader(bytes);
        let present = reader.members(session.size())?;
        let contributors = reader.members(session.size())?;
        let confirmations = Confirmations::read(&mut reader, session.size())?;
        let seeds = reader.secrets(contributors.len())?;
        let masks = reader.secrets(present.without(contributors).len())?;
        reader.end()?;
        Ok(Self {
            present,
            contributors,
            confirmations,
            seeds,
            masks,
        })
    }
}

/// Calculates the total from an opening and the contributions, one contribution at a time.
pub struct OpeningCheck<'a> {
    session: &'a Session,
    opening: &'a Opening,
    added: Members,
    total: Vec<u128>,
}

impl<'a> OpeningCheck<'a> {
    pub(crate) fn new(session: &'a Session, opening: &'a Opening) -> Result<Self, Error> {
        let left = opening.present.without(opening.contributors);
        session.check_contributors(opening.contributors, opening.present)?;
        opening
            .confirmations
            .verify(session, opening.present, opening.contributors)?;
        if opening.seeds.len() != opening.contributors.len() || opening.masks.len() != left.len() {
            return Err(Error::Malformed);
        }
        for (position, secret) in left.iter().zip(&opening.masks) {
            if public_key(secret) != session.member(position)?.mask {
                return Err(Error::Damaged);
            }
        }
        Ok(Self {
            session,
            opening,
            added: Members::default(),
            total: vec![0; session.length()],
        })
    }

    /// Adds the contribution of the member at a position, without its masks.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Contributors`] when this member is not in the list or was added before, [`Error::Signature`] when the member did not send this contribution, and [`Error::Damaged`] when the opening has another seed for its own mask.
    pub fn add(&mut self, position: usize, contribution: &Contribution) -> Result<(), Error> {
        let rank = self
            .opening
            .contributors
            .rank(position)
            .ok_or(Error::Contributors)?;
        contribution.verify(self.session, position)?;
        let seed = &self.opening.seeds[rank];
        if !contribution.has_seed(self.session, position, seed)? {
            return Err(Error::Damaged);
        }
        if !self.added.insert(position) {
            return Err(Error::Contributors);
        }
        contribution.add_to(&mut self.total);

        let hash = self.session.hash();
        let own = self.session.member(position)?;
        let mask = own_mask_key(hash, seed, &own.identity);
        apply_mask(&mut self.total, &mask, Sign::Subtract);
        let left = self.opening.present.without(self.opening.contributors);
        for (other, secret) in left.iter().zip(&self.opening.masks) {
            let other = self.session.member(other)?;
            let mask = pair_mask_key(hash, secret, &own.mask, &own.identity, &other.identity)?;
            // The member that left uses the opposite sign, so its sign removes the mask.
            apply_mask(
                &mut self.total,
                &mask,
                pair_sign(&other.identity, &own.identity),
            );
        }
        Ok(())
    }

    /// Checks that every contribution was added and that the total is possible.
    ///
    /// # Errors
    ///
    /// Returns [`Error::TooFew`] when a contribution is missing, and [`Error::Damaged`] when a number is outside the bounds of the total.
    pub fn finish(self) -> Result<CheckedTotal, Error> {
        let contributors = self.opening.contributors;
        if self.added != contributors {
            return Err(Error::TooFew);
        }
        let values: Vec<i128> = self.total.iter().map(|value| value.cast_signed()).collect();
        let possible = values
            .iter()
            .zip(self.session.bounds())
            .all(|(value, bounds)| {
                bounds
                    .times(contributors.len())
                    .is_some_and(|bounds| bounds.contain(*value))
            });
        if !possible {
            return Err(Error::Damaged);
        }
        Ok(CheckedTotal {
            basis: self.session.basis(contributors, &values),
            values,
        })
    }
}

/// A total that this computer calculated itself. Nothing else makes one, so the disclosure rules never see a number that the server only claims.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedTotal {
    values: Vec<i128>,
    basis: Basis,
}

impl CheckedTotal {
    /// The total of each number.
    pub fn values(&self) -> &[i128] {
        &self.values
    }

    /// The members whose numbers are in the total.
    pub fn contributors(&self) -> Members {
        self.basis.contributors
    }

    /// What the second sum of the study starts from.
    pub fn basis(&self) -> Basis {
        self.basis
    }
}
