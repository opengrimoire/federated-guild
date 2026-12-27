//! The part of the server. It works on stored messages, so a restart loses nothing.

use std::collections::BTreeMap;

use crate::crypto::{Secret, combine, public_key};
use crate::messages::{Confirmations, Delivery, Reveal, Shares};
use crate::opening::Opening;
use crate::{Error, Members, Session};

/// The pieces that the members addressed to one receiver.
///
/// # Errors
///
/// Returns [`Error::TooFew`] when too few members sent pieces, and [`Error::Group`] when a sender or the receiver cannot take part.
pub fn deliver(
    session: &Session,
    shares: &BTreeMap<usize, Shares>,
    receiver: usize,
) -> Result<Delivery, Error> {
    let present: Members = shares.keys().copied().collect();
    if !present.is_subset(session.eligible()) || !present.contains(receiver) {
        return Err(Error::Group);
    }
    if present.len() < session.quorum() {
        return Err(Error::TooFew);
    }
    let mut delivery = Delivery {
        senders: Members::default(),
        pieces: Vec::with_capacity(present.len() - 1),
    };
    for (sender, shares) in shares.iter().filter(|(sender, _)| **sender != receiver) {
        let piece = shares.piece(*sender, receiver).ok_or(Error::Malformed)?;
        delivery.senders.insert(*sender);
        delivery.pieces.push(*piece);
    }
    Ok(delivery)
}

/// Recovers the secrets that open the total. `present` has the members that sent pieces, and `reveals` the messages of exchange 5.
///
/// # Errors
///
/// Returns [`Error::TooFew`] when too few members revealed their pieces, and [`Error::Damaged`] when somebody sent a wrong one.
pub fn recover(
    session: &Session,
    present: Members,
    contributors: Members,
    confirmations: Confirmations,
    reveals: &BTreeMap<usize, Reveal>,
) -> Result<Opening, Error> {
    session.check_contributors(contributors, present)?;
    confirmations.verify(session, present, contributors)?;
    let usable: Vec<(usize, &Reveal)> = reveals
        .iter()
        .filter(|(sender, reveal)| {
            contributors.contains(**sender)
                && reveal.present == present
                && reveal.pieces.len() == present.len()
        })
        .map(|(sender, reveal)| (*sender, reveal))
        .take(session.threshold())
        .collect();
    let mut seeds = Vec::with_capacity(contributors.len());
    let mut masks = Vec::new();
    for (index, owner) in present.iter().enumerate() {
        let pieces: Vec<(usize, Secret)> = usable
            .iter()
            .map(|(sender, reveal)| (*sender, reveal.pieces[index].clone()))
            .collect();
        let secret = combine(&pieces, session.threshold())?;
        if contributors.contains(owner) {
            seeds.push(secret);
        } else if public_key(&secret) == session.member(owner)?.mask {
            masks.push(secret);
        } else {
            return Err(Error::Damaged);
        }
    }
    Ok(Opening {
        present,
        contributors,
        confirmations,
        seeds,
        masks,
    })
}
