//! The result of a study: one chart, its averages and its table for each part.

mod chart;
mod mark;
mod page;
mod save;
mod scale;
mod view;

pub use page::ResultView;
pub use save::{Contents, SaveTable};
