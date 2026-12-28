//! The sizes and the text that all controls share.

use std::sync::Arc;

use gpui::{Div, FontFeatures, FontWeight, IntoElement, ParentElement, Styled, div};

use crate::theme::t;

/// Height of a control.
pub const CONTROL: f32 = 32.0;
/// Height of a control of the title bar.
pub const SMALL_CONTROL: f32 = 28.0;

/// Largest width of a text that a person reads.
pub const PROSE: f32 = 480.0;
/// Size of usual text.
pub const BODY: f32 = 14.0;
/// Size of small text.
pub const NOTE: f32 = 12.5;

/// Height of a line of usual text.
const LINE: f32 = 20.0;

/// A small thing in the middle of the first line of the usual text beside it.
pub fn on_first_line(thing: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(t(LINE))
        .child(thing)
}

/// Digits with the same width, so that the numbers of a column line up.
pub fn same_width_digits() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".to_owned(), 1)]))
}

/// Styles for text.
pub trait TextStyles: Styled + Sized {
    /// The question of a study.
    fn question(self) -> Self {
        self.text_size(t(24.0))
            .line_height(t(31.0))
            .font_weight(FontWeight::SEMIBOLD)
    }

    /// The name of a page.
    fn title(self) -> Self {
        self.text_size(t(20.0))
            .line_height(t(26.0))
            .font_weight(FontWeight::SEMIBOLD)
    }

    /// The name of a part.
    fn section(self) -> Self {
        self.text_size(t(16.0))
            .line_height(t(22.0))
            .font_weight(FontWeight::SEMIBOLD)
    }

    /// Usual text.
    fn body(self) -> Self {
        self.text_size(t(BODY)).line_height(t(LINE))
    }

    /// Small text.
    fn note(self) -> Self {
        self.text_size(t(NOTE)).line_height(t(16.0))
    }

    /// Text for columns of numbers.
    fn numbers(self) -> Self {
        self.font_features(same_width_digits())
    }
}

impl<T: Styled> TextStyles for T {}
