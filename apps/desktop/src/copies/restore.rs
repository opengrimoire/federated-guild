//! Going on from a copy.

use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Render, Styled,
    Subscription, Task, Window, div,
};
use zeroize::Zeroizing;

use crate::parts::button::{Button, Look};
use crate::parts::cut::cut;
use crate::parts::doing::Doing;
use crate::parts::field::{Field, FieldEvent, Lines, TextField};
use crate::parts::problem::problem;
use crate::parts::space::M;
use crate::parts::style::{PROSE, TextStyles};
use crate::texts::{common, copies, faults, file, language};
use crate::theme::u;
use crate::work::{Chosen, Desk, Loaded, NoDialog, Work, choose_file};

/// The longest text of a key. A person can write spaces between its letters.
const LONGEST_KEY: usize = 200;

/// Asks for the file of a copy and its key. Who shows it drops it as soon as it is not on the page, so the key does not stay in the memory.
pub struct RestoreForm {
    desk: Entity<Desk>,
    copy: Option<Chosen>,
    key: Entity<Field>,
    /// The system shows its window for files.
    choosing: Option<Task<()>>,
    has_no_dialog: bool,
    restoring: Doing,
    _change: Subscription,
}

impl RestoreForm {
    pub fn new(desk: Entity<Desk>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let key = cx.new(|cx| Field::secret(Lines::One, LONGEST_KEY, window, cx));
        let change = cx.subscribe(&key, |form, _, event, cx| {
            if matches!(event, FieldEvent::Changed) {
                form.restoring.forget();
                cx.notify();
            }
        });
        Self {
            desk,
            copy: None,
            key,
            choosing: None,
            has_no_dialog: false,
            restoring: Doing::default(),
            _change: change,
        }
    }

    /// Whether a copy takes the place of the data now.
    pub fn is_running(&self) -> bool {
        self.restoring.is_running()
    }

    /// Shows a file as if the person chose it.
    #[cfg(any(test, feature = "scenes"))]
    pub fn show(&mut self, copy: Chosen, cx: &mut Context<Self>) {
        self.copy = Some(copy);
        cx.notify();
    }

    fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.choosing.is_some() || self.restoring.is_running() {
            return;
        }
        let answer = choose_file(cx);
        self.choosing = Some(cx.spawn_in(window, async move |form, cx| {
            let answer = answer.await;
            // The form can be closed.
            let _ = form.update_in(cx, |form, window, cx| {
                form.choosing = None;
                form.chosen(answer, window, cx);
            });
        }));
        cx.notify();
    }

    fn chosen(
        &mut self,
        answer: Result<Option<Chosen>, NoDialog>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.has_no_dialog = answer.is_err();
        // Without an answer, the earlier file stays.
        if let Ok(Some(copy)) = answer {
            self.copy = Some(copy);
            self.restoring.forget();
            window.focus(&self.key.focus_handle(cx), cx);
        }
        cx.notify();
    }

    fn restore(&mut self, cx: &mut Context<Self>) {
        let key = Zeroizing::new(self.key.read(cx).text().trim().to_owned());
        let Some(copy) = &self.copy else { return };
        if key.is_empty() || !self.restoring.begin() {
            return;
        }
        let answer = cx.global::<Work>().restore(copy, key);
        let desk = self.desk.clone();
        cx.spawn(async move |form, cx| {
            let answer = answer.await;
            // A copy can be in its place although a later step failed.
            desk.update(cx, |desk, cx| {
                if matches!(desk.overview(), Loaded::Fault(_)) {
                    desk.try_again(cx);
                }
            });
            // The form can be closed.
            let _ = form.update(cx, |form, cx| {
                form.restoring.end(answer);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

impl Render for RestoreForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let is_first = self.copy.is_none();
        let look = if is_first { Look::Main } else { Look::Quiet };
        let choose = Button::new("choose-copy", copies::choose(language))
            .look(look)
            .busy(
                common::loading(language),
                is_first && self.choosing.is_some(),
            )
            .on_press(cx.listener(|form, _, window, cx| form.choose(window, cx)));
        let name = self.copy.as_ref().map(|copy| cut("copy-name", copy.name()));
        let form = cx.weak_entity();
        let rest = (!is_first).then(|| {
            let key =
                TextField::new(&self.key, copies::key_title(language)).on_enter(move |_, cx| {
                    // The form is there, because its field has the focus.
                    let _ = form.update(cx, Self::restore);
                });
            let send = Button::new("restore", copies::restore(language))
                .look(Look::Main)
                .disabled(self.key.read(cx).text().trim().is_empty())
                .busy(common::loading(language), self.restoring.is_running())
                .on_press(cx.listener(|form, _, _, cx| form.restore(cx)));
            [key.into_any_element(), send.into_any_element()]
        });
        let fault = self.restoring.fault();
        let fault = fault.map(|fault| faults::fault(language, fault).in_sight());
        let no_dialog = self.has_no_dialog.then(|| file::no_dialog(language).into());
        div()
            .body()
            .w_full()
            .max_w(u(PROSE))
            .flex()
            .flex_col()
            .items_start()
            .gap(M)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(M)
                    .child(choose)
                    .children(name),
            )
            .children(rest.into_iter().flatten())
            .children(no_dialog.or(fault).map(|text| problem(text, cx)))
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use guild_app::Preferences;

    use super::*;
    use crate::scenes::{Example, Start};
    use crate::testing::dress;

    #[gpui::test]
    fn a_system_without_a_window_for_files_does_not_stay_silent(cx: &mut TestAppContext) {
        cx.update(|cx| {
            dress(cx);
            cx.set_global(
                Work::example(Example::new(Start::Empty, Preferences::default())).unwrap(),
            );
        });
        let (form, cx) = cx.add_window_view(|window, cx| {
            let desk = cx.new(Desk::new);
            RestoreForm::new(desk, window, cx)
        });
        form.update_in(cx, |form, window, cx| {
            form.show(Chosen::example("one.guildcopy"), cx);
            form.chosen(Err(NoDialog), window, cx);
            assert!(form.has_no_dialog);
            assert!(form.copy.is_some());
            form.chosen(Ok(None), window, cx);
            assert!(!form.has_no_dialog);
        });
    }
}
