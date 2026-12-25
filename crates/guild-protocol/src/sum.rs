use guild_compute::{ComputeError, Selection, count_length, value_bounds};
use guild_secagg::{Basis, Bounds, Terms};
use guild_study::Study;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ProposalId;

/// The two sums of a study.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sum {
    /// How many organizations have data in each part.
    Counts,
    /// The values of the parts that enough organizations have.
    Values,
}

/// A sum that loses too many members starts once more, with other keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Attempt {
    /// The first one.
    First,
    /// The last one.
    Second,
}

/// One attempt of one sum of a study.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SumId {
    /// The sum.
    pub sum: Sum,
    /// The attempt.
    pub attempt: Attempt,
}

impl SumId {
    /// Every sum that a study can need.
    pub const ALL: [Self; 4] = [
        Self::new(Sum::Counts, Attempt::First),
        Self::new(Sum::Counts, Attempt::Second),
        Self::new(Sum::Values, Attempt::First),
        Self::new(Sum::Values, Attempt::Second),
    ];

    /// Names an attempt.
    pub const fn new(sum: Sum, attempt: Attempt) -> Self {
        Self { sum, attempt }
    }

    /// The position in [`SumId::ALL`].
    pub const fn index(self) -> usize {
        let sum = match self.sum {
            Sum::Counts => 0,
            Sum::Values => 2,
        };
        match self.attempt {
            Attempt::First => sum,
            Attempt::Second => sum + 1,
        }
    }

    /// The context of the secure sum. The hash of the proposal already fixes the group, the version of its member list and the study.
    pub fn context(self, proposal: &ProposalId) -> [u8; 32] {
        let mut hasher = Sha256::new_with_prefix(b"federated-guild/sum-context/1\0");
        hasher.update(proposal.0);
        hasher.update([self.index() as u8]);
        hasher.finalize().into()
    }
}

/// The terms of the sum of the counts.
pub(crate) fn counts_terms(
    proposal: &ProposalId,
    study: &Study,
    attempt: Attempt,
) -> Result<Terms, ComputeError> {
    Ok(terms(
        SumId::new(Sum::Counts, attempt).context(proposal),
        study,
        None,
        vec![Bounds::COUNT; count_length(study)?],
    ))
}

/// The terms of the sum of the values.
///
/// The selection is not part of the context, because the keys are older than it. Two selections from the same counts are never different with the same length, and the length is part of the session.
pub(crate) fn values_terms(
    proposal: &ProposalId,
    study: &Study,
    attempt: Attempt,
    basis: Basis,
    selection: &Selection,
) -> Result<Terms, ComputeError> {
    let bounds = value_bounds(study, selection)?
        .into_iter()
        .map(Bounds::symmetric)
        .collect::<Result<_, _>>()
        .map_err(|_| ComputeError::TooLarge)?;
    Ok(terms(
        SumId::new(Sum::Values, attempt).context(proposal),
        study,
        Some(basis),
        bounds,
    ))
}

fn terms(context: [u8; 32], study: &Study, basis: Option<Basis>, bounds: Vec<Bounds>) -> Terms {
    let count = |number: u32| usize::try_from(number).unwrap_or(usize::MAX);
    Terms {
        context,
        basis,
        bounds,
        minimum_group: count(study.rules.min_group),
        minimum_contributors: count(study.rules.min_organizations),
    }
}

impl std::fmt::Display for SumId {
    /// Writes the part of an address that names the attempt.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sum = match self.sum {
            Sum::Counts => "counts",
            Sum::Values => "values",
        };
        let attempt = match self.attempt {
            Attempt::First => "first",
            Attempt::Second => "second",
        };
        write!(formatter, "{sum}/{attempt}")
    }
}

/// What a member sends in an attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Message {
    /// Encrypted pieces.
    Shares,
    /// Protected numbers.
    Contribution,
    /// The signature of the list of contributors.
    Confirmation,
    /// Pieces that open the total.
    Reveal,
    /// The member does not continue. It has no content and no reason.
    Refusal,
}

impl Message {
    /// Every kind.
    pub const ALL: [Self; 5] = [
        Self::Shares,
        Self::Contribution,
        Self::Confirmation,
        Self::Reveal,
        Self::Refusal,
    ];

    /// The part of an address that names it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Shares => "shares",
            Self::Contribution => "contribution",
            Self::Confirmation => "confirmation",
            Self::Reveal => "reveal",
            Self::Refusal => "refusal",
        }
    }
}
