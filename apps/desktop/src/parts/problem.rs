//! A problem in a sentence.

use gpui::{App, Div, ElementId, ParentElement, SharedString, Stateful, Styled, div};

use crate::assets::Icon;
use crate::parts::icon::icon;
use crate::parts::news::silent_news;
use crate::parts::style::{TextStyles, on_first_line};
use crate::theme::{theme, u};

/// A problem in a sentence. A screen reader says it when it appears. The icon has the color, so the text stays easy to read.
pub fn problem(text: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let text = text.into();
    silent_news(ElementId::Name(text.clone()), text.clone())
        .max_w_full()
        .flex()
        .gap(u(8.0))
        .body()
        .child(on_first_line(
            icon(Icon::Warning).text_color(theme(cx).problem),
        ))
        .child(div().flex_1().min_w_0().child(text))
}
