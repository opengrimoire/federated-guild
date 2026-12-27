//! Random numbers for logins, and the tokens that they give. A restart forgets both, and the clients log in again.

use std::collections::HashMap;
use std::sync::Mutex;

use guild_protocol::{GroupId, NONCE};
use guild_secagg::Identity;
use hkdf::Hkdf;
use rand_core::CryptoRng;
use sha2::{Digest, Sha256};

use crate::limits::lock;

/// Seconds to answer a random number.
const NONCE_SECONDS: i64 = 60;
/// Seconds that a token works.
const TOKEN_SECONDS: i64 = 12 * 60 * 60;
/// Tokens of one key in one group. An older one stops when there are more.
const TOKENS: usize = 4;

/// Who sends a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Caller {
    /// The group of the login.
    pub group: GroupId,
    /// The key.
    pub identity: Identity,
    /// Whether it is the key of the administrator of the group.
    pub administrator: bool,
}

#[derive(Debug)]
struct Entry {
    caller: Caller,
    end: i64,
}

/// The logins of the running program.
#[derive(Debug)]
pub struct Logins {
    secret: [u8; 32],
    /// By the hash of the token, so the time of a search says nothing about a token.
    tokens: Mutex<HashMap<[u8; 32], Entry>>,
}

impl Logins {
    /// Starts without logins.
    pub fn new(rng: &mut impl CryptoRng) -> Self {
        let mut secret = [0; 32];
        rng.fill_bytes(&mut secret);
        Self {
            secret,
            tokens: Mutex::default(),
        }
    }

    /// A number for one login. The server does not store it, so nobody can fill the memory with them.
    pub fn nonce(&self, group: &GroupId, now: i64) -> [u8; NONCE] {
        let time = now.to_be_bytes();
        let mut nonce = [0; NONCE];
        let (start, end) = nonce.split_at_mut(time.len());
        start.copy_from_slice(&time);
        // HKDF gives this short output without an error.
        let expanded = Hkdf::<Sha256>::new(None, &self.secret)
            .expand_multi_info(&[b"federated-guild/nonce/1\0", &time, &group.0], end);
        debug_assert!(expanded.is_ok());
        nonce
    }

    /// Whether this server gave a number a short time ago.
    pub fn knows(&self, nonce: &[u8; NONCE], group: &GroupId, now: i64) -> bool {
        nonce.first_chunk().is_some_and(|time| {
            let time = i64::from_be_bytes(*time);
            let fresh = time <= now && now.saturating_sub(time) <= NONCE_SECONDS;
            // A new hash of both sides hides how many bytes are equal.
            fresh && Sha256::digest(self.nonce(group, time)) == Sha256::digest(nonce)
        })
    }

    /// Makes a token for a caller that proved its key.
    pub fn enter(&self, caller: Caller, now: i64, rng: &mut impl CryptoRng) -> [u8; 32] {
        let mut token = [0; 32];
        rng.fill_bytes(&mut token);
        let mut tokens = lock(&self.tokens);
        tokens.retain(|_, entry| entry.end > now);
        let mut own: Vec<_> = tokens
            .iter()
            .filter(|(_, entry)| entry.caller == caller)
            .map(|(hash, entry)| (entry.end, *hash))
            .collect();
        own.sort_unstable();
        for (_, hash) in own.iter().rev().skip(TOKENS - 1) {
            tokens.remove(hash);
        }
        let entry = Entry {
            caller,
            end: now.saturating_add(TOKEN_SECONDS),
        };
        tokens.insert(Sha256::digest(token).into(), entry);
        token
    }

    /// Who has a token.
    pub fn caller(&self, token: &[u8], now: i64) -> Option<Caller> {
        let hash: [u8; 32] = Sha256::digest(token).into();
        lock(&self.tokens)
            .get(&hash)
            .filter(|entry| entry.end > now)
            .map(|entry| entry.caller)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guild_secagg::system_random;

    const GROUP: GroupId = GroupId([1; 32]);
    const NOW: i64 = 1_000_000;

    #[test]
    fn a_number_is_only_for_one_group_server_and_minute() {
        let logins = Logins::new(&mut system_random());
        let nonce = logins.nonce(&GROUP, NOW);
        assert!(logins.knows(&nonce, &GROUP, NOW));
        assert!(logins.knows(&nonce, &GROUP, NOW + NONCE_SECONDS));
        assert!(!logins.knows(&nonce, &GROUP, NOW + NONCE_SECONDS + 1));
        assert!(!logins.knows(&nonce, &GROUP, NOW - 1));
        assert!(!logins.knows(&nonce, &GroupId([2; 32]), NOW));
        assert!(!Logins::new(&mut system_random()).knows(&nonce, &GROUP, NOW));
        let mut later = nonce;
        later[7] += 1;
        assert!(!logins.knows(&later, &GROUP, NOW + 1));
    }

    #[test]
    fn a_token_ends() {
        let logins = Logins::new(&mut system_random());
        let caller = Caller {
            group: GROUP,
            identity: Identity([1; 32]),
            administrator: false,
        };
        let token = logins.enter(caller, NOW, &mut system_random());
        assert_eq!(logins.caller(&token, NOW), Some(caller));
        assert_eq!(logins.caller(&token, NOW + TOKEN_SECONDS), None);
        assert_eq!(logins.caller(&[0; 32], NOW), None);
        for second in 1..=TOKENS {
            assert_eq!(logins.caller(&token, NOW), Some(caller));
            logins.enter(caller, NOW + second as i64, &mut system_random());
        }
        assert_eq!(logins.caller(&token, NOW), None, "too many tokens");
    }
}
