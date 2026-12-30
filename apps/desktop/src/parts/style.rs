//! The sizes and the text that all controls share.

use std::sync::Arc;

use gpui::{
    Div, FontFeatures, FontWeight, IntoElement, ParentElement, ShapedLine, SharedString, Styled,
    TextRun, TextStyle, Window, div,
};

use crate::theme::t;

/// Height of a control.
pub const CONTROL: f32 = 32.0;
/// Height of a control of the title bar.
pub const SMALL_CONTROL: f32 = 28.0;

/// Largest width of the main column of a page.
pub const MAIN_COLUMN: f32 = 720.0;
/// Width of the side panel of a page.
pub const SIDE_PANEL: f32 = 320.0;
/// Largest width of a text that a person reads.
pub const PROSE: f32 = 480.0;
/// Width of the label of a row, such as the name of a fact or of a setting.
pub const LABEL: f32 = 160.0;
/// Size of usual text.
pub const BODY: f32 = 14.0;
/// Size of small text.
pub const NOTE: f32 = 12.5;

/// Height of a line of usual text.
pub const LINE: f32 = 20.0;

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

/// Prepares a text in one line, to measure or to paint it.
pub fn shape(text: &SharedString, style: &TextStyle, window: &Window) -> ShapedLine {
    let run = TextRun {
        len: text.len(),
        font: style.font(),
        color: style.color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let size = style.font_size.to_pixels(window.rem_size());
    let system = window.text_system();
    system.shape_line(text.clone(), size, &[run], None)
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
