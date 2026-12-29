//! The page of one study: what it asks, what leaves this computer, who sees it, and the decision.

mod asked;
mod manage;
mod numbers;
mod own_file;
mod page;
mod people;
mod seen;
mod state;

#[cfg(any(test, feature = "scenes"))]
pub(crate) use manage::Act;
pub use numbers::Numbers;
pub use page::{Decided, StudyView};
pub use people::people;
pub use seen::{exposed, sees};

use gpui::{App, FontWeight, Role, SharedString, Stateful, div, prelude::*, px};

use crate::parts::heading::section;
use crate::theme::{theme, u};

/// A part of the page with its name.
pub(crate) fn part(
    id: &'static str,
    name: impl Into<SharedString>,
    cx: &App,
) -> Stateful<gpui::Div> {
    let name = name.into();
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(name.clone())
        .mt(u(32.0))
        .child(section(name, cx))
}

/// The part with what leaves this computer. A strong line is the edge of the computer: above it everything stays.
pub(crate) fn border(
    id: &'static str,
    name: impl Into<SharedString>,
    cx: &App,
) -> Stateful<gpui::Div> {
    let name = name.into();
    let heading = section(name.clone(), cx)
        .border_b(px(0.0))
        .pb(px(0.0))
        .mb(u(8.0));
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(name)
        .debug_selector(move || id.to_owned())
        .relative()
        .mt(u(32.0))
        .pt(u(16.0))
        .border_t_2()
        .border_color(theme(cx).text)
        .child(heading)
}

/// The value that the others in its part describe.
fn strong(value: impl IntoElement) -> gpui::Div {
    div()
        .min_w_0()
        .font_weight(FontWeight::SEMIBOLD)
        .child(value)
}
