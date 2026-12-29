//! The text above a control, and the note or the problem below it.

use gpui::{
    App, Div, ElementId, FocusHandle, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, div, prelude::*,
};

use crate::parts::news::silent_news;
use crate::parts::style::TextStyles;
use crate::theme::{theme, u};

/// What a control says around itself.
#[derive(Clone, Default)]
pub struct Around {
    /// What the control asks for.
    pub label: SharedString,
    /// Only a screen reader says the label, because the page shows it in another way.
    pub hides_label: bool,
    /// What helps to answer.
    pub note: Option<SharedString>,
    /// What is wrong with the answer. It takes the place of the note.
    pub error: Option<SharedString>,
    /// What gets the focus after a press on the label.
    pub focus: Option<FocusHandle>,
}

impl Around {
    /// What a screen reader says after the name of the control.
    pub fn description(&self) -> Option<SharedString> {
        self.error.clone().or_else(|| self.note.clone())
    }

    /// Puts the texts around the control.
    pub fn show(self, control: impl IntoElement, cx: &App) -> Div {
        let colors = theme(cx);
        let focus = self.focus;
        let below = match (self.error, self.note) {
            (Some(error), _) => {
                let shown = div().text_color(colors.problem).child(error.clone());
                // The person can be at another control when the problem appears.
                Some(match &focus {
                    Some(focus) => silent_news((ElementId::from(focus), "error"), error)
                        .child(shown)
                        .into_any_element(),
                    None => shown.into_any_element(),
                })
            }
            (None, Some(note)) => Some(
                div()
                    .text_color(colors.text_3)
                    .child(note)
                    .into_any_element(),
            ),
            (None, None) => None,
        };
        div()
            .flex()
            .flex_col()
            .gap(u(4.0))
            .w_full()
            .min_w_0()
            .body()
            .when(!self.hides_label, |area| {
                area.child(
                    div()
                        .text_color(colors.text_2)
                        .when_some(focus, |label, focus| {
                            label.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                cx.stop_propagation();
                                window.prevent_default();
                                window.focus(&focus, cx);
                            })
                        })
                        .child(self.label),
                )
            })
            .child(control)
            .children(below.map(|below| div().note().child(below)))
    }
}
