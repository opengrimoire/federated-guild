//! Fixed-point encoding and the secure sum, without network, clock or storage.
//!
//! `docs/secure-sum.md` specifies the protocol. A member goes through [`Prepared`], [`Shared`], [`Contributed`], [`Confirmed`] and [`Waiting`]. The server has no states: it stores messages, checks them with a [`Session`], and calls [`recover`]. Both sides then calculate the total with an [`OpeningCheck`], and only that gives a [`CheckedTotal`].

mod crypto;
mod error;
mod member;
mod members;
mod messages;
mod opening;
mod server;
mod session;
mod terms;

pub use crypto::{Identity, system_random};
pub use ed25519_dalek::SigningKey;
pub use error::Error;
pub use member::{Confirmed, Contributed, Prepared, Shared, Waiting};
pub use members::Members;
pub use messages::{Confirmation, Confirmations, Contribution, Delivery, Keys, Reveal, Shares};
pub use opening::{CheckedTotal, Opening, OpeningCheck};
pub use server::{deliver, recover};
pub use session::{Basis, Session, threshold};
pub use terms::{Bounds, MAX_GROUP, MAX_LENGTH, MIN_CONTRIBUTORS, Terms};

#[cfg(test)]
mod tests;
