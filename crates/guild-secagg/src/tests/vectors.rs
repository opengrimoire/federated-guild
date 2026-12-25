//! A complete run with fixed secrets, so that another implementation can check itself.
//!
//! `UPDATE_VECTORS=1 cargo test -p guild-secagg vectors` writes the file again after a change of the protocol. Such a change also needs a new number in the labels.

use serde_json::{Value, json};

use super::*;

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/vectors/secure-sum-1.json");
const SIZE: usize = 5;
const SEED: u64 = 1;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn each<T>(messages: &BTreeMap<usize, T>, write: impl Fn(&T) -> String) -> Value {
    messages
        .iter()
        .map(|(position, message)| (position.to_string(), Value::from(write(message))))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

/// Member 4 leaves after its pieces and before its numbers.
fn run() -> Value {
    let everybody = Members::all(SIZE);
    let contributors: Members = (0..4).collect();
    let values: Vec<Vec<i128>> = (0..SIZE as i128)
        .map(|member| vec![member, -1000, 1_000_000_007 * member])
        .collect();
    let terms = Terms {
        minimum_contributors: 4,
        ..terms(SIZE, 3, 1 << 40)
    };

    let group = group(terms, SEED);
    let session = group.session.clone();
    let identity_secrets: Vec<_> = group.keys.iter().map(|key| hex(&key.to_bytes())).collect();
    let prepared: Vec<_> = group
        .states
        .iter()
        .map(|state| hex(&state.to_bytes()))
        .collect();
    let keys: Vec<_> = session
        .members()
        .iter()
        .map(|keys| hex(&keys.to_bytes()))
        .collect();

    let shared = group.share(everybody);
    let shared_states = each(&shared.states, |state| hex(&state.to_bytes()));
    let shares = each(&shared.shares, |message| hex(&message.to_bytes()));
    let delivery = hex(&shared.delivery(0).to_bytes());

    let contributed = shared.contribute(contributors, &values);
    let contributed_state = hex(&contributed.states[&0].to_bytes());
    let contributions = each(&contributed.contributions, |message| {
        hex(&message.to_bytes())
    });

    let confirmed = contributed.confirm(contributors);
    let confirmations = hex(&confirmed.confirmations.to_bytes());
    let finished = confirmed.reveal(contributors);
    let reveals = each(&finished.reveals, |message| hex(&message.to_bytes()));
    let opening = hex(&finished.opening.as_ref().unwrap().to_bytes());
    let total = finished.total().unwrap();

    json!({
        "protocol": "federated-guild secure-sum 1",
        "terms": {
            "context": hex(&CONTEXT),
            "bound of each number": (1_u64 << 40).to_string(),
            "length": 3,
            "minimum group": SIZE,
            "minimum of contributors": 4,
            "threshold": session.threshold(),
        },
        "identity secrets": identity_secrets,
        "prepared states": prepared,
        "keys": keys,
        "session": hex(session.hash()),
        "shared states": shared_states,
        "shares": shares,
        "delivery to member 0": delivery,
        "values": values.iter().map(|values| values.iter().map(ToString::to_string).collect()).collect::<Vec<Vec<_>>>(),
        "contributed state of member 0": contributed_state,
        "contributors": hex(&contributors.to_bytes()),
        "contributions": contributions,
        "confirmations": confirmations,
        "reveals": reveals,
        "opening": opening,
        "total": total.values().iter().map(ToString::to_string).collect::<Vec<_>>(),
        "basis of the next sum": hex(&total.basis().hash),
    })
}

#[test]
fn a_run_with_fixed_secrets_gives_the_same_bytes() {
    let run = run();
    if std::env::var_os("UPDATE_VECTORS").is_some() {
        let text = serde_json::to_string_pretty(&run).unwrap() + "\n";
        std::fs::write(FILE, text).unwrap();
    }
    let stored: Value = serde_json::from_str(&std::fs::read_to_string(FILE).unwrap()).unwrap();
    assert_eq!(run, stored);
}
