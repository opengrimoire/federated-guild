//! What must fail. Each test plays the server or a member that does not follow the protocol.

use zeroize::Zeroizing;

use super::*;
use crate::crypto::combine;

const SIZE: usize = 7;

fn everybody() -> Members {
    Members::all(SIZE)
}

fn small_group(seed: u64) -> Group {
    group(terms(SIZE, 2, 1000), seed)
}

fn values() -> Vec<Vec<i128>> {
    (0..SIZE as i128)
        .map(|member| vec![member, 100 - member])
        .collect()
}

/// The error of a step that must not work. The states have no `Debug`, because they contain secrets.
fn refusal<T>(result: Result<T, Error>) -> Error {
    match result {
        Ok(_) => panic!("the step must fail"),
        Err(error) => error,
    }
}

fn frozen(group: &Group) -> Vec<Keys> {
    group.session.members().to_vec()
}

fn freeze(group: &Group, members: Vec<Keys>) -> Result<Session, Error> {
    Session::new(terms(SIZE, 2, 1000), &roster(&group.keys), members)
}

#[test]
fn the_server_cannot_shrink_the_group() {
    // The minimum of the study allows a smaller group, but the signed roster does not.
    let group = small_group(1);
    let smaller = |members| {
        let terms = Terms {
            minimum_group: MIN_CONTRIBUTORS,
            ..terms(SIZE, 2, 1000)
        };
        Session::new(terms, &roster(&group.keys), members)
    };
    assert!(smaller(frozen(&group)).is_ok());
    for size in MIN_CONTRIBUTORS..SIZE {
        let mut members = frozen(&group);
        members.truncate(size);
        assert_eq!(refusal(smaller(members)), Error::Group);
    }
}

#[test]
fn the_server_cannot_add_an_organization_that_the_administrator_did_not_sign() {
    let mut group = small_group(2);
    let stranger = identity_keys(1, &mut group.rng).remove(0);
    let (_, keys) = Prepared::new(&stranger, CONTEXT, &mut group.rng);
    let mut members = frozen(&group);
    members[0] = keys;
    assert_eq!(refusal(freeze(&group, members)), Error::Group);
}

#[test]
fn the_server_cannot_count_one_organization_twice() {
    let group = small_group(3);
    let mut members = frozen(&group);
    members[0] = members[1].clone();
    assert_eq!(refusal(freeze(&group, members)), Error::Group);
}

#[test]
fn the_server_cannot_swap_a_public_key() {
    let mut group = small_group(4);
    let (_, other) = Prepared::new(&group.keys[1], CONTEXT, &mut group.rng);
    let mut members = frozen(&group);
    members[0].mask = other.mask;
    assert_eq!(refusal(freeze(&group, members)), Error::Signature);
    let mut members = frozen(&group);
    members[0].share = other.share;
    assert_eq!(refusal(freeze(&group, members)), Error::Signature);
}

#[test]
fn a_member_cannot_use_the_key_of_another_one() {
    let group = small_group(5);
    let mut members = frozen(&group);
    members[0] = Keys::signed(&group.keys[0], &CONTEXT, members[1].share, members[0].mask);
    assert_eq!(refusal(freeze(&group, members)), Error::PublicKey);
}

#[test]
fn a_member_cannot_use_a_weak_key() {
    let group = small_group(6);
    let small = |first: u8| {
        let mut key = [0; 32];
        key[0] = first;
        key
    };
    let near_the_prime = |first: u8| {
        let mut key = [0xff; 32];
        key[0] = first;
        key[31] = 0x7f;
        key
    };
    // A point of order 8.
    let order_eight = [
        0xe0, 0xeb, 0x7a, 0x7c, 0x3b, 0x41, 0xb8, 0xae, 0x16, 0x56, 0xe3, 0xfa, 0xf1, 0x9f, 0xc4,
        0x6a, 0xda, 0x09, 0x8d, 0xeb, 0x9c, 0x32, 0xb1, 0xfd, 0x86, 0x62, 0x05, 0x16, 0x5f, 0x49,
        0xb8, 0x00,
    ];
    let mut high_bit = small(9);
    high_bit[31] = 0x80;
    let weak = [
        small(0),
        small(1),
        order_eight,
        near_the_prime(0xec),
        // Other names of the points 0 and 9.
        near_the_prime(0xed),
        near_the_prime(0xf6),
        high_bit,
    ];
    for weak in weak {
        let mut members = frozen(&group);
        members[0] = Keys::signed(&group.keys[0], &CONTEXT, weak, members[0].mask);
        assert_eq!(refusal(freeze(&group, members)), Error::PublicKey);
    }
    let mut members = frozen(&group);
    members[0] = Keys::signed(&group.keys[0], &CONTEXT, small(9), members[0].mask);
    assert!(freeze(&group, members).is_ok());
}

