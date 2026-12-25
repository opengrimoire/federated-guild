use crate::Error;

/// A set of members, by their position in the group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Members(u128);

impl Members {
    pub(crate) const BYTES: usize = 16;

    /// The set of all members of a group with this size.
    pub(crate) fn all(size: usize) -> Self {
        (0..size).collect()
    }

    /// Number of members.
    pub fn len(self) -> usize {
        self.0.count_ones() as usize
    }

    /// Whether the set has no members.
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Whether the member at a position is in the set.
    pub fn contains(self, position: usize) -> bool {
        bit(position).is_some_and(|bit| self.0 & bit != 0)
    }

    /// Adds a member. Returns whether it was new. A position that no group has is not added.
    pub fn insert(&mut self, position: usize) -> bool {
        let Some(bit) = bit(position) else {
            return false;
        };
        let new = self.0 & bit == 0;
        self.0 |= bit;
        new
    }

    /// Whether each member of this set is also in the other one.
    pub fn is_subset(self, other: Self) -> bool {
        self.0 & !other.0 == 0
    }

    /// The members of this set that are not in the other one.
    pub fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// The positions, from the lowest.
    pub fn iter(self) -> impl Iterator<Item = usize> {
        (0..u128::BITS as usize).filter(move |position| self.contains(*position))
    }

    /// The place of a member among the members of the set.
    pub(crate) fn rank(self, position: usize) -> Option<usize> {
        self.iter().position(|member| member == position)
    }

    /// Writes the set.
    pub fn to_bytes(self) -> [u8; 16] {
        self.0.to_be_bytes()
    }

    /// Reads a set for a group with this size.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Malformed`] when the length is wrong or somebody is outside the group.
    pub fn from_bytes(bytes: &[u8], size: usize) -> Result<Self, Error> {
        let set = Self(u128::from_be_bytes(
            bytes.try_into().map_err(|_| Error::Malformed)?,
        ));
        if set.is_subset(Self::all(size)) {
            Ok(set)
        } else {
            Err(Error::Malformed)
        }
    }
}

impl FromIterator<usize> for Members {
    fn from_iter<I: IntoIterator<Item = usize>>(positions: I) -> Self {
        let mut set = Self::default();
        for position in positions {
            set.insert(position);
        }
        set
    }
}

fn bit(position: usize) -> Option<u128> {
    1_u128.checked_shl(u32::try_from(position).ok()?)
}
