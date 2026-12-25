use std::time::Instant;

use proptest::prelude::*;

use super::*;

/// The members that stay after an exchange. The numbers choose who leaves, and at least `minimum` members stay.
fn some_leave(members: Members, minimum: usize, leave: &[usize]) -> Members {
    let mut left = members;
    for choice in leave {
        if left.len() > minimum {
            let gone = left.iter().nth(choice % left.len()).unwrap();
            left = left.without([gone].into_iter().collect());
        }
    }
    left
}

fn plain_sum(values: &[Vec<i128>], contributors: Members) -> Vec<i128> {
    let length = values[0].len();
    (0..length)
        .map(|index| {
            contributors
                .iter()
                .map(|member| values[member][index])
                .sum()
        })
        .collect()
}

fn random_values(size: usize, length: usize, bound: i128, rng: &mut ChaCha20Rng) -> Vec<Vec<i128>> {
    (0..size)
        .map(|_| {
            (0..length)
                .map(|_| i128::from(rng.next_u64()) % (2 * bound + 1) - bound)
                .collect()
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn the_total_is_the_plain_sum_with_members_lost_at_each_exchange(
        size in 3_usize..14,
        length in 1_usize..300,
        seed in any::<u64>(),
        leave in prop::collection::vec(prop::collection::vec(any::<usize>(), 0..3), 4),
    ) {
        let bound = 1_000_000_007;
        let group = group(terms(size, length, bound), seed);
        let (quorum, threshold) = (group.session.quorum(), group.session.threshold());
        let values = random_values(size, length, bound.cast_signed(), &mut random(seed ^ 1));

        let present = some_leave(Members::all(size), quorum, &leave[0]);
        let contributors = some_leave(present, quorum, &leave[1]);
        let signers = some_leave(contributors, threshold, &leave[2]);
        let revealers = some_leave(signers, threshold, &leave[3]);

        let finished = group
            .share(present)
            .contribute(contributors, &values)
            .confirm(signers)
            .reveal(revealers);
        let total = finished.total().unwrap();
        prop_assert_eq!(total.values(), plain_sum(&values, contributors));
        prop_assert_eq!(total.contributors(), contributors);

        // Each member gets the same result from its own state.
        for waiting in finished.waiting.values() {
            let own = check(
                waiting,
                &finished.session,
                finished.opening.as_ref().unwrap(),
                &finished.contributions,
            );
            prop_assert_eq!(own.as_ref(), Ok(&total));
        }
    }

    #[test]
    fn messages_and_states_survive_storage(size in 3_usize..8, seed in any::<u64>()) {
        let everybody = Members::all(size);
        let mut group = group(terms(size, 2, 9), seed);
        group.states = group
            .states
            .iter()
            .map(|state| Prepared::from_bytes(&state.to_bytes()).unwrap())
            .collect();
        for keys in group.session.members() {
            prop_assert_eq!(&Keys::from_bytes(&keys.to_bytes()).unwrap(), keys);
        }

        let mut shared = group.share(everybody);
        shared.states = shared
            .states
            .iter()
            .map(|(position, state)| (*position, Shared::from_bytes(&state.to_bytes()).unwrap()))
            .collect();
        for shares in shared.shares.values() {
            let read = Shares::from_bytes(&shared.session, &shares.to_bytes()).unwrap();
            prop_assert_eq!(&read, shares);
        }
        let delivery = shared.delivery(0);
        let read = Delivery::from_bytes(&shared.session, &delivery.to_bytes()).unwrap();
        prop_assert_eq!(read, delivery);

        let mut contributed = shared.contribute(everybody, &vec![vec![-9, 9]; size]);
        let session = contributed.session.clone();
        contributed.states = contributed
            .states
            .iter()
            .map(|(position, state)| {
                let state = Contributed::from_bytes(&session, &state.to_bytes()).unwrap();
                (*position, state)
            })
            .collect();
        for contribution in contributed.contributions.values() {
            let read = Contribution::from_bytes(&session, &contribution.to_bytes()).unwrap();
            prop_assert_eq!(&read, contribution);
        }

        let mut confirmed = contributed.confirm(everybody);
        confirmed.states = confirmed
            .states
            .iter()
            .map(|(position, state)| {
                let state = Confirmed::from_bytes(&session, &state.to_bytes()).unwrap();
                (*position, state)
            })
            .collect();
        let read = Confirmations::from_bytes(&session, &confirmed.confirmations.to_bytes()).unwrap();
        prop_assert_eq!(&read, &confirmed.confirmations);

        let mut finished = confirmed.reveal(everybody);
        for reveal in finished.reveals.values() {
            let read = Reveal::from_bytes(&session, &reveal.to_bytes()).unwrap();
            prop_assert_eq!(&read, reveal);
        }
        for waiting in finished.waiting.values() {
            let read = Waiting::from_bytes(&session, &waiting.to_bytes()).unwrap();
            prop_assert_eq!(&read, waiting);
        }
        let opening = finished.opening.unwrap();
        let read = Opening::from_bytes(&session, &opening.to_bytes()).unwrap();
        prop_assert_eq!(&read, &opening);
        finished.opening = Ok(read);
        let size = i128::try_from(size).unwrap();
        let total = finished.total().unwrap();
        prop_assert_eq!(total.values(), [-9 * size, 9 * size]);
    }
}

#[test]
fn the_largest_values_do_not_wrap() {
    let bound = (i128::MAX / 5).cast_unsigned();
    let everybody = Members::all(5);
    let values = vec![vec![bound.cast_signed(), -bound.cast_signed()]; 5];
    let finished = group(terms(5, 2, bound), 1)
        .share(everybody)
        .contribute(everybody, &values)
        .confirm(everybody)
        .reveal(everybody);
    let largest = 5 * bound.cast_signed();
    assert_eq!(finished.total().unwrap().values(), [largest, -largest]);
}

#[test]
fn a_second_sum_continues_with_the_contributors_of_the_first_one() {
    let everybody = Members::all(5);
    let four: Members = (1..5).collect();
    let first_group = group(terms(5, 1, 1), 2);
    let keys = first_group.keys.clone();
    let first = first_group
        .share(everybody)
        .contribute(four, &vec![vec![1]; 5])
        .confirm(four)
        .reveal(four)
        .total()
        .unwrap();

    let second = Terms {
        context: [8; 32],
        basis: Some(first.basis()),
        ..terms(5, 3, 100)
    };
    let second = prepare(second, keys, random(3));
    let total = second
        .share(four)
        .contribute(four, &vec![vec![10, 20, -30]; 5])
        .confirm(four)
        .reveal(four)
        .total()
        .unwrap();
    assert_eq!(total.values(), [40, 80, -120]);
}

#[test]
fn a_basis_survives_a_restart() {
    let four: Members = (1..5).collect();
    let basis = crate::Basis {
        hash: [1; 32],
        group: [2; 32],
        contributors: four,
    };
    let bytes = basis.to_bytes();
    assert_eq!(crate::Basis::from_bytes(&bytes), Ok(basis));
    assert_eq!(basis.contributors(), four);
    for wrong in [&bytes[1..], &[bytes.as_slice(), &[0]].concat()] {
        assert_eq!(
            crate::Basis::from_bytes(wrong),
            Err(crate::Error::Malformed)
        );
    }
}

#[test]
fn a_basis_has_only_members_of_the_group() {
    let everybody = Members::all(5);
    let first = group(terms(5, 1, 1), 2);
    let keys = first.keys.clone();
    let mut basis = first
        .share(everybody)
        .contribute(everybody, &vec![vec![1]; 5])
        .confirm(everybody)
        .reveal(everybody)
        .total()
        .unwrap()
        .basis();
    let mut rng = random(3);
    let messages = keys
        .iter()
        .map(|key| Prepared::new(key, CONTEXT, &mut rng).1)
        .collect::<Vec<_>>();
    let with = |basis| {
        let terms = Terms {
            basis: Some(basis),
            ..terms(5, 1, 1)
        };
        Session::new(terms, &roster(&keys), messages.clone()).map(|_| ())
    };
    assert_eq!(with(basis), Ok(()));
    basis.contributors.insert(5);
    assert_eq!(with(basis), Err(Error::Basis));
}

#[test]
fn a_mask_has_the_same_numbers_for_every_length() {
    let key = zeroize::Zeroizing::new([3; 32]);
    let mut long = vec![0; 1000];
    let mut short = vec![0; 300];
    crate::crypto::apply_mask(&mut long, &key, crate::crypto::Sign::Add);
    crate::crypto::apply_mask(&mut short, &key, crate::crypto::Sign::Add);
    assert_eq!(long[..300], short);
    let different: BTreeSet<_> = long.iter().collect();
    assert_eq!(different.len(), long.len());
}

/// Run it with `cargo test --release -p guild-secagg -- --ignored --nocapture measured`.
#[test]
#[ignore = "it measures the time of a large sum"]
fn measured_time_of_thirty_members_and_a_hundred_thousand_values() {
    let (size, length) = (30, 100_000);
    let bound = 1_u128 << 80;
    let values = random_values(size, length, 1 << 40, &mut random(4));
    let present = Members::all(size);
    let contributors: Members = (0..25).collect();

    let start = Instant::now();
    let shared = group(terms(size, length, bound), 5).share(present);
    println!("exchanges 1 and 2, all members: {:?}", start.elapsed());
    let start = Instant::now();
    let contributed = shared.contribute(contributors, &values);
    println!("exchange 3, all members: {:?}", start.elapsed());
    let start = Instant::now();
    let finished = contributed.confirm(contributors).reveal(contributors);
    println!("exchanges 4 and 5 and recovery: {:?}", start.elapsed());
    let start = Instant::now();
    let total = finished.total().unwrap();
    println!("one check of the total: {:?}", start.elapsed());
    assert_eq!(total.values(), plain_sum(&values, contributors));
}