#[test]
fn keys_of_another_sum_are_refused() {
    let mut group = small_group(7);
    let (old, keys) = Prepared::new(&group.keys[0], [9; 32], &mut group.rng);
    let mut members = frozen(&group);
    members[0] = keys;
    assert_eq!(refusal(freeze(&group, members)), Error::Signature);
    let step = old.share(&group.keys[0], &group.session, &mut group.rng);
    assert_eq!(refusal(step), Error::Session);
}

#[test]
fn a_member_refuses_a_group_with_other_keys_under_its_name() {
    let mut group = small_group(8);
    // The same organization made two sets of keys, and the server shows the old one.
    let (state, _) = Prepared::new(&group.keys[0], CONTEXT, &mut group.rng);
    let step = state.share(&group.keys[0], &group.session, &mut group.rng);
    assert_eq!(refusal(step), Error::Absent);
}

#[test]
fn terms_that_are_not_safe_are_refused() {
    let group = small_group(9);
    let too_large = (i128::MAX / SIZE as i128).cast_unsigned() + 1;
    let base = || terms(SIZE, 1, 1);
    let cases = [
        terms(SIZE, 1, too_large),
        terms(SIZE, 0, 1),
        terms(SIZE, MAX_LENGTH + 1, 1),
        Terms {
            minimum_contributors: MIN_CONTRIBUTORS - 1,
            ..base()
        },
        Terms {
            minimum_contributors: SIZE + 1,
            ..base()
        },
        Terms {
            bounds: vec![Bounds {
                smallest: 1,
                largest: 0,
            }],
            ..base()
        },
    ];
    for terms in cases {
        let session = Session::new(terms, &roster(&group.keys), frozen(&group));
        assert_eq!(refusal(session), Error::Terms);
    }
}

#[test]
fn members_with_different_groups_cannot_read_each_other() {
    // The server shows two valid groups that differ in the keys of one member.
    let mut group = small_group(10);
    let (_, second_keys) = Prepared::new(&group.keys[6], CONTEXT, &mut group.rng);
    let mut members = frozen(&group);
    members[6] = second_keys;
    let other = freeze(&group, members).unwrap();
    let state = group.states.remove(0);
    let (state, _) = state.share(&group.keys[0], &other, &mut group.rng).unwrap();
    let states = std::mem::take(&mut group.states);
    let mut shares = BTreeMap::new();
    for (index, member) in states.into_iter().enumerate() {
        let (_, message) = member
            .share(&group.keys[index + 1], &group.session, &mut group.rng)
            .unwrap();
        shares.insert(index + 1, message);
    }
    let delivery = Delivery {
        senders: (1..SIZE).collect(),
        pieces: (1..SIZE)
            .map(|sender| *shares[&sender].piece(sender, 0).unwrap())
            .collect(),
    };
    let step = state.contribute(&group.keys[0], &other, &delivery, &values()[0]);
    assert_eq!(refusal(step), Error::Piece);
}

#[test]
fn a_changed_or_moved_piece_stops_the_member_before_its_numbers_leave() {
    let change: [fn(&mut Delivery); 3] = [
        |delivery| delivery.pieces[0][20] ^= 1,
        |delivery| delivery.pieces[0][0] ^= 1,
        |delivery| delivery.pieces.swap(0, 1),
    ];
    for change in change {
        let mut shared = small_group(11).share(everybody());
        let mut delivery = shared.delivery(0);
        change(&mut delivery);
        let state = shared.states.remove(&0).unwrap();
        let step = state.contribute(&shared.keys[0], &shared.session, &delivery, &values()[0]);
        assert_eq!(refusal(step), Error::Piece);
    }
}

