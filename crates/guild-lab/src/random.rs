//! Random numbers that are the same for the same seed on every computer.

use chacha20::ChaCha20;
use chacha20::cipher::{KeyIvInit, StreamCipher};

const BUFFER: usize = 256;

/// A sequence of random numbers. Two different streams of one seed are independent, so a new organization does not change the others.
pub struct Random {
    cipher: ChaCha20,
    buffer: [u8; BUFFER],
    used: usize,
    spare: Option<f64>,
}

impl Random {
    /// Starts one stream of a seed.
    pub fn new(seed: u64, stream: u64) -> Self {
        let mut key = [0; 32];
        key[..8].copy_from_slice(&seed.to_le_bytes());
        let mut nonce = [0; 12];
        nonce[..8].copy_from_slice(&stream.to_le_bytes());
        Self {
            cipher: ChaCha20::new(&key.into(), &nonce.into()),
            buffer: [0; BUFFER],
            used: BUFFER,
            spare: None,
        }
    }

    fn bits(&mut self) -> u64 {
        if self.used == BUFFER {
            self.buffer = [0; BUFFER];
            self.cipher.apply_keystream(&mut self.buffer);
            self.used = 0;
        }
        let mut bytes = [0; 8];
        bytes.copy_from_slice(&self.buffer[self.used..self.used + 8]);
        self.used += 8;
        u64::from_le_bytes(bytes)
    }

    /// A number from zero to one, without one.
    pub fn unit(&mut self) -> f64 {
        (self.bits() >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// A number between two others.
    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    /// A position in a list of `count` elements.
    pub fn below(&mut self, count: usize) -> usize {
        ((self.unit() * count as f64) as usize).min(count.saturating_sub(1))
    }

    /// Whether something with this probability happens.
    pub fn chance(&mut self, probability: f64) -> bool {
        self.unit() < probability
    }

    /// A number from the normal distribution with average zero and deviation one.
    pub fn normal(&mut self) -> f64 {
        if let Some(spare) = self.spare.take() {
            return spare;
        }
        let radius = (-2.0 * (1.0 - self.unit()).ln()).sqrt();
        let (sine, cosine) = (std::f64::consts::TAU * self.unit()).sin_cos();
        self.spare = Some(radius * sine);
        radius * cosine
    }

    /// A number from the Laplace distribution with average zero.
    pub fn laplace(&mut self, scale: f64) -> f64 {
        let size = -scale * (1.0 - self.unit()).ln();
        if self.chance(0.5) { size } else { -size }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_repeats_and_a_stream_does_not() {
        let numbers = |seed, stream| {
            let mut random = Random::new(seed, stream);
            (0..100).map(|_| random.bits()).collect::<Vec<_>>()
        };
        assert_eq!(numbers(1, 2), numbers(1, 2));
        assert_ne!(numbers(1, 2), numbers(1, 3));
        assert_ne!(numbers(1, 2), numbers(2, 2));
    }

    #[test]
    fn the_distributions_have_the_expected_size() {
        let mut random = Random::new(7, 0);
        let mut moments = |draw: fn(&mut Random) -> f64| {
            let numbers: Vec<f64> = (0..200_000).map(|_| draw(&mut random)).collect();
            let mean = numbers.iter().sum::<f64>() / 200_000.0;
            let square = numbers.iter().map(|number| number * number).sum::<f64>() / 200_000.0;
            (mean, square)
        };
        let close = |(mean, square): (f64, f64), expected: (f64, f64)| {
            (mean - expected.0).abs() < 0.02 && (square - expected.1).abs() < 0.05
        };
        assert!(close(moments(Random::unit), (0.5, 1.0 / 3.0)));
        assert!(close(moments(Random::normal), (0.0, 1.0)));
        assert!(close(moments(|random| random.laplace(1.0)), (0.0, 2.0)));
    }
}
