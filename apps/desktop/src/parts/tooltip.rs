//! The small text that explains a control under the pointer.

use std::time::Duration;

use gpui::{
    AnyView, App, Context, Div, IntoElement, ParentElement, Render, SharedString, Window, div,
    prelude::*,
};

use crate::assets::FONT;
use crate::parts::style::TextStyles;
use crate::theme::{theme, u};

/// Time before a tooltip appears.
pub const TOOLTIP_DELAY: Duration = Duration::from_millis(400);

/// The text of a tooltip.
pub struct Tooltip {
    text: SharedString,
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        tooltip_text(self.text.clone(), cx).debug_selector(|| "tooltip".into())
    }
}

/// The box of a tooltip with its text.
///
/// The text is a block, not a flex column: GPUI sizes a column before it knows its width, so the box would have the height of text that does not wrap.
pub fn tooltip_text(text: SharedString, cx: &App) -> Div {
    let colors = theme(cx);
    tooltip_card(cx)
        .px(u(10.0))
        .py(u(6.0))
        .max_w(u(320.0))
        .text_color(colors.text_2)
        .child(div().child(text))
}

/// The box of a tooltip, without its content.
pub fn tooltip_card(cx: &App) -> Div {
    let colors = theme(cx);
    div()
        .m(u(4.0))
        .rounded(u(6.0))
        .border_1()
        .border_color(colors.rule)
        .bg(colors.raised)
        .shadow_md()
        // A tooltip is outside of the view that sets the font.
        .font_family(FONT)
        .note()
}

/// A tooltip with one text.
pub fn tooltip(text: impl Into<SharedString>, cx: &mut App) -> AnyView {
    let text = text.into();
    cx.new(|_| Tooltip { text }).into()
}
