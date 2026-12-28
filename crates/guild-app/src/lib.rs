//! What the desktop app does, without a window.
//!
//! The app is a thin layer over this crate: a command calls one function, and each answer is a type of this crate. The interface gets codes and values, never a sentence, because the sentences are in its catalogs. `contract.json` has an example of every answer, and the interface reads it in its own tests, so both sides cannot differ.

mod connection;
mod copies;
mod desk;
mod draft;
#[cfg(any(test, feature = "examples"))]
pub mod examples;
mod export;
mod fault;
mod groups;
mod key;
mod numbers;
mod options;
mod preferences;
mod study;
mod view;

pub use connection::{Answer, ColumnView, FileView, FindingView, LineView};
pub use desk::App;
pub use draft::{
    DraftCheck, DraftProblem, Flaw, MeasureDraft, SegmentDraft, Spot, StudyDraft, Template,
    USEFUL_GROUP,
};
pub use export::{NumbersWords, ResultWords};
pub use fault::Fault;
pub use groups::NewGroup;
pub use guild_compute::Spread;
pub use guild_member::Invited;
pub use guild_protocol::{GroupId, ProposalId};
pub use key::KeyPlace;
pub use numbers::{
    GroupNumbers, Most, NumbersLine, NumbersPage, NumbersPart, OwnNumbers, Part, Range, ResultLine,
    ResultPage, ResultPart, SumView, ValuesView,
};
pub use options::Options;
pub use preferences::{Language, Percent, Preferences, Setting, Theme, WindowPlace};
pub use study::{Exposure, StudyPage};
pub use view::{About, CopyState, GroupView, News, Overview, Situation, StudyLine, Work};

/// A result for the interface.
pub type Result<T, E = Fault> = std::result::Result<T, E>;

#[cfg(test)]
mod contract;
#[cfg(test)]
mod samples;
