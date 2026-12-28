//! The groups of the organization, and the ways into one.

mod create;
mod join;
mod start;

pub use create::CreateForm;
pub use join::JoinForm;
pub use start::start;

/// The organization is in another group now, so the form ended.
pub struct Entered;
