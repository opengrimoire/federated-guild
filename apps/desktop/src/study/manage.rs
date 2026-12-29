//! What a person can do with a study that is on its way: start it, stop taking part in it, or withdraw it.

use gpui::{
    AnyElement, App, Context, Div, Entity, EventEmitter, Render, SharedString, Subscription, Text,
    Window, div, prelude::*,
};
use guild_app::{ProposalId, StudyLine};

use crate::format::count;
use crate::parts::button::{Button, Look};
use crate::parts::dialog::text_dialog;
use crate::parts::doing::Doing;
use crate::parts::focus::Borrowed;
use crate::parts::problem::problem;
use crate::texts::{Language, common, faults, language, study as words};
use crate::theme::u;
use crate::work::{Desk, Work};

/// The study has another state, because the person asked for it.
pub struct Managed;

/// What the person can do. Each one is final, so it needs a second word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    /// To start with the organizations that are ready.
    Start,
    /// To leave the study.
    Stop,
    /// To end the study for the group.
    Withdraw,
}

impl Act {
    /// Every act, in the order of their buttons.
    const ALL: [Self; 3] = [Self::Start, Self::Stop, Self::Withdraw];

    /// Whether the study is in a state for it.
    fn can(self, line: &StudyLine) -> bool {
        match self {
            Self::Start => line.can_start,
            Self::Stop => line.can_stop,
            Self::Withdraw => line.can_withdraw,
        }
    }

    /// The id of the button that asks for it.
    fn id(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Withdraw => "withdraw",
        }
    }

    fn name(self, language: Language) -> &'static str {
        match self {
            Self::Start => words::start(language),
            Self::Stop => words::stop(language),
            Self::Withdraw => words::withdraw(language),
        }
    }

    fn title(self, language: Language) -> &'static str {
        match self {
            Self::Start => words::start_title(language),
            Self::Stop => words::stop_title(language),
            Self::Withdraw => words::withdraw_title(language),
        }
    }

    /// What happens then, with the numbers of this moment.
    fn note(self, language: Language, line: &StudyLine) -> SharedString {
        match self {
            Self::Stop => words::stop_note(language).into(),
            Self::Withdraw => words::withdraw_note(language).into(),
            Self::Start => {
                let ready = count(line.approvals.unwrap_or_default());
                let note = words::start_note(language, ready, count(line.invited));
                if line.can_decide {
                    format!("{note} {}", words::start_without_own(language)).into()
                } else {
                    note.into()
                }
            }
        }
    }
}

/// The buttons of a study and the question of each one.
pub(crate) struct Manage {
    id: ProposalId,
    desk: Entity<Desk>,
    /// What waits for the second word of the person.
    asking: Option<(Act, Borrowed)>,
    doing: Doing,
    _desk: Subscription,
}

impl EventEmitter<Managed> for Manage {}

impl Manage {
    pub fn new(
        id: ProposalId,
        desk: Entity<Desk>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let changes = cx.observe_in(&desk, window, |this, _, window, cx| this.follow(window, cx));
        Self {
            id,
            desk,
            asking: None,
            doing: Doing::default(),
            _desk: changes,
        }
    }

    fn line<'a>(&self, cx: &'a App) -> Option<&'a StudyLine> {
        self.desk.read(cx).study(&self.id)
    }

    /// A question goes away when the study moved on and its answer means nothing any more.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_old = self
            .asking
            .as_ref()
            .is_some_and(|(act, _)| !self.line(cx).is_some_and(|line| act.can(line)));
        if is_old && !self.doing.is_running() {
            self.leave(window, cx);
        }
        cx.notify();
    }

    /// Asks for the second word.
    pub fn ask(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        // An act that is on its way ends first.
        if self.doing.is_running() {
            return;
        }
        self.doing.forget();
        self.asking = Some((act, Borrowed::take(window, cx)));
        cx.notify();
    }

    /// Takes the question away. The problem of its act stays, and stands on the page then.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, focus)) = self.asking.take() {
            focus.give_back(window, cx);
        }
        cx.notify();
    }

    /// The person goes back. An act that is on its way cannot go back, so its question stays until the answer.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.doing.is_running() {
            return;
        }
        self.doing.forget();
        self.leave(window, cx);
    }

    fn act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        if !self.doing.begin() {
            return;
        }
        let study = self.id;
        let answer = cx.global::<Work>().run(move |core| async move {
            match act {
                Act::Start => core.start(&study).await,
                Act::Stop => core.stop(&study).await,
                Act::Withdraw => core.withdraw(&study).await,
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let answer = answer.await;
            // The view or the window can be closed.
            let _ = this.update_in(cx, |this, window, cx| {
                if this.doing.end(answer).is_some() {
                    this.leave(window, cx);
                    cx.emit(Managed);
                } else {
                    // The study can have moved on while the act was on its way.
                    this.follow(window, cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn problem(&self, language: Language, cx: &App) -> Option<Div> {
        let fault = self.doing.fault()?;
        Some(
            div()
                .mt(u(12.0))
                .child(problem(faults::fault(language, fault), cx)),
        )
    }

    fn dialog(
        &self,
        language: Language,
        line: &StudyLine,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (act, focus) = self.asking.as_ref()?;
        let act = *act;
        let content = div()
            .child(Text::new("note".into(), act.note(language, line)))
            .children(self.problem(language, cx));
        let actions = div()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(u(8.0))
            .child(
                Button::new("cancel", words::cancel(language))
                    .disabled(self.doing.is_running())
                    .on_press(cx.listener(|this, _, window, cx| this.close(window, cx))),
            )
            .child(
                Button::new("confirm", act.name(language))
                    .look(Look::Main)
                    .busy(common::loading(language), self.doing.is_running())
                    .on_press(cx.listener(move |this, _, window, cx| this.act(act, window, cx))),
            );
        let this = cx.weak_entity();
        let close = move |window: &mut Window, cx: &mut App| {
            // The dialog is on the page, so the view is there.
            let _ = this.update(cx, |this, cx| this.close(window, cx));
        };
        Some(text_dialog(
            act.title(language),
            focus.handle(),
            content,
            actions,
            close,
            window,
            cx,
        ))
    }
}

impl Render for Manage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(line) = self.line(cx).cloned() else {
            return div();
        };
        let language = language(cx);
        let buttons: Vec<_> = Act::ALL
            .into_iter()
            .filter(|act| act.can(&line))
            .map(|act| {
                Button::new(act.id(), act.name(language))
                    .on_press(cx.listener(move |this, _, window, cx| this.ask(act, window, cx)))
            })
            .collect();
        // Without its question, the problem of an act stands on the page.
        let problem = self
            .asking
            .is_none()
            .then(|| self.problem(language, cx))
            .flatten();
        div()
            .when(!buttons.is_empty(), |all| {
                all.child(
                    div()
                        .mt(u(16.0))
                        .flex()
                        .flex_wrap()
                        .gap(u(8.0))
                        .children(buttons),
                )
            })
            .children(problem)
            .children(self.dialog(language, &line, window, cx))
    }
}
