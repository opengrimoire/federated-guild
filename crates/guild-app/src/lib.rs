//! What the desktop app does, without a window.
//!
//! The app is a thin layer over this crate: a command calls one function, and each answer is a type of this crate. The interface gets codes and values, never a sentence, because the sentences are in its catalogs. `contract.json` has an example of every answer, and the interface reads it in its own tests, so both sides cannot differ.

mod desk;
mod fault;
mod key;
mod options;
mod preferences;
mod view;

pub use desk::App;
pub use fault::Fault;
pub use key::KeyPlace;
pub use options::Options;
pub use preferences::{Language, Preferences, Setting, Theme};
pub use view::{About, GroupView, Overview, Situation, StudyLine};

/// A result for the interface.
pub type Result<T, E = Fault> = std::result::Result<T, E>;

#[cfg(test)]
mod contract;
