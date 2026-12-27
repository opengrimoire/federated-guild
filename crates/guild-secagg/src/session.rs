use std::collections::BTreeSet;

use sha2::Digest;

use crate::crypto::{Identity, Purpose};
use crate::messages::Reader;
use crate::terms::{Bounds, MAX_GROUP, Terms};
use crate::{Error, Keys, Members};

/// How many members can open a mask together: more than two thirds of the group. Fewer than one third can help the server.
pub fn threshold(size: usize) -> usize {
    size - size.div_ceil(3) + 1
}

/// The checked result of the first sum of a study, which fixes who can take part in the second one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Basis {
    pub(crate) hash: [u8; 32],
    pub(crate) group: [u8; 32],
    pub(crate) contributors: Members,
}

impl Basis {
    /// The contributors of the first sum.
    pub fn contributors(&self) -> Members {
        self.contributors
    }

    /// Writes the basis, so that a program can continue with the second sum after a restart.
    pub fn to_bytes(&self) -> Vec<u8> {
        [
            self.hash.as_slice(),
            &self.group,
            &self.contributors.to_bytes(),
        ]
        .concat()
    }

    /// Reads a basis that this program wrote. It proves nothing about a basis from somebody else.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong or a position is impossible.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader(bytes);
        let basis = Self {
            hash: reader.array()?,
            group: reader.array()?,
            contributors: reader.members(MAX_GROUP)?,
        };
        reader.end()?;
        Ok(basis)
    }
}

/// The public facts of one attempt with one frozen group.
#[derive(Clone, Debug)]
pub struct Session {
    hash: [u8; 32],
    terms: Terms,
    members: Vec<Keys>,
}

impl Session {
    /// Checks a frozen group. Both the server and each member call it with the same messages.
    ///
    /// `roster` has the identities that the administrator signed for this study. The group must be exactly this roster. If the server could leave somebody out, a small group with its helpers could open the numbers of one member.
    ///
    /// # Errors
    ///
    /// Returns the reason why the group is not acceptable.
    pub fn new(
        terms: Terms,
        roster: &BTreeSet<Identity>,
        mut members: Vec<Keys>,
    ) -> Result<Self, Error> {
        let size = members.len();
        if size > MAX_GROUP || size < terms.minimum_group {
            return Err(Error::Group);
        }
        terms.validate(size)?;
        members.sort_by_key(Keys::identity);
        if !members.iter().map(|keys| &keys.identity).eq(roster) {
            return Err(Error::Group);
        }
        let public: BTreeSet<_> = members
            .iter()
            .flat_map(|keys| [keys.share, keys.mask])
            .collect();
        if public.len() != 2 * size {
            return Err(Error::PublicKey);
        }
        for keys in &members {
            keys.verify(&terms.context)?;
        }
        if let Some(basis) = &terms.basis
            && (basis.group != group_hash(&members)
                || !basis.contributors.is_subset(Members::all(size)))
        {
            return Err(Error::Basis);
        }
        let session = Self {
            hash: session_hash(&terms, &members),
            terms,
            members,
        };
        if session.eligible().len() < session.quorum() {
            return Err(Error::TooFew);
        }
        Ok(session)
    }

    /// The name of this attempt.
    pub fn hash(&self) -> &[u8; 32] {
        &self.hash
    }

    /// Number of members in the frozen group.
    pub fn size(&self) -> usize {
        self.members.len()
    }

    /// Number of values in the sum.
    pub fn length(&self) -> usize {
        self.terms.bounds.len()
    }

    /// Number of members that can open a mask together.
    pub fn threshold(&self) -> usize {
        threshold(self.size())
    }

    /// The smallest number of members that exchanges 2 and 3 accept.
    pub fn quorum(&self) -> usize {
        self.threshold().max(self.terms.minimum_contributors)
    }

    /// The members that can take part: everybody, or the contributors of the first sum.
    pub fn eligible(&self) -> Members {
        self.terms
            .basis
            .map_or_else(|| Members::all(self.size()), |basis| basis.contributors)
    }

    /// The position of an organization in the group.
    pub fn position(&self, identity: &Identity) -> Option<usize> {
        self.members
            .binary_search_by_key(identity, Keys::identity)
            .ok()
    }

    /// The organizations of a set of members.
    pub fn identities(&self, members: Members) -> Vec<Identity> {
        members
            .iter()
            .filter_map(|position| self.members.get(position))
            .map(Keys::identity)
            .collect()
    }

    pub(crate) fn member(&self, position: usize) -> Result<&Keys, Error> {
        self.members.get(position).ok_or(Error::Group)
    }

    pub(crate) fn members(&self) -> &[Keys] {
        &self.members
    }

    pub(crate) fn context(&self) -> &[u8; 32] {
        &self.terms.context
    }

    pub(crate) fn bounds(&self) -> &[Bounds] {
        &self.terms.bounds
    }

    /// Checks a list of contributors against the members that sent pieces.
    pub(crate) fn check_contributors(
        &self,
        contributors: Members,
        present: Members,
    ) -> Result<(), Error> {
        if !present.is_subset(self.eligible()) || !contributors.is_subset(present) {
            return Err(Error::Contributors);
        }
        if contributors.len() < self.quorum() {
            return Err(Error::TooFew);
        }
        Ok(())
    }

    /// The basis that a checked total of this session gives to the next one.
    pub(crate) fn basis(&self, contributors: Members, total: &[i128]) -> Basis {
        let mut hasher = Purpose::Basis.hasher();
        hasher.update(self.hash);
        hasher.update(contributors.to_bytes());
        hasher.update(count(total.len()));
        for value in total {
            hasher.update(value.to_be_bytes());
        }
        Basis {
            hash: hasher.finalize().into(),
            group: group_hash(&self.members),
            contributors,
        }
    }
}

/// A count as it goes into a hash. All counts are under the limits of the protocol, so nothing is lost.
fn count(value: usize) -> [u8; 4] {
    (value as u32).to_be_bytes()
}

fn group_hash(members: &[Keys]) -> [u8; 32] {
    let mut hasher = Purpose::Group.hasher();
    hasher.update(count(members.len()));
    for keys in members {
        hasher.update(keys.identity.0);
    }
    hasher.finalize().into()
}

fn session_hash(terms: &Terms, members: &[Keys]) -> [u8; 32] {
    let mut hasher = Purpose::Session.hasher();
    hasher.update(terms.context);
    hasher.update(terms.basis.map_or([0; 32], |basis| basis.hash));
    hasher.update(count(terms.bounds.len()));
    for bounds in &terms.bounds {
        hasher.update(bounds.smallest.to_be_bytes());
        hasher.update(bounds.largest.to_be_bytes());
    }
    hasher.update(count(terms.minimum_group));
    hasher.update(count(terms.minimum_contributors));
    hasher.update(count(members.len()));
    hasher.update(count(threshold(members.len())));
    for keys in members {
        hasher.update(keys.identity.0);
        hasher.update(keys.mask);
        hasher.update(keys.share);
    }
    hasher.finalize().into()
}
