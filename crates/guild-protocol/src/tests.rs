use std::str::FromStr;

use chacha20::ChaCha20Rng;
use chacha20::rand_core::SeedableRng;
use guild_secagg::{Identity, Prepared, SigningKey};
use guild_study::Study;
use proptest::prelude::*;

use super::*;

fn random(seed: u8) -> ChaCha20Rng {
    ChaCha20Rng::from_seed([seed; 32])
}

fn key(number: u8) -> SigningKey {
    SigningKey::from_bytes(&[number; 32])
}

const ADMINISTRATOR: u8 = 200;

fn study() -> Study {
    let study: Study = serde_json::from_str(include_str!("tests/study.json")).unwrap();
    assert_eq!(study.problems(), []);
    study
}

/// A group with some members that all approved one study.
struct Group {
    charter: Verified<Charter>,
    list: Verified<MemberList>,
    proposal: Verified<Proposal>,
    approvals: Vec<Verified<Approval>>,
}

fn approve(proposal: ProposalId, number: u8) -> Verified<Approval> {
    let key = key(number);
    let keys = SumId::ALL
        .iter()
        .map(|sum| Prepared::new(&key, sum.context(&proposal), &mut random(number)).1)
        .collect();
    let approval = Approval {
        proposal,
        member: Identity::from(&key),
        keys,
    };
    Verified::sign(approval, &key).unwrap()
}

fn member(number: u8) -> Member {
    Member {
        identity: Identity::from(&key(number)),
        name: format!("Organization {number}"),
    }
}

fn group(size: u8) -> Group {
    let administrator = key(ADMINISTRATOR);
    let charter = Charter::new("Shops".to_owned(), &administrator, &mut random(1));
    let charter = Verified::sign(charter, &administrator).unwrap();
    let empty = MemberList {
        group: charter.id(),
        version: 0,
        members: Vec::new(),
    };
    let list = (1..=size).fold(empty, |list, number| list.with(member(number)));
    let list = Verified::sign(list, &administrator).unwrap();
    let proposal = Proposal {
        group: charter.id(),
        members: list.id(),
        study: study(),
        approval_end: 1_800_000_000,
        exchange_seconds: 60,
    };
    let proposal = Verified::sign(proposal, &administrator).unwrap();
    let approvals = (1..=size)
        .map(|number| approve(proposal.id(), number))
        .collect();
    Group {
        charter,
        list,
        proposal,
        approvals,
    }
}

impl Group {
    fn freeze(
        &self,
        roster: &Verified<Roster>,
        approvals: Vec<Verified<Approval>>,
    ) -> Result<FrozenGroup, GroupError> {
        FrozenGroup::new(
            &self.charter,
            &self.list,
            self.proposal.clone(),
            roster,
            approvals,
        )
    }

    fn roster(&self, approvals: &[Verified<Approval>]) -> Verified<Roster> {
        let roster = Roster::new(self.proposal.id(), approvals);
        Verified::sign(roster, &key(ADMINISTRATOR)).unwrap()
    }
}

#[test]
fn a_document_survives_its_bytes() {
    let group = group(5);
    let administrator = group.charter.administrator;
    assert_eq!(
        Verified::<Charter>::open(group.charter.bytes()).unwrap(),
        group.charter
    );
    assert_eq!(
        Verified::<MemberList>::open_from(group.list.bytes(), &administrator).unwrap(),
        group.list
    );
    assert_eq!(
        Verified::<Proposal>::open_from(group.proposal.bytes(), &administrator).unwrap(),
        group.proposal
    );
    assert_eq!(
        Verified::<Approval>::open(group.approvals[0].bytes()).unwrap(),
        group.approvals[0]
    );
}

#[test]
fn both_sessions_come_from_the_same_documents() {
    let group = group(5);
    let frozen = group
        .freeze(&group.roster(&group.approvals), group.approvals.clone())
        .unwrap();
    let first = frozen.counts_session(Attempt::First).unwrap();
    let second = frozen.counts_session(Attempt::Second).unwrap();
    assert_eq!(first.size(), 5);
    assert_ne!(first.hash(), second.hash());
}

#[test]
fn each_sum_has_its_own_context() {
    let contexts: std::collections::BTreeSet<_> = SumId::ALL
        .iter()
        .flat_map(|sum| [1, 2].map(|proposal| sum.context(&ProposalId([proposal; 32]))))
        .collect();
    assert_eq!(contexts.len(), 8);
    for (position, sum) in SumId::ALL.iter().enumerate() {
        assert_eq!(sum.index(), position);
    }
}

