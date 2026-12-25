//! The states of a study, and the only code that decides the next one.
//!
//! It has no clock, no storage and no network. The caller gives the messages that arrived and the time.

use guild_protocol::{Attempt, Exchange, Failure, Sum, SumId};
use guild_secagg::Members;
use serde::{Deserialize, Serialize};

/// Where a study is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum State {
    /// The organizations approve, and the administrator has not started it.
    Open,
    /// The group is fixed.
    Running(Step),
    /// Both totals are open.
    Done,
    /// It ended without a result.
    Failed {
        /// Why.
        reason: Failure,
    },
}

/// One exchange of one attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// The sum and its attempt.
    pub sum: SumId,
    /// How many members of the counts the selection of a sum of values treats as absent.
    pub assumed_lost: u32,
    /// The exchange.
    pub exchange: Exchange,
    /// When it ends without the absent members, in seconds since 1970.
    pub due: i64,
}

impl State {
    /// The first step of an attempt.
    pub fn start(sum: SumId, assumed_lost: u32, due: i64) -> Self {
        Self::Running(Step {
            sum,
            assumed_lost,
            exchange: Exchange::Share,
            due,
        })
    }

    /// Whether nothing else can happen.
    pub fn is_over(&self) -> bool {
        matches!(self, Self::Done | Self::Failed { .. })
    }
}

/// The members that sent each message of an attempt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arrived {
    /// Encrypted pieces.
    pub shares: Members,
    /// Protected numbers.
    pub contributions: Members,
    /// Signatures of the list.
    pub confirmations: Members,
    /// Pieces that open the total.
    pub reveals: Members,
    /// Members that do not continue.
    pub refusals: Members,
}

/// How many members an attempt needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Needed {
    /// The members that can take part.
    pub eligible: Members,
    /// For the first two exchanges.
    pub quorum: usize,
    /// For the last two exchanges.
    pub threshold: usize,
}

/// What happens to a step now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// The step waits for more messages.
    Stay,
    /// The next exchange starts.
    Next(Exchange),
    /// There are enough pieces to open the total.
    Open,
    /// The attempt cannot finish.
    Fail(Failure),
}

/// Decides about a step.
pub fn next_move(step: &Step, needed: &Needed, arrived: &Arrived, now: i64) -> Move {
    let late = now >= step.due;
    match step.exchange {
        Exchange::Share => gather(
            needed.eligible,
            arrived.shares,
            arrived.refusals,
            needed.quorum,
            late,
            Exchange::Contribute,
        ),
        Exchange::Contribute => gather(
            arrived.shares,
            arrived.contributions,
            arrived.refusals,
            needed.quorum,
            late,
            Exchange::Confirm,
        ),
        // These two do not wait for everybody. The signatures of the threshold are enough, and a member that is slow can still send its own ones until the sum ends.
        Exchange::Confirm => enough(
            arrived,
            arrived.confirmations,
            needed.threshold,
            late,
            Move::Next(Exchange::Reveal),
        ),
        Exchange::Reveal => enough(arrived, arrived.reveals, needed.threshold, late, Move::Open),
    }
}

/// Waits for all expected members until the time ends, because each one makes the total better.
fn gather(
    expected: Members,
    arrived: Members,
    refused: Members,
    minimum: usize,
    late: bool,
    next: Exchange,
) -> Move {
    let waiting = expected.without(arrived).without(refused);
    let possible = arrived.len() + if late { 0 } else { waiting.len() };
    if possible < minimum {
        let without_refusals = arrived.len() + expected.without(arrived).len();
        let refused = without_refusals >= minimum && arrived.len() + waiting.len() < minimum;
        return Move::Fail(if refused {
            Failure::Refused
        } else {
            Failure::TooFewMembers
        });
    }
    if late || waiting.is_empty() {
        Move::Next(next)
    } else {
        Move::Stay
    }
}

fn enough(arrived: &Arrived, sent: Members, threshold: usize, late: bool, next: Move) -> Move {
    let refused = arrived.refusals.without(sent);
    if sent.len() >= threshold {
        next
    } else if arrived.contributions.without(refused).len() < threshold {
        Move::Fail(Failure::Refused)
    } else if late {
        Move::Fail(Failure::TooFewMembers)
    } else {
        Move::Stay
    }
}

/// What follows a failed attempt. `missing` counts the members of the counts that were absent in it.
pub fn after_failure(step: &Step, reason: Failure, missing: u32, due: i64) -> State {
    match step.sum.attempt {
        Attempt::First => {
            let assumed_lost = match step.sum.sum {
                Sum::Counts => 0,
                Sum::Values => missing,
            };
            State::start(SumId::new(step.sum.sum, Attempt::Second), assumed_lost, due)
        }
        Attempt::Second => State::Failed { reason },
    }
}

