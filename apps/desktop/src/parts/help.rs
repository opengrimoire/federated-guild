//! A `?` that explains something. The text appears under the pointer, and also when the keyboard is on it.

use std::time::Duration;

use gpui::{
    App, ElementId, IntoElement, RenderOnce, Role, SharedString, Window, anchored, deferred, div,
    prelude::*, px,
};

use crate::app::keys::Back;
use crate::assets::Icon;
use crate::parts::focus::{own_focus, place_of};
use crate::parts::icon::icon;
use crate::parts::popup::POPUP;
use crate::parts::tooltip::{tooltip, tooltip_text};
use crate::texts::{common, language};
use crate::theme::{theme, u};

/// Time before the text appears. A person who goes to a `?` wants it.
const DELAY: Duration = Duration::from_millis(100);

/// A `?` with its text.
#[derive(IntoElement)]
pub struct Help {
    id: ElementId,
    text: SharedString,
}

/// A `?` that explains something.
pub fn help(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Help {
    Help {
        id: id.into(),
        text: text.into(),
    }
}

impl RenderOnce for Help {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx);
        let focus = own_focus(&self.id, window, cx);
        let is_reached = focus.is_focused(window) && window.last_input_was_keyboard();
        // The key to go back hides the explanation until the keyboard comes again.
        let is_hidden = window.use_keyed_state((self.id.clone(), "hidden"), cx, |_, _| false);
        if !is_reached {
            is_hidden.update(cx, |is_hidden, _| *is_hidden = false);
        }
        let is_shown = is_reached && !*is_hidden.read(cx);
        let shown = self.text.clone();
        div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(common::help(language(cx)))
            .aria_description(self.text.clone())
            .track_focus(&focus)
            .relative()
            .child(place_of(&focus))
            .flex_none()
            .p(u(1.0))
            .rounded(u(6.0))
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(move |style| style.border_color(colors.select))
            .text_color(colors.text_3)
            .hover(move |style| style.text_color(colors.text))
            .child(icon(Icon::Help).size(u(14.0)))
            .when(!is_shown, |mark| {
                mark.tooltip(move |_, cx| tooltip(shown.clone(), cx))
                    .tooltip_show_delay(DELAY)
            })
            .when(is_shown, |mark| {
                mark.on_action(move |_: &Back, _, cx| {
                    is_hidden.update(cx, |is_hidden, cx| {
                        *is_hidden = true;
                        cx.notify();
                    });
                })
                .child(
                    div().absolute().left_0().top_full().child(
                        deferred(
                            anchored().snap_to_window_with_margin(px(8.0)).child(
                                tooltip_text(None, self.text, cx)
                                    .debug_selector(|| "explanation".into()),
                            ),
                        )
                        .with_priority(POPUP),
                    ),
                )
            })
    }
}
