//! The sizes and the text that all controls share.

use std::sync::Arc;

use gpui::{FontFeatures, FontWeight, Styled};

use crate::theme::t;

/// Height of a control.
pub const CONTROL: f32 = 32.0;
/// Height of a control of the title bar.
pub const SMALL_CONTROL: f32 = 28.0;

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
        self.text_size(t(14.0)).line_height(t(20.0))
    }

    /// Small text.
    fn note(self) -> Self {
        self.text_size(t(12.5)).line_height(t(16.0))
    }

    /// Text for columns of numbers.
    fn numbers(self) -> Self {
        self.font_features(same_width_digits())
    }
}

impl<T: Styled> TextStyles for T {}
