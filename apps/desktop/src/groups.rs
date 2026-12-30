//! The groups of the organization, and the ways into one.

use guild_app::GroupId;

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

/// The organization has another group now, so the form ended.
#[derive(Clone, Copy)]
pub enum Entered {
    /// It joined a group with an invitation.
    Joined,
    /// It created this group.
    Created(GroupId),
}

/// A page asks the window to open a group, where the person writes the next invitation.
pub struct OpensGroup(pub GroupId);