/// The server wants to be an organization or to change the key of one.
#[test]
fn attack_a_member_list_from_another_key() {
    let group = group(5);
    let forged = Verified::sign(group.list.with(member(9)), &key(99)).unwrap();
    assert!(matches!(
        Verified::<MemberList>::open_from(forged.bytes(), &group.charter.administrator),
        Err(DocumentError::Signature)
    ));
}

/// The server shows its own charter, with the same name, to an organization that has an invitation.
#[test]
fn attack_a_charter_with_another_administrator() {
    let group = group(5);
    let own = Charter::new("Shops".to_owned(), &key(99), &mut random(1));
    let own = Verified::sign(own, &key(99)).unwrap();
    assert_ne!(own.id(), group.charter.id());
}

#[test]
fn attack_a_document_of_another_kind() {
    let request = JoinRequest {
        group: GroupId([1; 32]),
        invitation: InvitationId([2; 32]),
        identity: Identity::from(&key(1)),
        proof: [3; 32],
    };
    let request = Verified::sign(request, &key(1)).unwrap();
    // The content of a proof of identity has no special form, so only the purpose separates two kinds.
    #[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    #[serde(transparent)]
    struct Other(JoinRequest);
    impl Document for Other {
        const PURPOSE: &'static str = "other";
        const LIMIT: usize = 1024;
        type Id = JoinId;
        fn check(&self) -> Result<(), DocumentError> {
            Ok(())
        }
        fn signer(&self) -> Option<Identity> {
            self.0.signer()
        }
    }
    assert!(matches!(
        Verified::<Other>::open(request.bytes()),
        Err(DocumentError::Signature)
    ));
}

/// The same content with other spaces has a correct signature of the same key, but it would have another hash.
#[test]
fn a_document_has_only_one_form() {
    use ed25519_dalek::Signer;
    let charter = Charter::new("Shops".to_owned(), &key(1), &mut random(1));
    let json = serde_json::to_vec_pretty(&charter).unwrap();
    let text = [b"federated-guild/charter/1\0".as_slice(), &json].concat();
    let bytes = [key(1).sign(&text).to_bytes().as_slice(), &json].concat();
    assert!(matches!(
        Verified::<Charter>::open(&bytes),
        Err(DocumentError::NotCanonical)
    ));
}

#[test]
fn a_document_over_its_limit_is_not_read() {
    assert!(matches!(
        Verified::<Charter>::open(&vec![b' '; Charter::LIMIT + 1]),
        Err(DocumentError::TooLarge { .. })
    ));
}

#[test]
fn the_largest_documents_fit_in_their_limits() {
    let name = |number: usize| format!("{number:03}{}", "\u{1f3e8}".repeat(limits::NAME - 3));
    let identity = |number: usize| Identity([number as u8; 32]);
    let list = MemberList {
        group: GroupId([0xff; 32]),
        version: u32::MAX,
        members: (0..limits::MEMBERS)
            .map(|number| Member {
                identity: identity(number),
                name: name(number),
            })
            .collect(),
    };
    assert!(Verified::sign(list, &key(1)).is_ok());
    let roster = Roster {
        proposal: ProposalId([0xff; 32]),
        entries: (0..limits::MEMBERS)
            .map(|number| RosterEntry {
                member: identity(number),
                approval: ApprovalId([0xff; 32]),
            })
            .collect(),
    };
    assert!(Verified::sign(roster, &key(1)).is_ok());
    let charter = Charter::new(name(1), &key(1), &mut random(1));
    assert!(Verified::sign(charter, &key(1)).is_ok());
}

#[test]
fn a_member_list_has_no_doubles() {
    let list = |members: Vec<Member>| {
        let list = MemberList {
            group: GroupId([1; 32]),
            version: 1,
            members,
        };
        Verified::sign(list, &key(1))
    };
    let mut two = vec![member(1), member(2)];
    two.sort_by_key(|member| member.identity);
    assert!(list(two.clone()).is_ok());
    two.reverse();
    assert!(list(two.clone()).is_err(), "wrong order");
    assert!(list(vec![member(1), member(1)]).is_err(), "same key");
    two.reverse();
    two[1].name = two[0].name.to_uppercase();
    assert!(list(two).is_err(), "same name");
}

