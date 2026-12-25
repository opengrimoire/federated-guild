//! Limits of rate and connections.

use std::collections::HashMap;
use std::hash::Hash;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Takes a lock also after a panic of another thread. The content of every lock of the server is valid after each statement.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What counts as one address: an IPv4 address or the first 64 bits of an IPv6 address, because one customer gets all of those.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// An IPv4 address, also when it is written inside an IPv6 address.
    V4([u8; 4]),
    /// The network part of an IPv6 address.
    V6([u16; 4]),
}

impl From<IpAddr> for Source {
    fn from(address: IpAddr) -> Self {
        match address.to_canonical() {
            IpAddr::V4(address) => Self::V4(address.octets()),
            IpAddr::V6(address) => {
                let [a, b, c, d, ..] = address.segments();
                Self::V6([a, b, c, d])
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Bucket {
    tokens: f64,
    updated: Instant,
}

/// Allows a burst of requests for each key, and then a constant rate. It remembers a limited number of keys.
#[derive(Debug)]
pub struct RateLimiter<K> {
    buckets: Mutex<HashMap<K, Bucket>>,
    burst: f64,
    per_second: f64,
    most_keys: usize,
}

impl<K: Eq + Hash> RateLimiter<K> {
    /// Makes a limiter.
    pub fn new(burst: u32, per_second: u32, most_keys: usize) -> Self {
        Self {
            buckets: Mutex::default(),
            burst: f64::from(burst.max(1)),
            per_second: f64::from(per_second.max(1)),
            most_keys,
        }
    }

    fn tokens(&self, bucket: &Bucket, now: Instant) -> f64 {
        let elapsed = now.saturating_duration_since(bucket.updated).as_secs_f64();
        (bucket.tokens + elapsed * self.per_second).min(self.burst)
    }

    /// Counts one request. Returns whether it is allowed.
    pub fn allow(&self, key: K, now: Instant) -> bool {
        let mut buckets = lock(&self.buckets);
        if !buckets.contains_key(&key) && buckets.len() >= self.most_keys {
            // A key that is full again is the same as an unknown one.
            buckets.retain(|_, bucket| self.tokens(bucket, now) < self.burst);
            if buckets.len() >= self.most_keys {
                return false;
            }
        }
        let bucket = buckets.entry(key).or_insert(Bucket {
            tokens: self.burst,
            updated: now,
        });
        let tokens = self.tokens(bucket, now);
        let allowed = tokens >= 1.0;
        *bucket = Bucket {
            tokens: if allowed { tokens - 1.0 } else { tokens },
            updated: now,
        };
        allowed
    }
}

/// Counts open connections, in total and for each address.
#[derive(Clone, Debug)]
pub struct Connections {
    open: Arc<Mutex<HashMap<Source, usize>>>,
    most: usize,
    most_per_source: usize,
}

impl Connections {
    /// Makes a counter with two limits.
    pub fn new(most: usize, most_per_source: usize) -> Self {
        Self {
            open: Arc::default(),
            most,
            most_per_source,
        }
    }

    /// Takes a place, or nothing when a limit is reached.
    pub fn enter(&self, source: Source) -> Option<Place> {
        let mut open = lock(&self.open);
        let total: usize = open.values().sum();
        let own = open.get(&source).copied().unwrap_or(0);
        if total >= self.most || own >= self.most_per_source {
            return None;
        }
        open.insert(source, own + 1);
        Some(Place {
            open: Arc::clone(&self.open),
            source,
        })
    }
}

/// The place of one connection. It is free again when this value ends.
#[derive(Debug)]
pub struct Place {
    open: Arc<Mutex<HashMap<Source, usize>>>,
    source: Source,
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut open = lock(&self.open);
        if let Some(own) = open.get_mut(&self.source) {
            *own = own.saturating_sub(1);
            if *own == 0 {
                open.remove(&self.source);
            }
        }
    }
}

/// Longest time for the start of an encrypted connection.
pub const HANDSHAKE: Duration = Duration::from_secs(10);
/// Longest time to receive a request with its content, and to answer it.
pub const REQUEST: Duration = Duration::from_secs(300);
/// Addresses and members that the limiters remember.
pub const KEYS: usize = 10_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_ends_and_comes_back() {
        let limiter = RateLimiter::new(3, 2, 10);
        let start = Instant::now();
        assert!((0..3).all(|_| limiter.allow("one", start)));
        assert!(!limiter.allow("one", start));
        assert!(limiter.allow("other", start));
        let later = start + Duration::from_millis(1100);
        assert!(limiter.allow("one", later));
        assert!(limiter.allow("one", later));
        assert!(!limiter.allow("one", later));
    }

    #[test]
    fn many_keys_do_not_fill_the_memory() {
        let limiter = RateLimiter::new(2, 1, 5);
        let start = Instant::now();
        assert!((0..5).all(|key| limiter.allow(key, start)));
        assert!(!limiter.allow(5, start));
        assert!(limiter.allow(5, start + Duration::from_secs(5)));
        assert_eq!(lock(&limiter.buckets).len(), 1);
    }

    #[test]
    fn one_ipv6_customer_is_one_source() {
        let source = |text: &str| Source::from(text.parse::<IpAddr>().unwrap());
        assert_eq!(source("2001:db8:1:2::1"), source("2001:db8:1:2:ffff::9"));
        assert_ne!(source("2001:db8:1:2::1"), source("2001:db8:1:3::1"));
        assert_eq!(source("::ffff:192.0.2.1"), source("192.0.2.1"));
    }

    #[test]
    fn a_place_is_free_after_the_connection() {
        let connections = Connections::new(3, 2);
        let (one, other) = (Source::V4([1; 4]), Source::V4([2; 4]));
        let first = connections.enter(one);
        let second = connections.enter(one);
        assert!(first.is_some() && second.is_some());
        assert!(connections.enter(one).is_none(), "limit of one address");
        let third = connections.enter(other);
        assert!(third.is_some());
        assert!(connections.enter(other).is_none(), "limit of all");
        drop(first);
        assert!(connections.enter(one).is_some());
    }
}
