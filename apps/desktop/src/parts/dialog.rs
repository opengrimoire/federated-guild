//! Dialogs and questions, over the window.

use gpui::{
    AnyElement, App, ClickEvent, Deferred, FocusHandle, IntoElement, ParentElement, Role,
    ScrollHandle, SharedString, Stateful, Window, anchored, deferred, div, prelude::*,
};

use crate::app::keys::{
    Back, CloseApp, GoBack, GoForward, GoToArea, NextArea, NextControl, OpenSettings, PreviousArea,
    PreviousControl,
};
use crate::assets::Icon;
use crate::parts::button::{Button, Look};
use crate::parts::focus::{focus_next_inside, focus_previous_inside};
use crate::parts::frame::{inside, round_as_window};
use crate::parts::popup::POPUP;
use crate::parts::scroll::{Scroll, keys_scroll};
use crate::parts::style::TextStyles;
use crate::texts::{common, language};
use crate::theme::{theme, u};

/// Largest part of the window that a panel over it uses.
pub const LARGEST_PART: f32 = 0.94;
/// Layer of a dialog.
const DIALOG: usize = 2;
/// Layer of a question, over the popup of a dialog.
const QUESTION: usize = POPUP + 2;
/// Width of a question.
const QUESTION_WIDTH: f32 = 448.0;
/// Space at each side of the texts of a question.
const TEXTS_SIDE: f32 = 32.0;
/// Width of a dialog with texts.
const TEXT_WIDTH: f32 = 512.0;
/// Space at each side of a dialog with texts.
const TEXT_SIDE: f32 = 24.0;
/// Width of a large dialog.
const LARGE: f32 = 1280.0;
/// Part of the height of the window that a large dialog uses.
const LARGE_PART: f32 = 0.9;
/// Radius of a panel.
const RADIUS: f32 = 12.0;
/// Space that the content of a large dialog leaves for the close button.
pub const CLOSE_SPACE: f32 = 36.0;

/// A large dialog, with its close button. Its content has the title and leaves space for the button.
pub fn large_dialog(
    label: impl Into<SharedString>,
    focus: &FocusHandle,
    content: impl IntoElement,
    close: impl Fn(&mut Window, &mut App) + Clone + 'static,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let press = close.clone();
    let panel = div()
        .id("dialog")
        .relative()
        .w(u(LARGE))
        .h(inside(window).size.height * LARGE_PART)
        .child(
            div()
                .size_full()
                .rounded(u(RADIUS - 1.0))
                .overflow_hidden()
                .bg(theme(cx).inset)
                .child(content),
        )
        .child(
            div().absolute().top(u(12.0)).right(u(16.0)).child(
                Button::icon("close-dialog", Icon::Close, common::close(language(cx)))
                    .on_press(move |_, window, cx| press(window, cx)),
            ),
        );
    modal(label, focus, panel, close, window, cx)
}

