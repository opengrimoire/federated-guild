//! The groups of the organization, and the ways into one.

mod create;
mod invitations;
mod join;
mod page;
mod start;

pub use create::CreateForm;
pub use invitations::Invitations;
pub use join::JoinForm;
#[cfg(test)]
pub use join::ROOM as JOIN_ROOM;
pub use page::GroupsPage;
pub use start::start;

/// The organization is in another group now, so the form ended.
pub struct Entered;
