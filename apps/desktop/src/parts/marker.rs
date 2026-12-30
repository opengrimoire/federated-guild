//! The state of a thing in one or two words.

use gpui::{App, Div, ParentElement, SharedString, Styled};

use crate::assets::Icon;
use crate::parts::icon::icon;
use crate::parts::said::said;
use crate::parts::space::{XS, line};
use crate::parts::style::TextStyles;
use crate::theme::{theme, u};

/// Size of the icon.
const ICON: f32 = 14.0;

/// What a marker says about a thing. Each kind has its own icon, so the color is never the only difference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A person has to do something.
    NeedsYou,
    /// It waits for somebody else, or for a moment.
    Waits,
    /// The app works on it.
    Works,
    /// It ended well.
    Done,
    /// It ended without a result.
    Ended,
    /// Something is wrong.
    Problem,
    /// The person administers it.
    Yours,
}

impl Kind {
    fn icon(self) -> Icon {
        match self {
            Self::NeedsYou => Icon::Dot,
            Self::Waits => Icon::Clock,
            Self::Works => Icon::Loader,
            Self::Done => Icon::Check,
            Self::Ended => Icon::Nothing,
            Self::Problem => Icon::Warning,
            Self::Yours => Icon::You,
        }
    }
}

/// A small icon and a word in one line. Only the icon of two kinds has a color: the one that needs the person and the problem.
pub fn marker(kind: Kind, text: impl Into<SharedString>, cx: &App) -> Div {
    let colors = theme(cx);
    let (picture, words) = match kind {
        Kind::NeedsYou => (colors.select, colors.text),
        Kind::Problem => (colors.problem, colors.text),
        Kind::Waits | Kind::Works | Kind::Done | Kind::Ended | Kind::Yours => {
            (colors.text_2, colors.text_2)
        }
    };
    line(XS)
        .flex_none()
        .note()
        .text_color(words)
        .child(icon(kind.icon()).size(u(ICON)).text_color(picture))
        .child(said(text))
}