/// What happens to a study that nobody started.
pub fn overdue(approvals: u32, minimum: u32, approval_end: i64, grace: i64, now: i64) -> State {
    if now >= approval_end && approvals < minimum {
        State::Failed {
            reason: Failure::TooFewApprovals,
        }
    } else if now >= approval_end.saturating_add(grace) {
        State::Failed {
            reason: Failure::NotStarted,
        }
    } else {
        State::Open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DUE: i64 = 100;

    fn members(positions: &[usize]) -> Members {
        positions.iter().copied().collect()
    }

    fn step(exchange: Exchange) -> Step {
        Step {
            sum: SumId::new(Sum::Counts, Attempt::First),
            assumed_lost: 0,
            exchange,
            due: DUE,
        }
    }

    /// Six members, so the threshold is 5.
    fn six() -> Needed {
        Needed {
            eligible: Members::all(6),
            quorum: 5,
            threshold: 5,
        }
    }

    fn decide(exchange: Exchange, arrived: &Arrived, now: i64) -> Move {
        next_move(&step(exchange), &six(), arrived, now)
    }

    #[test]
    fn the_first_exchanges_wait_for_everybody_until_the_time_ends() {
        let five = Arrived {
            shares: Members::all(5),
            ..Arrived::default()
        };
        assert_eq!(decide(Exchange::Share, &five, DUE - 1), Move::Stay);
        let next = Move::Next(Exchange::Contribute);
        assert_eq!(decide(Exchange::Share, &five, DUE), next);
        let six = Arrived {
            shares: Members::all(6),
            ..Arrived::default()
        };
        assert_eq!(decide(Exchange::Share, &six, 0), next);
    }

    #[test]
    fn a_refusal_is_an_answer() {
        let arrived = Arrived {
            shares: Members::all(5),
            refusals: members(&[5]),
            ..Arrived::default()
        };
        assert_eq!(
            decide(Exchange::Share, &arrived, 0),
            Move::Next(Exchange::Contribute)
        );
    }

    #[test]
    fn too_many_refusals_end_an_attempt_at_once() {
        let arrived = Arrived {
            shares: Members::all(3),
            refusals: members(&[4, 5]),
            ..Arrived::default()
        };
        assert_eq!(
            decide(Exchange::Share, &arrived, 0),
            Move::Fail(Failure::Refused)
        );
        let arrived = Arrived {
            shares: Members::all(6),
            contributions: Members::all(6),
            refusals: members(&[4, 5]),
            ..Arrived::default()
        };
        assert_eq!(
            decide(Exchange::Confirm, &arrived, 0),
            Move::Fail(Failure::Refused)
        );
    }

    #[test]
    fn an_attempt_fails_when_too_many_are_away() {
        for exchange in [
            Exchange::Share,
            Exchange::Contribute,
            Exchange::Confirm,
            Exchange::Reveal,
        ] {
            let arrived = Arrived {
                shares: match exchange {
                    Exchange::Share => Members::all(4),
                    _ => Members::all(6),
                },
                contributions: match exchange {
                    Exchange::Share => Members::default(),
                    Exchange::Contribute => Members::all(4),
                    _ => Members::all(6),
                },
                confirmations: Members::all(4),
                reveals: Members::all(4),
                refusals: Members::default(),
            };
            assert_eq!(decide(exchange, &arrived, DUE - 1), Move::Stay);
            assert_eq!(
                decide(exchange, &arrived, DUE),
                Move::Fail(Failure::TooFewMembers)
            );
        }
    }

    #[test]
    fn the_threshold_is_enough_to_open_a_total() {
        let arrived = Arrived {
            shares: Members::all(6),
            contributions: Members::all(6),
            confirmations: Members::all(5),
            reveals: Members::all(5),
            refusals: members(&[0, 5]),
        };
        assert_eq!(
            decide(Exchange::Confirm, &arrived, 0),
            Move::Next(Exchange::Reveal)
        );
        assert_eq!(decide(Exchange::Reveal, &arrived, 0), Move::Open);
    }

    #[test]
    fn a_sum_has_two_attempts() {
        let values = |attempt| Step {
            sum: SumId::new(Sum::Values, attempt),
            ..step(Exchange::Contribute)
        };
        let second = after_failure(&values(Attempt::First), Failure::TooFewMembers, 2, 7);
        assert_eq!(
            second,
            State::start(SumId::new(Sum::Values, Attempt::Second), 2, 7)
        );
        assert_eq!(
            after_failure(&values(Attempt::Second), Failure::Refused, 2, 7),
            State::Failed {
                reason: Failure::Refused
            }
        );
    }

    #[test]
    fn a_study_that_nobody_starts_ends() {
        let failed = |reason| State::Failed { reason };
        assert_eq!(overdue(4, 5, 100, 50, 99), State::Open);
        assert_eq!(
            overdue(4, 5, 100, 50, 100),
            failed(Failure::TooFewApprovals)
        );
        assert_eq!(overdue(5, 5, 100, 50, 149), State::Open);
        assert_eq!(overdue(5, 5, 100, 50, 150), failed(Failure::NotStarted));
    }

    #[test]
    fn a_state_survives_its_text() {
        let states = [
            State::Open,
            State::start(SumId::new(Sum::Values, Attempt::Second), 3, 9),
            State::Done,
            State::Failed {
                reason: Failure::Damaged,
            },
        ];
        for state in states {
            let text = serde_json::to_string(&state).unwrap();
            assert_eq!(serde_json::from_str::<State>(&text).unwrap(), state);
        }
    }
}
