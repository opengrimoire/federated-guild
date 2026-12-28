//! The question before the window closes while a study needs this computer.

use gpui::{AnyElement, App, Context, Window};
use guild_app::Overview;

use super::Shell;
use crate::parts::dialog::{Question, choice};
use crate::parts::focus::Borrowed;
use crate::texts::{common, language};

impl Shell {
    /// Whether the person must know something before the window closes. Without open data no study waits for this computer.
    fn asks_before_closing(&self, cx: &App) -> bool {
        let overview = self.desk.read(cx).overview().ready();
        overview.is_some_and(Overview::needs_computer)
    }

    /// Closes the window after a key or a button of the app, or asks first.
    pub(super) fn try_to_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close(window, cx) {
            window.remove_window();
        }
    }

    /// Answers the system when it wants to close the window. When a study needs this computer, the window stays and asks. It also stays once while the key of a new copy is not copied.
    pub(super) fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.keeps_key(cx) {
            return false;
        }
        if self.asks_before_closing(cx) {
            self.ask(window, cx);
            return false;
        }
        self.keep_place(window, cx);
        true
    }

    /// Whether the key of a new copy keeps the window open. Nobody can see that key again.
    fn keeps_key(&mut self, cx: &mut Context<Self>) -> bool {
        let copies = self.copies.clone();
        copies.update(cx, |copies, cx| copies.keeps_window(cx))
    }

    /// Closes the window after the answer to the question, unless a key would be lost.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.keeps_key(cx) {
            self.stay(window, cx);
        } else {
            self.close(window, cx);
        }
    }

    /// Opens the question, if it is not open.
    pub fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.closing.is_none() {
            self.closing = Some(Borrowed::take(window, cx));
            cx.notify();
        }
    }

    /// Takes the question away without an answer.
    fn stay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(closing) = self.closing.take() {
            closing.give_back(window, cx);
            cx.notify();
        }
    }

    /// The window goes out of the way, and the app goes on with its work.
    fn keep_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stay(window, cx);
        minimize(window);
    }

    /// The question, while it is open.
    pub(super) fn closing_question(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let closing = self.closing.as_ref()?;
        let language = language(cx);
        let asked = Question {
            title: common::closing_title(language).into(),
            why: Some(common::closing_why(language).into()),
            no: common::close(language).into(),
            yes: common::keep_open(language).into(),
        };
        let shell = cx.weak_entity();
        let way = move |way: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            let shell = shell.clone();
            move |window: &mut Window, cx: &mut App| {
                // Without a shell there is no question.
                let _ = shell.update(cx, |shell, cx| way(shell, window, cx));
            }
        };
        let answers = (way(Self::leave), way(Self::keep_open));
        Some(choice(
            asked,
            closing.handle(),
            way(Self::stay),
            answers,
            window,
            cx,
        ))
    }
}

/// Makes the window small. The window of a test has no such state.
fn minimize(window: &Window) {
    #[cfg(not(test))]
    window.minimize_window();
    #[cfg(test)]
    let _ = window;
}
