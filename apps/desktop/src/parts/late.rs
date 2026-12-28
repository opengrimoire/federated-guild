//! What a page shows while it waits.

use std::time::Duration;

use gpui::accesskit::Live;
use gpui::{
    AnyElement, App, Div, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    Styled, Window, div, prelude::*,
};

use crate::parts::style::TextStyles;
use crate::theme::{theme, u};

/// How long the app waits in silence for something that usually comes at once.
pub const PATIENCE: Duration = Duration::from_millis(500);

/// Something in the middle of an empty page, such as a problem and its action.
pub fn in_the_middle(children: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(u(12.0))
        .p(u(24.0))
        .body()
        .children(children)
}

/// A text in the middle about something that is on its way. It appears only when the wait is real.
#[derive(IntoElement)]
pub struct Late {
    id: ElementId,
    text: SharedString,
}

impl Late {
    /// Another identity starts another wait.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
        }
    }
}

impl RenderOnce for Late {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_late = window.use_keyed_state(self.id, cx, |_, cx| {
            cx.spawn(async move |is_late, cx| {
                cx.background_executor().timer(PATIENCE).await;
                // It can be here already, and then the text is gone.
                let _ = is_late.update(cx, |is_late, cx| {
                    *is_late = true;
                    cx.notify();
                });
            })
            .detach();
            false
        });
        in_the_middle(is_late.read(cx).then(|| {
            div()
                .id("late")
                .debug_selector(|| "late".into())
                .role(Role::Status)
                .aria_label(self.text.clone())
                .a11y_synthetic_children(|builder| builder.parent_node().set_live(Live::Polite))
                .text_color(theme(cx).text_2)
                .child(self.text)
                .into_any_element()
        }))
    }
}
