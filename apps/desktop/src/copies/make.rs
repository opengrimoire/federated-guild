//! Making a copy and showing its key.

use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, SharedString, Styled,
    Subscription, Task, Window, div,
};
use guild_app::Overview;

use crate::format::{day, sortable_day};
use crate::parts::button::{Button, Look};
use crate::parts::copy_field::{Copied, CopyField};
use crate::parts::dialog::text_dialog;
use crate::parts::doing::Doing;
use crate::parts::focus::Borrowed;
use crate::parts::problem::problem;
use crate::parts::said::said;
use crate::parts::space::{L, S, XS};
use crate::parts::style::{PROSE, TextStyles};
use crate::texts::{Language, common, copies, faults, file, language};
use crate::theme::u;
use crate::work::{Chosen, Desk, NoDialog, Work, choose_place};

/// The copy that a person makes. Every page that offers one uses this value, so the key stays visible when the page changes.
pub struct Copies {
    desk: Entity<Desk>,
    /// The system shows its window for files.
    choosing: Option<Task<()>>,
    has_no_dialog: bool,
    making: Doing,
    /// The person wanted to close the window while the copy was not ready.
    is_asked_to_close: bool,
    key: Option<Key>,
}

/// The key of a new copy. The core does not keep it, so nobody can see it again.
struct Key {
    text: Entity<CopyField>,
    is_copied: bool,
    is_warned: bool,
    focus: Borrowed,
    _copied: Subscription,
}

impl Copies {
    pub fn new(desk: Entity<Desk>) -> Self {
        Self {
            desk,
            choosing: None,
            has_no_dialog: false,
            making: Doing::default(),
            is_asked_to_close: false,
            key: None,
        }
    }

    fn is_busy(&self) -> bool {
        self.choosing.is_some() || self.making.is_running()
    }

    /// Asks where to save the copy, and then writes it.
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        self.making.forget();
        self.has_no_dialog = false;
        self.is_asked_to_close = false;
        let name = copies::file_name(&sortable_day(self.desk.read(cx).now()));
        let answer = choose_place(&name, cx);
        self.choosing = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = answer.await;
            // The window can be closed.
            let _ = this.update_in(cx, |this, window, cx| {
                this.choosing = None;
                this.chosen(answer, window, cx);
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
        if let Ok(Some(target)) = answer
            && self.making.begin()
        {
            Doing::waits(
                |this: &mut Self| &mut this.making,
                cx.global::<Work>().make_copy(&target),
                |this, key, window, cx| this.show(&key, window, cx),
                window,
                cx,
            );
        }
        cx.notify();
    }

    /// Shows the key of a copy that is ready.
    pub fn show(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let focus = Borrowed::take(window, cx);
        let label = |language| copies::key_title(language).into();
        let text = cx.new(|cx| CopyField::secret(label, key, window, cx));
        let copied = cx.subscribe(&text, |this, _, _: &Copied, cx| {
            if let Some(key) = &mut this.key {
                key.is_copied = true;
                cx.notify();
            }
        });
        self.key = Some(Key {
            text,
            is_copied: false,
            is_warned: false,
            focus,
            _copied: copied,
        });
        cx.notify();
    }

    /// Closes the key. A person can write it on paper, so a second press closes it without a copy.
    fn keep(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.key.take() {
            Some(key) if key.is_copied || key.is_warned => key.focus.give_back(window, cx),
            key => {
                self.key = key.map(|key| Key {
                    is_warned: true,
                    ..key
                });
            }
        }
        cx.notify();
    }

    /// Whether the window must stay open, because a key that nobody copied would be lost with it. The dialog of the key then shows its warning. A second try closes the window, as the second press of the button closes the key.
    pub fn keeps_window(&mut self, cx: &mut Context<Self>) -> bool {
        let keeps = match &mut self.key {
            Some(key) => {
                let keeps = !key.is_copied && !key.is_warned;
                key.is_warned = true;
                keeps
            }
            // The key comes in a moment. A copy that never ends does not keep the window for ever.
            None => {
                self.making.is_running() && !std::mem::replace(&mut self.is_asked_to_close, true)
            }
        };
        if keeps {
            cx.notify();
        }
        keeps
    }
}

/// Why a copy is useful now.
fn reason(language: Language, overview: &Overview) -> Option<SharedString> {
    let copy = overview.copy;
    if overview.groups.is_empty() {
        return None;
    }
    match copy.made {
        None => Some(copies::never(language).into()),
        Some(_) if copy.studies_after == 0 => None,
        Some(made) => Some(
            copies::old(
                language,
                usize::try_from(copy.studies_after).unwrap_or(usize::MAX),
                day(language, made),
            )
            .into(),
        ),
    }
}

/// The offer of a copy, while the last one does not have everything.
pub fn offer(copies: &Entity<Copies>, cx: &App) -> Option<AnyElement> {
    let overview = copies.read(cx).desk.read(cx).overview().ready()?;
    let reason = reason(language(cx), overview)?;
    let offer = div()
        .body()
        .flex()
        .flex_col()
        .gap(S)
        .child(div().max_w(u(PROSE)).child(said(reason)))
        .child(make(copies, cx));
    Some(offer.into_any_element())
}

/// The button that makes a copy, and why the last one failed.
pub fn make(copies: &Entity<Copies>, cx: &App) -> AnyElement {
    let language = language(cx);
    let state = copies.read(cx);
    let this = copies.clone();
    let button = Button::new("make-copy", copies::make(language))
        .busy(common::loading(language), state.is_busy())
        .on_press(move |_, window, cx| {
            this.update(cx, |copies, cx| copies.start(window, cx));
        });
    let fault = state.making.fault();
    let fault = fault.map(|fault| faults::fault(language, fault).in_sight());
    let no_dialog = state
        .has_no_dialog
        .then(|| file::no_dialog(language).in_sight());
    div()
        .w_full()
        .max_w(u(PROSE))
        .flex()
        .flex_col()
        .items_start()
        .gap(S)
        .child(button)
        .children(no_dialog.or(fault).map(|text| problem(text, cx)))
        .into_any_element()
}

/// The key of the new copy, over every page. Only its button closes it, because nobody can see this key again.
pub fn key_dialog(
    copies: &Entity<Copies>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let language = language(cx);
    let key = copies.read(cx).key.as_ref()?;
    let warning = (key.is_warned && !key.is_copied)
        .then(|| problem(copies::not_copied(language), cx).into_any_element());
    let content = div()
        .flex()
        .flex_col()
        .gap(L)
        .child(key.text.clone())
        .child(
            div()
                .flex()
                .flex_col()
                .gap(XS)
                .child(said(copies::key_note(language)))
                .child(said(copies::key_apart(language))),
        )
        .children(warning);
    let focus = key.focus.handle().clone();
    let this = copies.clone();
    let keep = Button::new("keep-key", copies::keep(language))
        .look(Look::Main)
        .on_press(move |_, window, cx| {
            this.update(cx, |copies, cx| copies.keep(window, cx));
        });
    let title = copies::key_title(language);
    let dialog = text_dialog(title, &focus, content, keep, |_, _| {}, window, cx);
    Some(dialog)
}
