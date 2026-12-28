//! A choice of yes or no.

use gpui::{
    App, ClickEvent, Div, ElementId, ParentElement, Role, SharedString, Stateful, Styled, Toggled,
    Window, div, prelude::*,
};

use crate::assets::Icon;
use crate::parts::focus::{own_focus, place_of};
use crate::parts::icon::icon;
use crate::parts::style::{TextStyles, on_first_line};
use crate::theme::{theme, u};

/// A choice of yes or no, with its text.
pub fn checkbox(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    is_checked: bool,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let colors = theme(cx);
    let (id, label) = (id.into(), label.into());
    let focus = own_focus(&id, window, cx);
    div()
        .id(id)
        .relative()
        .child(place_of(&focus))
        .role(Role::CheckBox)
        .aria_label(label.clone())
        .aria_toggled(if is_checked {
            Toggled::True
        } else {
            Toggled::False
        })
        .track_focus(&focus)
        .flex()
        .items_start()
        .gap(u(8.0))
        .py(u(4.0))
        .rounded(u(6.0))
        .body()
        .border_1()
        .border_color(gpui::transparent_black())
        .focus_visible(move |style| style.border_color(colors.select))
        .on_click(press)
        .child(on_first_line(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(u(18.0))
                .rounded(u(4.0))
                .border_1()
                .map(|mark| {
                    if is_checked {
                        mark.border_color(colors.accent)
                            .bg(colors.accent)
                            .text_color(colors.on_accent)
                            .child(icon(Icon::Check).size(u(14.0)))
                    } else {
                        mark.border_color(colors.rule_strong)
                    }
                }),
        ))
        .child(div().min_w_0().child(label))
}
