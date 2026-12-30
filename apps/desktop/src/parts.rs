//! The controls that all screens share.

pub mod beside;
pub mod button;
pub mod copy_field;
pub mod cut;
pub mod detail;
pub mod dialog;
pub mod disabled;
pub mod doing;
pub mod drop;
pub mod empty;
pub mod facts;
pub mod field;
pub mod focus;
pub mod fold;
pub mod frame;
pub mod heading;
pub mod help;
pub mod icon;
pub mod labelled;
pub mod late;
pub mod list;
pub mod marker;
pub mod members;
pub mod news;
pub mod notice;
pub mod options;
pub mod page;
pub mod period;
pub mod popup;
pub mod problem;
pub mod recent;
pub mod row;
pub mod said;
pub mod scroll;
pub mod segmented;
pub mod select;
pub mod setting;
pub mod space;
pub mod steps;
pub mod style;
pub mod switch;
pub mod table;
pub mod tooltip;

#[cfg(test)]
mod tests;

/// Gives the controls their own keys.
pub fn bind(cx: &mut gpui::App) {
    field::bind(cx);
    table::bind(cx);
}
