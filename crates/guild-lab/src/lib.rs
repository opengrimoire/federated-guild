//! Synthetic organizations, simulations and many members on one machine.
//!
//! `docs/scenarios.md` explains where each number comes from.

pub mod measure;
pub mod oracle;
mod random;
mod scenario;

pub use random::Random;
pub use scenario::{Difficulty, Effects, Line, Organization, Plan, Scenario};
