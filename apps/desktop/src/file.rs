//! The page that connects a file of the organization with what a study asks for.

mod asked;
pub mod columns;
mod date;
pub mod findings;
mod joins;
mod lines;
mod number;
mod page;
mod reading;
mod rows;
mod segment;
mod sources;
mod steps;

pub use page::{Connected, FilePage};
pub use steps::Step;
