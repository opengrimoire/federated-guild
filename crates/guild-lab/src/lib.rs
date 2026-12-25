//! Synthetic organizations, simulations and many members on one machine.
//!
//! `docs/scenarios.md` explains where each number comes from.

pub mod bridge;
pub mod checks;
pub mod demo;
mod federation;
pub mod files;
mod leaks;
pub mod measure;
pub mod oracle;
mod random;
mod scenario;
pub mod town;

pub use random::Random;
pub use scenario::{Difficulty, Effects, Line, Organization, Plan, Scenario};
