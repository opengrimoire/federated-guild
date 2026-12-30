//! The page of one study: what it asks, what leaves this computer, who sees it, and the decision.

mod asked;
mod manage;
mod numbers;
mod own_file;
mod page;
mod people;
mod seen;
mod shows;
mod state;

#[cfg(any(test, feature = "scenes"))]
pub(crate) use manage::Act;
pub use numbers::Numbers;
pub use page::{Decided, StudyView};
pub use people::{people, people_line};
pub use seen::{HasLines, Seen, exposed, sees};
pub(crate) use shows::{Mark, Step, in_list};

use gpui::{App, FontWeight, Role, SharedString, Stateful, div, prelude::*};

use crate::parts::heading::section;
use crate::parts::space::XL;

/// The rows of the page that open. One is open at a time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Row {
    /// What is asked.
    Asked,
    /// Who takes part.
    People,
    /// What stays on this computer.
    Stays,
    /// What leaves this computer.
    Leaves,
}

impl Row {
    /// The identity of the row on the page.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Asked => "asked",
            Self::People => "people",
            Self::Stays => "stays",
            Self::Leaves => "what-leaves",
        }
    }
}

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
        .mt(XL)
        .child(section(name, cx))
}

/// The value that the others in its part describe.
fn strong(value: impl IntoElement) -> gpui::Div {
    div()
        .min_w_0()
        .font_weight(FontWeight::SEMIBOLD)
        .child(value)
}