#[test]
fn a_piece_for_another_receiver_does_not_open() {
    let mut shared = small_group(12).share(everybody());
    let mut delivery = shared.delivery(0);
    delivery.pieces[0] = *shared.shares[&1].piece(1, 2).unwrap();
    let state = shared.states.remove(&0).unwrap();
    let step = state.contribute(&shared.keys[0], &shared.session, &delivery, &values()[0]);
    assert_eq!(refusal(step), Error::Piece);
}

#[test]
fn a_member_gives_no_numbers_to_a_group_that_became_too_small() {
    let mut shared = small_group(13).share(everybody());
    let quorum = shared.session.quorum();
    let mut delivery = shared.delivery(0);
    delivery.senders = (1..quorum - 1).collect();
    delivery.pieces.truncate(quorum - 2);
    let state = shared.states.remove(&0).unwrap();
    let step = state.contribute(&shared.keys[0], &shared.session, &delivery, &values()[0]);
    assert_eq!(refusal(step), Error::TooFew);
}

#[test]
fn a_value_outside_its_bounds_is_never_cut() {
    for (value, index) in [(vec![1001, 0], 0), (vec![0, -1001], 1)] {
        let mut shared = small_group(14).share(everybody());
        let delivery = shared.delivery(0);
        let state = shared.states.remove(&0).unwrap();
        let step = state.contribute(&shared.keys[0], &shared.session, &delivery, &value);
        assert_eq!(refusal(step), Error::OutOfBounds { index });
    }
}

#[test]
fn a_member_refuses_a_list_of_contributors_that_is_not_possible() {
    // Member 6 sent no pieces.
    let present: Members = (0..6).collect();
    let cases = [
        ((1..6).collect(), Error::Absent),
        ((0..4).collect(), Error::TooFew),
        ((0..7).collect(), Error::Contributors),
    ];
    for (list, reason) in cases {
        let mut group = small_group(15)
            .share(present)
            .contribute(present, &values());
        let state = group.states.remove(&0).unwrap();
        let step = state.confirm(&group.keys[0], &group.session, list);
        assert_eq!(refusal(step), reason);
    }
}

#[test]
fn different_lists_of_contributors_open_nothing() {
    // The server tells one half that member 6 left, and the other half that it contributed.
    let mut group = small_group(16)
        .share(everybody())
        .contribute(everybody(), &values());
    let without: Members = (0..6).collect();
    let mut signatures = Vec::new();
    let mut states = Vec::new();
    for position in 0..6 {
        let list = if position < 3 { without } else { everybody() };
        let state = group.states.remove(&position).unwrap();
        let (state, signature) = state
            .confirm(&group.keys[position], &group.session, list)
            .unwrap();
        signatures.push((position, signature));
        states.push(state);
    }
    let all = Confirmations::new(signatures.clone()).unwrap();
    let half = Confirmations::new(signatures[..3].iter().copied()).unwrap();
    for state in states {
        let copy = Confirmed::from_bytes(&group.session, &state.to_bytes()).unwrap();
        assert_eq!(
            refusal(state.reveal(&group.session, &all)),
            Error::Signature
        );
        assert_eq!(refusal(copy.reveal(&group.session, &half)), Error::TooFew);
    }
}

#[test]
fn a_repeated_signature_does_not_count_twice() {
    let group = small_group(17)
        .share(everybody())
        .contribute(everybody(), &values())
        .confirm((0..5).collect());
    let one = (0, group.confirmations.signatures[0]);
    assert_eq!(refusal(Confirmations::new([one; 5])), Error::Malformed);
    let mut moved = group.confirmations.clone();
    moved.signatures[1] = moved.signatures[0];
    assert_eq!(
        moved.verify(&group.session, group.present, group.contributors),
        Err(Error::Signature)
    );
}

