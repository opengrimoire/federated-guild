//! The runtime of a member, shared by the app and the program without a screen.
//!
//! It holds the keys of the organization, checks each study against the local rules, calculates with the local rows and moves the protocol forward. It asks the server again and again, so no organization opens a port. The same runtime does the work of the administrator of a group.

mod client;
mod copy;
mod disclosure;
mod error;
mod folder;
mod lifecycle;
mod runtime;
mod store;
mod sum;
mod transport;
mod vault;

pub use copy::restore;
pub use disclosure::{Disclosure, SentSum};
pub use error::{Error, Result};
pub use folder::{Folder, Lock};
pub use lifecycle::{Stop, StudyState};
pub use runtime::{
    Clock, GroupView, InvitationView, Invited, LastCopy, Membership, Pace, Report, Runtime,
    StudyView, Trouble, system_clock,
};
pub use store::{Snapshot, StudyResult};
pub use transport::{Method, Network, Request, Response, Transport, TransportError};
pub use vault::VaultKey;

#[cfg(test)]
mod tests;
