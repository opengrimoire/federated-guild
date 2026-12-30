//! The text above a control or beside it, and the note or the problem below it.

use gpui::{
    App, Div, ElementId, FocusHandle, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, div, prelude::*,
};

use crate::parts::detail::Detail;
use crate::parts::help::help;
use crate::parts::news::silent_news;
use crate::parts::problem::{in_lines, whole};
use crate::parts::space::{XS, XXL, line, stack};
use crate::parts::style::{CONTROL, LINE, TextStyles};
use crate::texts::faults::Said;
use crate::theme::{theme, u};

/// The room that a control needs beside its label. With less room it goes below the label, where it can be narrower.
const BESIDE: f32 = 240.0;

/// What a control says around itself.
#[derive(Clone, Default)]
pub struct Around {
    /// What the control asks for.
    pub label: SharedString,
    /// Only a screen reader says the label, because the page shows it in another way.
    pub hides_label: bool,
    /// Width of the label when it stands beside the control, as in a row of a form.
    pub beside: Option<f32>,
    /// The largest width of the control beside its label.
    pub width: Option<f32>,
    /// What explains the control, behind a question mark beside the label.
    pub help: Option<(ElementId, Detail)>,
    /// What helps to answer.
    pub note: Option<SharedString>,
    /// What is wrong with the answer. It takes the place of the note.
    pub error: Option<Said>,
    /// What gets the focus after a press on the label.
    pub focus: Option<FocusHandle>,
}

impl Around {
    /// What a screen reader says after the name of the control.
    pub fn description(&self) -> Option<SharedString> {
        let help = self.help.as_ref();
        let help = || help.map(|(_, text)| text.in_one_line());
        let error = self.error.as_ref().map(whole);
        error.or_else(|| self.note.clone()).or_else(help)
    }

    /// Puts the texts around the control.
    pub fn show(self, control: impl IntoElement, cx: &App) -> Div {
        let colors = theme(cx);
        let focus = self.focus;
        let below = match (self.error, self.note) {
            (Some(error), _) => {
                let shown = in_lines(&error).text_color(colors.problem);
                // The person can be at another control when the problem appears.
                Some(match &focus {
                    Some(focus) => silent_news((ElementId::from(focus), "error"), error.lines())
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
        let mark = self.help.map(|(id, text)| help(id, text));
        let below = below.map(|below| div().note().child(below));
        let label = (!self.hides_label).then(|| {
            let label = div()
                .min_w_0()
                .text_color(colors.text_2)
                .when_some(focus, |label, focus| {
                    label.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        cx.stop_propagation();
                        window.prevent_default();
                        window.focus(&focus, cx);
                    })
                })
                .child(self.label);
            match mark {
                Some(mark) => line(XS).child(label).child(mark),
                None => label,
            }
        });
        if let Some(width) = self.beside {
            // The first line of the label stands in the middle of a control with one line.
            let label = label.map(|label| {
                div()
                    .flex_none()
                    .w(u(width))
                    .max_w_full()
                    .pt(u((CONTROL - LINE) / 2.0))
                    .child(label)
            });
            let control = div()
                .when_some(self.width, |area, width| area.max_w(u(width)))
                .child(control);
            return div()
                .flex()
                .flex_wrap()
                .gap_x(XXL)
                .gap_y(XS)
                .w_full()
                .min_w_0()
                .body()
                .children(label)
                .child(
                    stack(XS)
                        .flex_grow_1()
                        .flex_shrink_1()
                        .flex_basis(u(BESIDE))
                        .min_w_0()
                        .child(control)
                        .children(below),
                );
        }
        div()
            .flex()
            .flex_col()
            .gap(u(4.0))
            .w_full()
            .min_w_0()
            .body()
            .children(label)
            .child(control)
            .children(below)
    }
}