#[test]
fn nobody_reveals_both_secrets_of_one_member() {
    // Member 6 leaves after its pieces and before its numbers.
    let contributors: Members = (0..6).collect();
    let contributed = small_group(18)
        .share(everybody())
        .contribute(contributors, &values());
    let kept = contributed.states[&0].pieces_for_test();
    let finished = contributed.confirm(contributors).reveal(contributors);
    let reveal = &finished.reveals[&0];
    assert_eq!(reveal.pieces.len(), SIZE);
    for (owner, (seed, mask)) in kept.iter().enumerate() {
        let (given, hidden) = if owner < 6 {
            (seed, mask)
        } else {
            (mask, seed)
        };
        assert_eq!(&reveal.pieces[owner], given);
        assert!(!reveal.pieces.contains(hidden));
    }
}

#[test]
fn fewer_answers_than_the_threshold_open_nothing() {
    let group = small_group(19)
        .share(everybody())
        .contribute(everybody(), &values())
        .confirm(everybody());
    let threshold = group.session.threshold();
    assert_eq!(combine(&[], threshold), Err(Error::TooFew));
    let finished = group.reveal((0..threshold - 1).collect());
    assert_eq!(refusal(finished.opening), Error::TooFew);
}

#[test]
fn pieces_under_the_threshold_fit_every_secret() {
    // For any other secret there is one more piece that completes it, so the known pieces say nothing.
    let mut rng = random(20);
    let secret = Zeroizing::new([42; 32]);
    let pieces = crate::crypto::split(&secret, 5, SIZE, &mut rng).unwrap();
    let mut results = BTreeSet::new();
    for guess in 0..=u8::MAX {
        let mut set: Vec<_> = pieces[..4].iter().cloned().enumerate().collect();
        set.push((4, Zeroizing::new([guess; 32])));
        results.insert(combine(&set, 5).unwrap()[0]);
    }
    assert_eq!(results.len(), 256);
}

#[test]
fn a_member_with_a_wrong_piece_cannot_change_the_total_in_silence() {
    let contributors: Members = (0..6).collect();
    for owner in [1, 6] {
        let mut finished = small_group(21)
            .share(everybody())
            .contribute(contributors, &values())
            .confirm(contributors)
            .reveal(contributors);
        let mut reveals = finished.reveals.clone();
        reveals.get_mut(&0).unwrap().pieces[owner][3] ^= 1;
        let confirmations = finished.opening.as_ref().unwrap().confirmations.clone();
        finished.opening = recover(
            &finished.session,
            everybody(),
            contributors,
            confirmations,
            &reveals,
        );
        assert_eq!(refusal(finished.total()), Error::Damaged);
    }
}

fn counts_group(seed: u64) -> Finished {
    // Only member 0 has data in the first cell.
    let terms = Terms {
        bounds: vec![Bounds::COUNT; 2],
        ..terms(SIZE, 2, 1)
    };
    let counts: Vec<_> = (0..SIZE)
        .map(|member| vec![i128::from(member == 0), 1])
        .collect();
    group(terms, seed)
        .share(everybody())
        .contribute(everybody(), &counts)
        .confirm(everybody())
        .reveal(everybody())
}

#[test]
fn the_server_cannot_say_that_a_cell_has_more_organizations() {
    let finished = counts_group(22);
    assert_eq!(finished.total().unwrap().values(), [1, 7]);
    let waiting = &finished.waiting[&1];
    let opening = finished.opening.as_ref().unwrap();

    // It adds four organizations to the masked numbers of a member, after the signature and the commitment.
    let mut changed = finished.contributions.clone();
    let mut bytes = changed[&2].to_bytes();
    bytes[96] = bytes[96].wrapping_add(4);
    changed.insert(
        2,
        Contribution::from_bytes(&finished.session, &bytes).unwrap(),
    );
    let result = check(waiting, &finished.session, opening, &changed);
    assert_eq!(refusal(result), Error::Signature);

    // It gives another seed for the own mask of a member.
    let mut other = opening.clone();
    other.seeds[2][0] ^= 1;
    let result = check(waiting, &finished.session, &other, &finished.contributions);
    assert_eq!(refusal(result), Error::Damaged);

    // It leaves out one member.
    let mut fewer = finished.contributions.clone();
    fewer.remove(&2);
    let result = check(waiting, &finished.session, opening, &fewer);
    assert_eq!(refusal(result), Error::TooFew);

    // It gives a list that this member did not sign.
    let mut other = opening.clone();
    other.contributors = (0..6).collect();
    let result = check(waiting, &finished.session, &other, &finished.contributions);
    assert_eq!(refusal(result), Error::Contributors);

    // It says that somebody left who did not.
    let mut other = opening.clone();
    other.contributors = (0..6).collect();
    other.masks = vec![other.seeds.pop().unwrap()];
    let absent = Waiting::without_signature(&finished.session);
    let result = check(&absent, &finished.session, &other, &finished.contributions);
    assert_eq!(refusal(result), Error::Contributors);
}

