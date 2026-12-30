//! A question mark that explains the thing beside it.

use std::time::Duration;

use gpui::{App, ElementId, IntoElement, RenderOnce, Role, ScrollHandle, Window, div, prelude::*};

use crate::app::keys::Back;
use crate::assets::Icon;
use crate::parts::detail::{Detail, seen};
use crate::parts::focus::{own_focus, place_of};
use crate::parts::icon::icon;
use crate::parts::popup::{EDGE, popup};
use crate::parts::scroll::{Scroll, keys_scroll};
use crate::parts::style::TextStyles;
use crate::parts::tooltip::tooltip;
use crate::texts::{common, language};
use crate::theme::{theme, u};

/// Time before the text appears under the pointer.
const DELAY: Duration = Duration::from_millis(100);
/// Largest width of the open text.
const WIDTH: f32 = 320.0;

/// A question mark with a text that explains a control or a word.
///
/// The text appears under the pointer. A press, Enter or Space opens the same text beside the mark, because a tooltip needs a pointer. A text that is higher than the room beside the mark scrolls with the wheel and with the keys. A screen reader gets the text as the description of the mark.
#[derive(IntoElement)]
pub struct Help {
    id: ElementId,
    text: Detail,
}

/// A question mark that explains with this text.
pub fn help(id: impl Into<ElementId>, text: impl Into<Detail>) -> Help {
    Help {
        id: id.into(),
        text: text.into(),
    }
}

impl RenderOnce for Help {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx);
        let focus = own_focus(&self.id, window, cx);
        let open = window.use_keyed_state((self.id.clone(), "open"), cx, |_, _| false);
        // The text belongs to the mark that has the keyboard. It closes when the keyboard goes on.
        let is_open = *open.read(cx) && focus.is_focused(window);
        if !is_open && *open.read(cx) {
            open.update(cx, |open, _| *open = false);
        }
        let close = {
            let open = open.clone();
            move |_: &mut Window, cx: &mut App| {
                open.update(cx, |open, cx| {
                    *open = false;
                    cx.notify();
                });
            }
        };
        let scroll = window
            .use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        let text = is_open.then(|| {
            let lines = div().id("help-lines").child(
                div()
                    .debug_selector(|| "help-lines".into())
                    .max_w(u(WIDTH))
                    .p(u(4.0))
                    .child(seen(&self.text)),
            );
            // A text that is higher than the room beside the mark scrolls, so no part of it is lost. The focus stays on the mark, and its keys scroll the text.
            let lines = Scroll::new("help-scroll", lines)
                .track(&scroll)
                .inset(0.0)
                .outside(EDGE)
                .floating()
                .without_focus();
            let text = div()
                .id("help-text")
                .debug_selector(|| "help-text".into())
                .note()
                .text_color(colors.text_2)
                // A press on the text leaves the focus on the mark, so the text stays open.
                .on_any_mouse_down(|_, window, _| window.prevent_default())
                .child(lines);
            popup(text, close.clone(), window, cx)
        });
        let view = window.current_view();
        let (pressed, left, shown) = (open.clone(), close, self.text.in_one_line());
        let selector = self.id.clone();
        div()
            .id(self.id)
            .debug_selector(move || selector.to_string())
            .relative()
            .role(Role::Button)
            .aria_label(common::help(language(cx)))
            .aria_description(self.text.in_one_line())
            .aria_expanded(is_open)
            .track_focus(&focus)
            .child(place_of(&focus))
            .flex_none()
            .p(u(2.0))
            .rounded(u(6.0))
            .border_1()
            .border_color(gpui::transparent_black())
            .text_color(if is_open { colors.text } else { colors.text_3 })
            .hover(move |style| style.text_color(colors.text))
            .focus_visible(move |style| style.border_color(colors.select))
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                pressed.update(cx, |open, cx| {
                    *open = !is_open;
                    cx.notify();
                });
            })
            .on_action(move |_: &Back, window, cx| {
                if is_open {
                    left(window, cx);
                } else {
                    cx.propagate();
                }
            })
            .child(icon(Icon::Help).size(u(14.0)))
            .map(|mark| {
                if is_open {
                    keys_scroll(mark, &scroll, view)
                } else {
                    mark.tooltip(move |_, cx| tooltip(shown.clone(), cx))
                        .tooltip_show_delay(DELAY)
                }
            })
            .children(text)
    }
}
