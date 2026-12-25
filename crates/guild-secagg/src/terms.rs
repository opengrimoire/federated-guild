use crate::{Basis, Error};

/// The largest group. The secret sharing allows 255 members, but nothing over this size was measured.
pub const MAX_GROUP: usize = 100;

/// The largest number of values in one sum.
pub const MAX_LENGTH: usize = 200_000;

/// The smallest number of contributors that a study can ask for.
pub const MIN_CONTRIBUTORS: usize = 3;

/// The smallest and the largest value that one member can give for one number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// The smallest value.
    pub smallest: i128,
    /// The largest value.
    pub largest: i128,
}

impl Bounds {
    /// A count of zero or one.
    pub const COUNT: Self = Self {
        smallest: 0,
        largest: 1,
    };

    /// Values with an absolute value up to `bound`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Terms`] when the bound does not fit in a signed number.
    pub fn symmetric(bound: u128) -> Result<Self, Error> {
        let largest = i128::try_from(bound).map_err(|_| Error::Terms)?;
        Ok(Self {
            smallest: -largest,
            largest,
        })
    }

    pub(crate) fn contain(&self, value: i128) -> bool {
        (self.smallest..=self.largest).contains(&value)
    }

    /// The bounds of the total of some members.
    pub(crate) fn times(&self, members: usize) -> Option<Self> {
        let members = i128::try_from(members).ok()?;
        Some(Self {
            smallest: self.smallest.checked_mul(members)?,
            largest: self.largest.checked_mul(members)?,
        })
    }
}

/// What all members agree on before a sum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terms {
    /// A hash that names the group, the version of its signed list, the study, the sum and the attempt.
    pub context: [u8; 32],
    /// The checked total of the first sum of the study, when this is the second one.
    pub basis: Option<Basis>,
    /// The bounds of each number. Their count is the length of the vector.
    pub bounds: Vec<Bounds>,
    /// The smallest group that the study accepts.
    pub minimum_group: usize,
    /// The smallest number of contributors that the study accepts.
    pub minimum_contributors: usize,
}

impl Terms {
    /// Checks the limits of the protocol, and that a total of `size` members always fits.
    pub(crate) fn validate(&self, size: usize) -> Result<(), Error> {
        let valid = (1..=MAX_LENGTH).contains(&self.bounds.len())
            && self.minimum_contributors >= MIN_CONTRIBUTORS
            && self.minimum_contributors <= self.minimum_group
            && self.minimum_group <= MAX_GROUP
            && self
                .bounds
                .iter()
                .all(|bounds| bounds.smallest <= bounds.largest && bounds.times(size).is_some());
        if valid { Ok(()) } else { Err(Error::Terms) }
    }
}