#[test]
fn members_with_different_counts_cannot_be_in_one_sum() {
    let first = counts_group(23).total().unwrap();
    let other = counts_group(24).total().unwrap();
    assert_eq!(first.values(), other.values());
    let mut rng = random(23);
    let keys = identity_keys(SIZE, &mut rng);
    let second = |basis| Terms {
        context: [8; 32],
        basis: Some(basis),
        ..terms(SIZE, 1, 10)
    };
    let group = prepare(second(first.basis()), keys, rng);
    // The first sums have other groups, so the second one does not start.
    let wrong = Session::new(second(other.basis()), &roster(&group.keys), frozen(&group));
    assert_eq!(refusal(wrong), Error::Basis);
    // With the same group and another total, the sessions are different.
    let mut changed = first.basis();
    changed.hash[0] ^= 1;
    let session = Session::new(second(changed), &roster(&group.keys), frozen(&group)).unwrap();
    assert_ne!(session.hash(), group.session.hash());
}

#[test]
fn somebody_who_was_not_in_the_first_sum_cannot_join_the_second_one() {
    let six: Members = (0..6).collect();
    let first_group = small_group(25);
    let keys = first_group.keys.clone();
    let first = first_group
        .share(everybody())
        .contribute(six, &values())
        .confirm(six)
        .reveal(six)
        .total()
        .unwrap();
    let terms = Terms {
        context: [8; 32],
        basis: Some(first.basis()),
        ..terms(SIZE, 1, 10)
    };
    let mut group = prepare(terms, keys, random(26));
    let late = group.states.pop().unwrap();
    let step = late.share(&group.keys[6], &group.session, &mut group.rng);
    assert_eq!(refusal(step), Error::Absent);
}

#[test]
fn a_state_of_one_attempt_does_not_work_in_another_one() {
    let mut first = small_group(27).share(everybody());
    let second = small_group(28).share(everybody());
    let state = first.states.remove(&0).unwrap();
    let delivery = second.delivery(0);
    let step = state.contribute(&first.keys[0], &second.session, &delivery, &values()[0]);
    assert_eq!(refusal(step), Error::Session);
}

#[test]
fn messages_with_a_wrong_length_or_a_stranger_are_refused() {
    let finished = small_group(29)
        .share(everybody())
        .contribute(everybody(), &values())
        .confirm(everybody())
        .reveal(everybody());
    let session = &finished.session;
    let opening = finished.opening.as_ref().unwrap().to_bytes();
    let reveal = finished.reveals[&0].to_bytes();
    let contribution = finished.contributions[&0].to_bytes();
    let keys = session.members()[0].to_bytes();
    let refused = |bytes: &[u8]| {
        Opening::from_bytes(session, bytes).is_err()
            && Reveal::from_bytes(session, bytes).is_err()
            && Contribution::from_bytes(session, bytes).is_err()
            && Keys::from_bytes(bytes).is_err()
            && Shares::from_bytes(session, bytes).is_err()
            && Delivery::from_bytes(session, bytes).is_err()
            && Confirmations::from_bytes(session, bytes).is_err()
            && Confirmation::from_bytes(bytes).is_err()
    };
    for message in [&opening[..], &reveal, &contribution, &keys] {
        assert!(refused(&message[..message.len() - 1]));
        assert!(refused(&[message, &[0]].concat()));
    }
    assert!(refused(&[]));
    assert!(refused(&[0xff; 5000]));
    let mut stranger = reveal.to_vec();
    stranger[0] = 0x80;
    assert_eq!(
        refusal(Reveal::from_bytes(session, &stranger)),
        Error::Malformed
    );
}

