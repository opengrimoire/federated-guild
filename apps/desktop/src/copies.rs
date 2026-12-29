//! Copies of the data, for another computer or after a loss.

mod make;
mod restore;

pub use make::{Copies, key_dialog, make, offer};
pub use restore::RestoreForm;