/// The keys of one approval must not serve for another member, study or sum.
#[test]
fn attack_an_approval_with_the_keys_of_something_else() {
    let group = group(5);
    let sign = |approval: Approval| Verified::sign(approval, &key(1));
    let own = (*group.approvals[0]).clone();
    assert!(sign(own.clone()).is_ok());
    let mut other = own.clone();
    other.keys = group.approvals[1].keys.clone();
    assert!(sign(other).is_err());
    let mut other = own.clone();
    other.proposal = ProposalId([1; 32]);
    assert!(sign(other).is_err());
    let mut other = own.clone();
    other.keys.swap(0, 1);
    assert!(sign(other).is_err());
    let mut other = own;
    other.keys.pop();
    assert!(sign(other).is_err());
}

/// The server leaves out a member, adds one, or changes its keys after the administrator signed.
#[test]
fn attack_approvals_that_are_not_in_the_roster() {
    let group = group(6);
    let five = &group.approvals[..5];
    let roster = group.roster(five);
    assert!(group.freeze(&roster, five.to_vec()).is_ok());
    for approvals in [&group.approvals[..4], &group.approvals[..]] {
        assert_eq!(
            group.freeze(&roster, approvals.to_vec()).unwrap_err(),
            GroupError::Approvals
        );
    }
    let mut changed = five.to_vec();
    let signer = key(1);
    let mut approval = (*changed[0]).clone();
    approval.keys = SumId::ALL
        .iter()
        .map(|sum| Prepared::new(&signer, sum.context(&approval.proposal), &mut random(77)).1)
        .collect();
    changed[0] = Verified::sign(approval, &signer).unwrap();
    assert_eq!(
        group.freeze(&roster, changed).unwrap_err(),
        GroupError::Approvals
    );
}

#[test]
fn a_roster_has_only_members_of_the_group() {
    let group = group(5);
    let mut approvals = group.approvals.clone();
    approvals.push(approve(group.proposal.id(), 50));
    assert_eq!(
        group
            .freeze(&group.roster(&approvals), approvals)
            .unwrap_err(),
        GroupError::Stranger
    );
}

#[test]
fn a_roster_has_at_least_the_minimum_group() {
    let group = group(5);
    let four = group.approvals[..4].to_vec();
    assert_eq!(
        group.freeze(&group.roster(&four), four).unwrap_err(),
        GroupError::TooSmall
    );
}

#[test]
fn documents_of_two_groups_do_not_mix() {
    let (one, other) = (group(5), group(6));
    let roster = one.roster(&one.approvals);
    assert_eq!(
        FrozenGroup::new(
            &one.charter,
            &other.list,
            one.proposal.clone(),
            &roster,
            one.approvals.clone()
        )
        .unwrap_err(),
        GroupError::Mixed
    );
}

fn invitation(seed: u8) -> Invitation {
    Invitation::new(
        "https://guild.example:8443",
        GroupId([7; 32]),
        "Tienda Ñandú".to_owned(),
        &mut random(seed),
    )
    .unwrap()
}

#[test]
fn an_invitation_survives_a_mail_program() {
    let invitation = invitation(1);
    let text = invitation.to_text();
    let broken: String = text
        .as_bytes()
        .chunks(60)
        .map(|line| format!("  {}\r\n", std::str::from_utf8(line).unwrap()))
        .collect();
    let read = Invitation::from_str(&broken).unwrap();
    assert_eq!(read, invitation);
    assert_eq!(read.server().as_str(), "https://guild.example:8443/");
    assert_eq!(read.name(), "Tienda Ñandú");
}

/// A field for an invitation needs no more room than this, so a very long paste never fills the memory.
#[test]
fn the_longest_invitation_fits_in_its_limit() {
    const START: &str = "https://";
    const END: &str = ".example/";
    // Names of a server with every length up to the limit of an address. A part of a name has at most 63 letters.
    let longest = (1..=200)
        .filter_map(|letters| {
            let labels: Vec<String> = "a"
                .repeat(letters)
                .as_bytes()
                .chunks(63)
                .map(|label| String::from_utf8_lossy(label).into_owned())
                .collect();
            let address = format!("{START}{}{END}", labels.join("."));
            let name = "\u{10348}".repeat(limits::NAME);
            Invitation::new(&address, GroupId([7; 32]), name, &mut random(1)).ok()
        })
        .map(|invitation| invitation.to_text().len())
        .max();
    assert_eq!(longest, Some(Invitation::LONGEST_TEXT));
}