/// How many lists the server can open when the last members help it and sign both, and it says to some of the others that `victim` left.
fn lists_that_open(helpers: std::ops::Range<usize>, victim: usize) -> usize {
    let group = small_group(29)
        .share(everybody())
        .contribute(everybody(), &values());
    let without = (0..SIZE).filter(|&member| member != victim).collect();
    let lists = [everybody(), without];
    let honest: Vec<usize> = (0..helpers.start)
        .filter(|&member| member != victim)
        .collect();
    let opened = (0..1_u32 << honest.len()).map(|choice| {
        let opened = lists.iter().enumerate().filter(|(index, list)| {
            let first = honest.iter().enumerate();
            let signers = first
                .filter(|(position, _)| (choice >> position & 1) as usize == *index)
                .map(|(_, &member)| member)
                // An honest member signs no list without itself.
                .chain((*index == 0).then_some(victim))
                .chain(helpers.clone());
            let signatures = signers.map(|member| {
                let key = &group.keys[member];
                let signature = Confirmation::signed(key, &group.session, everybody(), **list);
                (member, signature)
            });
            Confirmations::new(signatures)
                .unwrap()
                .verify(&group.session, everybody(), **list)
                .is_ok()
        });
        opened.count()
    });
    opened.max().unwrap()
}

#[test]
fn helpers_that_sign_two_lists_open_at_most_one() {
    assert_eq!(lists_that_open(5..SIZE, 4), 1);
}

#[test]
fn helpers_of_one_third_or_more_can_open_two_lists() {
    const { assert!(3 * 3 >= SIZE) };
    assert_eq!(lists_that_open(4..SIZE, 3), 2);
}

#[test]
fn no_group_size_lets_helpers_open_two_lists() {
    for size in MIN_CONTRIBUTORS..=MAX_GROUP {
        let helpers = size.div_ceil(3) - 1;
        let honest_signers = threshold(size) - helpers;
        assert!(2 * honest_signers > size - helpers);
        assert_eq!(threshold(size), 2 * size / 3 + 1);
    }
}

#[test]
fn the_server_cannot_change_a_total_with_wide_bounds() {
    // Every number is possible with these bounds, so only the commitment finds another seed.
    let widest = i128::MAX.cast_unsigned() / SIZE as u128;
    let finished = group(terms(SIZE, 2, widest), 30)
        .share(everybody())
        .contribute(everybody(), &values())
        .confirm(everybody())
        .reveal(everybody());
    assert_eq!(finished.total().unwrap().values(), [21, 679]);
    let mut other = finished.opening.clone().unwrap();
    other.seeds[2][0] ^= 1;
    let mut result = finished.waiting[&1]
        .check(&finished.session, &other)
        .unwrap();
    assert_eq!(result.add(0, &finished.contributions[&0]), Ok(()));
    assert_eq!(
        result.add(2, &finished.contributions[&2]),
        Err(Error::Damaged)
    );
}

#[test]
fn the_server_cannot_invent_a_member_that_left() {
    // Member 6 sent no pieces. It helps the server and gives its mask secret, to change the total.
    let six: Members = (0..6).collect();
    let group = small_group(31);
    let helper = group.states[6].to_bytes();
    let finished = group
        .share(six)
        .contribute(six, &values())
        .confirm(six)
        .reveal(six);
    let mut other = finished.opening.clone().unwrap();
    other.present = everybody();
    // The state has the context, the share secret and the mask secret.
    other.masks = vec![Zeroizing::new(helper[64..96].try_into().unwrap())];
    for waiting in [
        &finished.waiting[&0],
        &Waiting::without_signature(&finished.session),
    ] {
        let result = check(waiting, &finished.session, &other, &finished.contributions);
        assert_eq!(refusal(result), Error::Signature);
    }
}

#[test]
fn the_server_cannot_change_the_mask_secret_of_a_member_that_left() {
    let six: Members = (0..6).collect();
    let finished = small_group(32)
        .share(everybody())
        .contribute(six, &values())
        .confirm(six)
        .reveal(six);
    let mut other = finished.opening.clone().unwrap();
    other.masks[0][5] ^= 1;
    let result = check(
        &finished.waiting[&0],
        &finished.session,
        &other,
        &finished.contributions,
    );
    assert_eq!(refusal(result), Error::Damaged);
}
