//! A text in one line that can be too long for its place, such as a name that somebody else wrote.

use gpui::{
    App, ElementId, IntoElement, Pixels, RenderOnce, Role, SharedString, Window, canvas, div,
    prelude::*,
};

use crate::parts::style::shape;
use crate::parts::tooltip::{TOOLTIP_DELAY, tooltip};

/// A text in one line. If its end does not fit, the whole text is in its tooltip.
#[derive(IntoElement)]
pub struct Cut {
    id: ElementId,
    text: SharedString,
}

/// A text in one line that shows its end only when it fits.
pub fn cut(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Cut {
    let text: SharedString = text.into();
    Cut {
        id: id.into(),
        text: if text.contains(['\n', '\r']) {
            text.replace(['\n', '\r'], " ").into()
        } else {
            text
        },
    }
}

/// The width of a text in one line, with the style of the place where it is.
pub fn width_of(text: &SharedString, window: &Window) -> Pixels {
    shape(text, &window.text_style(), window).width
}

impl RenderOnce for Cut {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_cut = window.use_keyed_state((self.id.clone(), "cut"), cx, |_, _| false);
        let shows_all = is_cut.read(cx).then(|| self.text.clone());
        let needed = width_of(&self.text, window);
        div()
            .id(self.id)
            .role(Role::Label)
            .aria_value(self.text.clone())
            .relative()
            .min_w_0()
            .truncate()
            .when_some(shows_all, |line, text| {
                line.tooltip(move |_, cx| tooltip(text.clone(), cx))
                    .tooltip_show_delay(TOOLTIP_DELAY)
            })
            .child(self.text)
            .child(
                canvas(
                    move |place, window, cx| {
                        // A part of a pixel comes from rounding.
                        let is_longer = needed > place.size.width + gpui::px(1.0);
                        if *is_cut.read(cx) != is_longer {
                            window.on_next_frame(move |_, cx| {
                                is_cut.update(cx, |is_cut, cx| {
                                    *is_cut = is_longer;
                                    cx.notify();
                                });
                            });
                        }
                    },
                    |_, (), _, _| (),
                )
                .absolute()
                .inset_0(),
            )
    }
}