#[test]
fn an_invitation_with_one_wrong_character_is_refused() {
    let text = invitation(1).to_text();
    for position in 0..text.len() {
        let mut bytes = text.as_bytes().to_vec();
        bytes[position] = if bytes[position] == b'0' { b'1' } else { b'0' };
        let changed = String::from_utf8(bytes).unwrap();
        assert!(Invitation::from_str(&changed).is_err(), "{position}");
    }
    assert!(Invitation::from_str(&text[..text.len() - 2]).is_err());
    assert!(!format!("{:?}", invitation(1)).contains(&text[80..90]));
}

#[test]
fn an_accepted_invitation_gives_a_member() {
    let invitation = invitation(1);
    let request = invitation.accept(&key(1)).unwrap();
    let admitted = invitation.admit(&request).unwrap();
    assert_eq!(admitted.identity, Identity::from(&key(1)));
    assert_eq!(admitted.name, "Tienda Ñandú");
}

/// The server sees the request, and answers with its own key.
#[test]
fn attack_a_request_with_the_key_of_the_server() {
    let invited = invitation(1);
    let request = invited.accept(&key(1)).unwrap();
    let mut own = (*request).clone();
    own.identity = Identity::from(&key(99));
    let own = Verified::sign(own, &key(99)).unwrap();
    assert_eq!(invited.admit(&own), None);
    assert_eq!(invitation(2).admit(&request), None);
}

#[test]
fn only_https_or_this_computer() {
    for address in [
        "https://guild.example",
        "https://203.0.113.7:8443/",
        "http://localhost:8080",
        "http://127.0.0.1:8080",
        "http://[::1]:8080",
    ] {
        assert!(server_address(address).is_ok(), "{address}");
    }
    for address in [
        "http://guild.example",
        "http://127.0.0.1.example",
        "http://localhost.example",
        "https://user:password@guild.example",
        "https://guild.example/path",
        "https://guild.example/?q=1",
        "https://guild.example/#part",
        "file:///etc/passwd",
        "guild.example",
        "",
    ] {
        assert!(server_address(address).is_err(), "{address}");
    }
}

/// A server repeats the login of a member on another server, in another group or for another number.
#[test]
fn attack_a_login_that_is_used_again() {
    let server = server_address("https://guild.example").unwrap();
    let other = server_address("https://other.example").unwrap();
    let group = GroupId([1; 32]);
    let login = Login::new(&key(1), &server, &group, [5; NONCE]);
    assert!(login.verify(&server, &group));
    assert!(!login.verify(&other, &group));
    assert!(!login.verify(&server, &GroupId([2; 32])));
    let mut later = login.clone();
    later.nonce = [6; NONCE];
    assert!(!later.verify(&server, &group));
    let mut somebody = login;
    somebody.identity = Identity::from(&key(2));
    assert!(!somebody.verify(&server, &group));
}

#[test]
fn a_status_has_a_simple_form() {
    let status = GroupStatus {
        members: Some(ListId([1; 32])),
        waiting: 0,
        studies: vec![StudyStatus {
            proposal: ProposalId([2; 32]),
            state: Phase::Frozen(Progress {
                sum: SumId::new(Sum::Values, Attempt::Second),
                assumed_lost: 2,
                exchange: Exchange::Confirm,
                seconds_left: 30,
            }),
            opened: vec![],
        }],
    };
    let text = serde_json::to_string(&status).unwrap();
    assert!(text.contains(r#""phase":"frozen","sum":{"sum":"values","attempt":"second"}"#));
    assert_eq!(serde_json::from_str::<GroupStatus>(&text).unwrap(), status);
}

proptest! {
    #[test]
    fn hexadecimal_text_has_one_form(bytes in proptest::collection::vec(any::<u8>(), 0..64)) {
        let text = hex::encode(&bytes);
        prop_assert_eq!(hex::decode(&text), Some(bytes));
        let changed = text.to_uppercase();
        prop_assert!(changed == text || hex::decode(&changed).is_none());
    }

    #[test]
    fn unknown_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..400), text in ".{0,200}") {
        prop_assert!(Verified::<Approval>::open(&bytes).is_err());
        prop_assert!(Verified::<Charter>::open(&bytes).is_err());
        prop_assert!(Invitation::from_str(&text).is_err());
        let invitation = format!("guild1-{}", hex::encode(&bytes));
        prop_assert!(Invitation::from_str(&invitation).is_err());
        let _ = server_address(&text);
    }
}
