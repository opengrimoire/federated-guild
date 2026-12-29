//! A short text that a screen reader says when it changes.

use gpui::accesskit::Live;
use gpui::{Div, ElementId, Role, SharedString, Stateful, div, prelude::*};

/// Shows a text and lets a screen reader say it. Without a text it stays there empty, because a reader only says changes of what it knows.
pub fn news(id: impl Into<ElementId>, text: Option<SharedString>) -> Stateful<Div> {
    silent_news(id, text.clone().unwrap_or_default()).children(text)
}

/// The same for a text that the page already shows in another way.
pub fn silent_news(id: impl Into<ElementId>, text: SharedString) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Status)
        .aria_label(text)
        .a11y_synthetic_children(|builder| builder.parent_node().set_live(Live::Polite))
}
