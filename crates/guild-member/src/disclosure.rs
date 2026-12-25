//! What left this computer for a study, in words that a person can check.

use guild_compute::{CellNumbers, Sources, describe};
use guild_protocol::{Attempt, Sum};
use guild_study::Study;
use serde::Serialize;

use crate::store::Sent;
use crate::{Error, Result};

/// The numbers of one sum that left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct SentSum {
    /// Whether they were counts or values.
    pub sum: Sum,
    /// The attempt.
    pub attempt: Attempt,
    /// When they left, in seconds since 1970.
    pub moment: i64,
    /// How many numbers they were.
    pub count: usize,
}

/// Everything that left this computer for one study, before its protection.
#[derive(Clone, Debug, Serialize)]
pub struct Disclosure {
    /// The exact study.
    pub study: Study,
    /// The local columns of the numbers.
    pub sources: Sources,
    /// Each sum that got numbers.
    pub sums: Vec<SentSum>,
    /// The numbers of each cell. A second attempt sends the same numbers again, for the same cells or fewer.
    pub cells: Vec<CellNumbers>,
}

/// Puts the sums of a study together. There is none when nothing left.
pub(crate) fn disclosure(sent: Vec<Sent>) -> Result<Option<Disclosure>> {
    const CHANGED: Error = Error::Broken("two attempts of a study sent different numbers");
    let sums = sent
        .iter()
        .map(|sent| SentSum {
            sum: sent.sum.sum,
            attempt: sent.sum.attempt,
            moment: sent.moment,
            count: sent.content.numbers.len(),
        })
        .collect();
    let mut sent = sent.into_iter();
    let Some(first) = sent.next() else {
        return Ok(None);
    };
    if first.sum.sum != Sum::Counts {
        return Err(Error::Broken("values left before their counts"));
    }
    let counts = first.content.numbers;
    let (study, sources) = (first.origin.study, first.origin.sources);
    let mut cells = describe(&study, &counts, None)?;
    for later in sent {
        if later.origin.study != study || later.origin.sources != sources {
            return Err(CHANGED);
        }
        let Some(selection) = &later.content.selection else {
            if later.content.numbers != counts {
                return Err(CHANGED);
            }
            continue;
        };
        let described = describe(&study, &counts, Some((selection, &later.content.numbers)))?;
        for (cell, new) in cells.iter_mut().zip(described) {
            match (&cell.values, new.values) {
                (Some(old), Some(new)) if *old != new => return Err(CHANGED),
                (None, Some(new)) => cell.values = Some(new),
                _ => {}
            }
        }
    }
    Ok(Some(Disclosure {
        study,
        sources,
        sums,
        cells,
    }))
}
