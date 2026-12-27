//! The server that adds protected numbers for many separate groups.
//!
//! It never has a number of one organization in a form that it can read. `docs/privacy.md` says what it does see.

pub mod config;
mod error;
pub mod http;
pub mod lifecycle;
pub mod limits;
pub mod listener;
pub mod logins;
mod report;
mod serve;
pub mod service;
mod store;
mod worker;

pub use error::{Error, Result};
pub use report::report;
pub use serve::serve;
pub use service::Service;

#[cfg(test)]
mod tests;
