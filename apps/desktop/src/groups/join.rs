//! Joining a group with an invitation.

use std::time::Duration;

use gpui::{
    AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, Task, Window, div,
};
use guild_app::{Fault, Invited};
use guild_member::Membership;
use guild_protocol::Invitation;

use super::Entered;
use crate::parts::button::{Button, Look};
use crate::parts::doing::Doing;
use crate::parts::facts::facts;
use crate::parts::field::{Field, FieldEvent, Lines, TextField};
use crate::parts::late::Late;
use crate::parts::news::silent_news;
use crate::parts::problem::problem;
use crate::parts::said::said;
use crate::parts::space::{L, M, line};
use crate::parts::style::TextStyles;
use crate::texts::{Language, common, faults, groups, language};
use crate::theme::theme;
use crate::work::Work;

/// How long the text stays still before the app asks the server. A paste is one change, so it only waits once.
const PAUSE: Duration = Duration::from_millis(250);

/// The room of the field. A mail program adds spaces, line breaks and marks of a quote, so the text can be longer than the invitation itself. A longer paste is cut and never fills the memory.
pub const ROOM: usize = 2 * Invitation::LONGEST_TEXT;

/// Shows what an invitation is for, before the person joins.
pub struct JoinForm {
    text: Entity<Field>,
    reading: Reading,
    joining: Doing,
    _change: Subscription,
}

/// What is known about the text.
enum Reading {
    Empty,
    /// The task ends with this state, so an old answer never takes the place of a newer one.
    Waiting {
        _task: Task<()>,
    },
    /// The text can change after the answer, so the answer keeps its own one.
    Found {
        text: String,
        invited: Invited,
    },
    Failed(Fault),
}

impl EventEmitter<Entered> for JoinForm {}

impl JoinForm {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| Field::new(Lines::Several, Some(ROOM), window, cx));
        let change = cx.subscribe(&text, |form, _, event, cx| {
            if matches!(event, FieldEvent::Changed) {
                form.read(PAUSE, cx);
            }
        });
        Self {
            text,
            reading: Reading::Empty,
            joining: Doing::default(),
            _change: change,
        }
    }

    /// Writes an invitation and asks for it at once.
    #[cfg(any(test, feature = "scenes"))]
    pub fn write(&mut self, text: &str, cx: &mut Context<Self>) {
        self.text.update(cx, |field, cx| field.set_text(text, cx));
        self.read(Duration::ZERO, cx);
    }

    /// Puts the focus on the text.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&gpui::Focusable::focus_handle(self.text.read(cx), cx), cx);
    }

    /// The number of characters that the field keeps.
    #[cfg(test)]
    pub fn kept(&self, cx: &gpui::App) -> usize {
        self.text.read(cx).text().chars().count()
    }

    /// The group of the invitation, when the server said it.
    #[cfg(test)]
    pub fn name(&self) -> Option<&str> {
        match &self.reading {
            Reading::Found { invited, .. } => Some(&invited.name),
            _ => None,
        }
    }

    /// Asks the server what the text is for, after a pause.
    fn read(&mut self, pause: Duration, cx: &mut Context<Self>) {
        self.joining.forget();
        cx.notify();
        let text = self.text.read(cx).text().trim().to_owned();
        if text.is_empty() {
            self.reading = Reading::Empty;
            return;
        }
        let work = cx.global::<Work>().clone();
        let task = cx.spawn(async move |form, cx| {
            if !pause.is_zero() {
                cx.background_executor().timer(pause).await;
            }
            let asked = text.clone();
            let answer = work.run(|core| async move { core.read_invitation(&asked).await });
            let reading = match answer.await {
                Ok(invited) => Reading::Found { text, invited },
                Err(fault) => Reading::Failed(fault),
            };
            // The form can be closed.
            let _ = form.update(cx, |form, cx| {
                form.reading = reading;
                cx.notify();
            });
        });
        self.reading = Reading::Waiting { _task: task };
    }

    fn join(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Reading::Found { text, .. } = &self.reading else {
            return;
        };
        let text = text.clone();
        self.joining.starts(
            |form: &mut Self| &mut form.joining,
            |core| async move { core.join(&text).await },
            |_, _, _, cx| cx.emit(Entered::Joined),
            window,
            cx,
        );
    }

    /// What the invitation is for.
    fn found(invited: &Invited, language: Language, cx: &Context<Self>) -> gpui::Div {
        let name = |name: &String| SharedString::from(name.clone());
        let rows = [
            (groups::group(language), name(&invited.name)),
            (
                groups::own_organization(language),
                name(&invited.organization),
            ),
            (groups::server(language), name(&invited.server)),
        ];
        facts(rows, &theme(cx))
    }

    /// The way in. It does nothing before the person sees what the invitation is for.
    fn way_in(&self, language: Language, cx: &Context<Self>) -> gpui::Div {
        let membership = match &self.reading {
            Reading::Found { invited, .. } => Some(invited.membership),
            _ => None,
        };
        let is_outside = membership == Some(Membership::Outside);
        let is_inside = membership.is_some() && !is_outside;
        let join = Button::new("join", groups::join(language))
            .look(Look::Main)
            .disabled(!is_outside)
            .busy(common::loading(language), self.joining.is_running())
            .on_press(cx.listener(|form, _, window, cx| form.join(window, cx)));
        line(M)
            .flex_wrap()
            .child(join)
            .children(is_inside.then(|| said(groups::already(language))))
    }
}

impl Render for JoinForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let fault = match &self.reading {
            Reading::Failed(fault) => Some(fault),
            _ => None,
        };
        let error = fault.map(|fault| faults::fault(language, fault).in_sight());
        // The text is right, so the person needs another way to ask again.
        let again = fault.filter(|fault| faults::is_passing(fault)).map(|_| {
            div().flex().child(
                Button::new("read-again", common::try_again(language))
                    .on_press(cx.listener(|form, _, _, cx| form.read(Duration::ZERO, cx))),
            )
        });
        let (news, found) = match &self.reading {
            Reading::Found { invited, .. } => (
                format!("{}: {}", groups::group(language), invited.name),
                Some(Self::found(invited, language, cx).mb(L)),
            ),
            _ => (String::new(), None),
        };
        let waits = matches!(self.reading, Reading::Waiting { .. });
        let late = waits.then(|| Late::new("reading", common::loading(language)).in_line());
        let failed = self.joining.fault();
        let failed = failed.map(|fault| problem(faults::fault(language, fault).in_sight(), cx));
        div()
            .body()
            .flex()
            .flex_col()
            .gap(L)
            .child(
                TextField::new(&self.text, groups::invitation(language))
                    .help("invitation-help", groups::invitation_note(language))
                    .error(error),
            )
            .children(again)
            .children(late)
            .child(
                div()
                    .child(silent_news("found", news.into()).children(found))
                    .child(self.way_in(language, cx)),
            )
            .children(failed)
    }
}