/// A dialog with a title, something to read or to copy, and what to do next. With large text the actions stay visible and the content scrolls.
pub fn text_dialog(
    title: impl Into<SharedString>,
    focus: &FocusHandle,
    content: impl IntoElement,
    actions: impl IntoElement,
    close: impl Fn(&mut Window, &mut App) + Clone + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let title = title.into();
    let scroll = window
        .use_keyed_state("dialog-scroll", cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone();
    let content = div()
        .id("dialog-content")
        .child(div().section().child(title.clone()))
        .child(div().pt(u(12.0)).child(content));
    let panel = keys_scroll(div().id("dialog"), &scroll, window.current_view())
        .w(u(TEXT_WIDTH))
        .p(u(TEXT_SIDE))
        .flex()
        .flex_col()
        .gap(u(24.0))
        .body()
        .child(
            Scroll::new("dialog-texts", content)
                .track(&scroll)
                .outside(TEXT_SIDE)
                .without_focus()
                .floating(),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .flex_wrap()
                .justify_end()
                .gap(u(8.0))
                .child(actions),
        );
    modal(title, focus, panel, close, window, cx)
}

/// What a question says.
pub struct Question {
    /// What it asks.
    pub title: SharedString,
    /// What happens, if the title does not say it.
    pub why: Option<SharedString>,
    /// The first answer. In a usual question it changes nothing.
    pub no: SharedString,
    /// The main answer.
    pub yes: SharedString,
}

/// A question over everything else. Enter says yes until the focus is on an answer, and the key to go back says no.
pub fn question(
    question: Question,
    focus: &FocusHandle,
    stay: impl Fn(&mut Window, &mut App) + Clone + 'static,
    accept: impl Fn(&mut Window, &mut App) + Clone + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let no = format!("{} ({})", question.no, common::escape_key(language(cx)));
    let question = Question {
        no: no.into(),
        ..question
    };
    asked(question, focus, (stay.clone(), stay, accept), window, cx)
}

/// A question with two answers that both do something. Enter gives the second one until the focus is on an answer. The key to go back and a press outside take the question away without an answer.
pub fn choice(
    question: Question,
    focus: &FocusHandle,
    leave: impl Fn(&mut Window, &mut App) + Clone + 'static,
    answers: (
        impl Fn(&mut Window, &mut App) + Clone + 'static,
        impl Fn(&mut Window, &mut App) + Clone + 'static,
    ),
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    asked(question, focus, (leave, answers.0, answers.1), window, cx)
}

/// The panel of a question. The ways are: without an answer, the first answer and the main answer.
fn asked(
    question: Question,
    focus: &FocusHandle,
    ways: (
        impl Fn(&mut Window, &mut App) + Clone + 'static,
        impl Fn(&mut Window, &mut App) + Clone + 'static,
        impl Fn(&mut Window, &mut App) + Clone + 'static,
    ),
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let language = language(cx);
    let (leave, stay, accept) = ways;
    let Question {
        title,
        why,
        no,
        yes,
    } = question;
    let scroll = window
        .use_keyed_state("question-scroll", cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone();
    let texts = div()
        .id("texts")
        .child(div().section().child(title.clone()))
        .children(why.clone().map(|why| {
            div()
                .pt(u(8.0))
                .body()
                .text_color(theme(cx).text_2)
                .child(why)
        }));
    let (press_no, press_yes, itself) = (stay.clone(), accept.clone(), focus.clone());
    let panel = keys_scroll(div().id("question"), &scroll, window.current_view())
        .w(u(QUESTION_WIDTH))
        .px(u(TEXTS_SIDE))
        .py(u(20.0))
        .flex()
        .flex_col()
        .gap(u(20.0))
        .on_key_down(move |event, window, cx| {
            // A key that was already down opened the question, and does not answer it.
            let is_answer = event.keystroke.key == "enter"
                && !event.keystroke.modifiers.modified()
                && !event.is_held;
            if is_answer && itself.is_focused(window) {
                cx.stop_propagation();
                accept(window, cx);
            }
        })
        .on_action(|_: &CloseApp, _, _| {})
        .when_some(why, |panel, why| panel.aria_description(why))
        // With large text the answers stay visible and the texts scroll.
        .child(
            Scroll::new("question-texts", texts)
                .track(&scroll)
                .outside(TEXTS_SIDE)
                .without_focus()
                .floating(),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .flex_wrap()
                .gap(u(8.0))
                .child(
                    Button::new("no", no)
                        .look(Look::Answer)
                        .on_press(move |_, window, cx| press_no(window, cx)),
                )
                .child(
                    Button::new("yes", format!("{yes} ({})", common::enter_key(language)))
                        .look(Look::MainAnswer)
                        .on_press(move |_, window, cx| press_yes(window, cx)),
                ),
        );
    layer(title, focus, panel, leave, window, cx)
        .with_priority(QUESTION)
        .into_any_element()
}

/// A panel in the middle of the window that keeps the focus inside. A press outside of it closes it.
pub fn modal(
    label: impl Into<SharedString>,
    focus: &FocusHandle,
    panel: Stateful<gpui::Div>,
    close: impl Fn(&mut Window, &mut App) + Clone + 'static,
    window: &Window,
    cx: &App,
) -> AnyElement {
    layer(label, focus, panel, close, window, cx)
        .with_priority(DIALOG)
        .into_any_element()
}

/// A panel in the middle of the window, over the views. The priority says what is over what.
fn layer(
    label: impl Into<SharedString>,
    focus: &FocusHandle,
    panel: Stateful<gpui::Div>,
    close: impl Fn(&mut Window, &mut App) + Clone + 'static,
    window: &Window,
    cx: &App,
) -> Deferred {
    let colors = theme(cx);
    let inside = inside(window);
    let (next, previous) = (focus.clone(), focus.clone());
    let back = close.clone();
    deferred(
        anchored().position(inside.origin).child(
            round_as_window(div().id("scrim"), window)
                .occlude()
                .w(inside.size.width)
                .h(inside.size.height)
                .flex()
                .items_center()
                .justify_center()
                .bg(colors.scrim)
                .on_click(move |_: &ClickEvent, window, cx| close(window, cx))
                .child(
                    panel
                        .role(Role::Dialog)
                        .aria_label(label.into())
                        .track_focus(focus)
                        .tab_group()
                        .on_action(move |_: &NextControl, window, cx| {
                            focus_next_inside(&next, window, cx);
                        })
                        .on_action(move |_: &PreviousControl, window, cx| {
                            focus_previous_inside(&previous, window, cx);
                        })
                        .on_action(move |_: &Back, window, cx| back(window, cx))
                        // The page below stays as it is.
                        .on_action(|_: &GoToArea, _, _| {})
                        .on_action(|_: &OpenSettings, _, _| {})
                        .on_action(|_: &NextArea, _, _| {})
                        .on_action(|_: &PreviousArea, _, _| {})
                        .on_action(|_: &GoBack, _, _| {})
                        .on_action(|_: &GoForward, _, _| {})
                        .max_w(inside.size.width * LARGEST_PART)
                        .max_h(inside.size.height * LARGEST_PART)
                        .rounded(u(RADIUS))
                        .border_1()
                        .border_color(colors.rule)
                        .bg(colors.dialog)
                        .text_color(colors.text)
                        .shadow_lg()
                        // A press inside does not close it.
                        .on_click(|_, _, cx| cx.stop_propagation()),
                ),
        ),
    )
}
