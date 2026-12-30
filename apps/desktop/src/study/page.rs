//! The page of a study, its file, and the decision of the person.

use std::mem;

use gpui::{
    App, Bounds, ClipboardItem, Context, Div, Entity, EventEmitter, FocusHandle, IntoElement,
    ParentElement, Render, Role, SharedString, Subscription, Task, Text, Window, canvas, div,
    prelude::*, px, size,
};
use guild_app::{Fault, FileView, ProposalId, Situation, StudyLine, StudyPage};

use super::asked::asked;
#[cfg(any(test, feature = "scenes"))]
use super::manage::Act;
use super::manage::{Manage, Managed};
use super::numbers::{Numbers, Outdated};
use super::own_file::own_file;
use super::people::people;
use super::seen::{exposed, sees};
use super::shows::{Action, OwnFile, Shows, shows};
use super::state::state;
use super::{border, part};
use crate::app::route::{Opens, View};
use crate::file::findings::is_open;
use crate::format::record_moment;
use crate::parts::button::{Button, Look};
use crate::parts::doing::Doing;
use crate::parts::fold::Fold;
use crate::parts::late::Late;
use crate::parts::problem::problem;
use crate::parts::recent::Recent;
use crate::parts::said::said;
use crate::parts::space::{L, M, S, XL, XXL};
use crate::parts::style::{PROSE, TextStyles};
use crate::result::ResultView;
use crate::texts::{
    common, faults, file as file_texts, history, language, result as result_texts, study as words,
};
use crate::theme::{theme, u};
use crate::work::{Chosen, Desk, Loaded, NoDialog, Work, choose_file};

/// The person decided, and the page has another state now.
pub struct Decided;

/// What the person decides about a study.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decision {
    /// To take part with the numbers of this revision of the file, which the person saw.
    Approve { revision: u32 },
    /// To say no.
    Decline,
}

/// The page of one study.
pub struct StudyView {
    id: ProposalId,
    desk: Entity<Desk>,
    asked: Loaded<StudyPage>,
    /// Which question for the study is the last one. An older answer does not count.
    asking: u32,
    /// Why the last question got no answer, while the page shows an earlier one.
    stale: Option<Fault>,
    file: Loaded<Option<FileView>>,
    /// Which question for the file is the last one.
    loading: u32,
    numbers: Option<(Entity<Numbers>, [Subscription; 2])>,
    /// The result, when the study has one.
    result: Option<Entity<ResultView>>,
    /// The dialog of the system. Without this value, its answer goes nowhere.
    choosing: Option<Task<()>>,
    has_no_dialog: bool,
    opening: Doing,
    deciding: Doing,
    decision: Option<Decision>,
    /// Whether the exact text is open.
    is_exact: bool,
    copied: Recent,
    /// What the person can do with the study on its way.
    manage: Entity<Manage>,
    /// The part with what leaves this computer.
    leaves: FocusHandle,
    /// Whether the person goes to that part as soon as the numbers are here.
    shows_leaves: bool,
    /// Whether the next image puts that part at the top.
    is_arriving: bool,
    _changes: [Subscription; 2],
}

impl EventEmitter<Opens> for StudyView {}
impl EventEmitter<Decided> for StudyView {}

impl StudyView {
    pub fn new(
        id: ProposalId,
        desk: Entity<Desk>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let manage = cx.new(|cx| Manage::new(id, desk.clone(), window, cx));
        let changes = [
            cx.observe_in(&desk, window, |page, _, window, cx| page.ask(window, cx)),
            cx.subscribe(&manage, |_, _, _: &Managed, cx| cx.emit(Decided)),
        ];
        let mut page = Self {
            id,
            desk,
            asked: Loaded::Waiting,
            asking: 0,
            stale: None,
            file: Loaded::Waiting,
            loading: 0,
            numbers: None,
            result: None,
            choosing: None,
            has_no_dialog: false,
            opening: Doing::default(),
            deciding: Doing::default(),
            decision: None,
            is_exact: false,
            copied: Recent::default(),
            manage,
            leaves: cx.focus_handle(),
            shows_leaves: false,
            is_arriving: false,
            _changes: changes,
        };
        page.ask(window, cx);
        page.load(window, cx);
        page
    }

    /// The person comes back to this page from another one, which can have changed the file.
    pub fn shown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.load(window, cx);
    }

    /// The person connected the file, so the page shows what would leave.
    pub fn show_what_leaves(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shows_leaves = true;
        self.load(window, cx);
    }

    /// Asks for the second word about an act, to show it in a scene.
    #[cfg(any(test, feature = "scenes"))]
    pub fn ask_about(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        self.manage
            .update(cx, |manage, cx| manage.ask(act, window, cx));
    }

    /// Opens the exact text, to show it in a scene.
    #[cfg(any(test, feature = "scenes"))]
    pub fn show_exact_text(&mut self, cx: &mut Context<Self>) {
        self.is_exact = true;
        cx.notify();
    }

    /// Opens everything that the result keeps closed, to show it in a scene.
    #[cfg(any(test, feature = "scenes"))]
    pub fn show_result(&self, cx: &mut Context<Self>) {
        if let Some(result) = &self.result {
            result.update(cx, ResultView::open_all);
        }
    }

    /// The study as the core knows it.
    #[cfg(test)]
    pub fn study(&self) -> Option<&StudyPage> {
        self.asked.ready()
    }

    /// The moment between a change of the file and its numbers.
    #[cfg(test)]
    pub fn forget_numbers(&mut self) {
        self.numbers = None;
    }

    pub fn file(&self) -> Option<&FileView> {
        self.file.ready().and_then(Option::as_ref)
    }

    /// The newest state of the study.
    fn line<'a>(&'a self, cx: &'a App) -> Option<&'a StudyLine> {
        let known = self.desk.read(cx).study(&self.id);
        known.or_else(|| self.asked.ready().map(|asked| &asked.line))
    }

    /// What the page knows about the file of this organization.
    fn own_file(&self) -> OwnFile {
        match &self.file {
            Loaded::Waiting => OwnFile::Waiting,
            Loaded::Ready(Some(file)) if file.is_ready => OwnFile::Ready,
            Loaded::Ready(Some(file)) => OwnFile::Unfinished {
                questions: file.findings.iter().filter(|view| is_open(view)).count(),
            },
            Loaded::Ready(None) | Loaded::Fault(_) => OwnFile::Missing,
        }
    }

    /// What this state of the study shows.
    fn shows(&self, line: &StudyLine, cx: &App) -> Shows {
        let now = self.desk.read(cx).now();
        shows(language(cx), line, self.own_file(), now)
    }

    /// Asks for the study again.
    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.asking += 1;
        let (study, question) = (self.id, self.asking);
        let answer = cx
            .global::<Work>()
            .run(move |core| async move { core.study(&study).await });
        cx.spawn_in(window, async move |page, cx| {
            let answer = answer.await;
            // The page or the window can be closed.
            let _ = page.update_in(cx, |page, window, cx| {
                if page.asking != question {
                    return;
                }
                page.stale = None;
                match answer {
                    Err(fault) if page.asked.ready().is_some() => page.stale = Some(fault),
                    answer => page.asked = answer.into(),
                }
                page.follow(window, cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Asks for the file that is open now.
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.loading += 1;
        let (study, question) = (self.id, self.loading);
        let answer = cx
            .global::<Work>()
            .run(move |core| async move { Ok(core.file(&study).await) });
        cx.spawn_in(window, async move |page, cx| {
            let answer = answer.await;
            let _ = page.update_in(cx, |page, window, cx| {
                if page.loading == question {
                    page.file = answer.into();
                    page.follow(window, cx);
                    page.arrive(window, cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Asks for the numbers of the file that is here. Numbers of another revision go away at once.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_result(window, cx);
        let can_decide = self.line(cx).is_some_and(|line| line.can_decide);
        let file = self.file().filter(|file| can_decide && file.is_ready);
        let Some((asked, revision)) = self.asked.ready().zip(file.map(|file| file.revision)) else {
            self.numbers = None;
            return;
        };
        let shown = self.numbers.as_ref();
        if shown.is_some_and(|(numbers, _)| numbers.read(cx).revision() == Some(revision)) {
            return;
        }
        let (study, content) = (self.id, asked.content.clone());
        let numbers = cx.new(|cx| Numbers::planned(study, revision, content, window, cx));
        let changes = [
            cx.observe_in(&numbers, window, |page, _, window, cx| {
                page.arrive(window, cx);
                cx.notify();
            }),
            cx.subscribe_in(&numbers, window, |page, _, _: &Outdated, window, cx| {
                page.load(window, cx);
            }),
        ];
        self.numbers = Some((numbers, changes));
    }

    /// Asks for the result as soon as the study has one. A result never changes, so one time is enough.
    fn follow_result(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_done = self
            .line(cx)
            .is_some_and(|line| line.situation == Situation::Done);
        if !is_done {
            self.result = None;
        } else if self.result.is_none()
            && let Some(asked) = self.asked.ready()
        {
            let (study, content) = (self.id, asked.content.clone());
            self.result = Some(cx.new(|cx| ResultView::new(study, content, window, cx)));
        }
    }

    /// Goes to what leaves this computer, once and only when its numbers are here. The focus goes there too, so a screen reader says where the person is.
    fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shows_leaves && self.seen(cx).is_some() {
            self.shows_leaves = false;
            self.is_arriving = true;
            window.focus(&self.leaves, cx);
            cx.notify();
        }
    }

    /// The revision of the numbers that the person can see now. Only this one can be approved.
    fn seen(&self, cx: &App) -> Option<u32> {
        let (numbers, _) = self.numbers.as_ref()?;
        let numbers = numbers.read(cx);
        numbers.revision().filter(|_| numbers.is_here())
    }

    /// Opens the dialog of the system.
    fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_choosing() || self.deciding.is_running() {
            return;
        }
        let answer = choose_file(cx);
        self.choosing = Some(cx.spawn_in(window, async move |page, cx| {
            let answer = answer.await;
            let _ = page.update_in(cx, |page, window, cx| {
                page.choosing = None;
                page.chosen(answer, window, cx);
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
        if let Ok(Some(file)) = answer
            && self.opening.begin()
        {
            Doing::waits(
                |page: &mut Self| &mut page.opening,
                cx.global::<Work>().open_file(self.id, &file),
                |page, _, window, cx| {
                    // The problem of the last decision was about another file.
                    page.deciding.forget();
                    page.load(window, cx);
                    cx.emit(Opens(View::File(page.id)));
                },
                window,
                cx,
            );
        }
        cx.notify();
    }

    fn is_choosing(&self) -> bool {
        self.choosing.is_some() || self.opening.is_running()
    }

    pub(crate) fn approve(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Another file is on its way, and nobody saw its numbers.
        if let Some(revision) = self.seen(cx).filter(|_| !self.is_choosing()) {
            self.decide(Decision::Approve { revision }, window, cx);
        }
    }

    fn decide(&mut self, decision: Decision, window: &mut Window, cx: &mut Context<Self>) {
        if self.opening.is_running() || !self.deciding.begin() {
            return;
        }
        self.decision = Some(decision);
        let study = self.id;
        let answer = cx.global::<Work>().run(move |core| async move {
            match decision {
                Decision::Approve { revision } => core.approve(&study, revision).await,
                Decision::Decline => core.decline(&study).await,
            }
        });
        cx.spawn_in(window, async move |page, cx| {
            let answer = answer.await;
            let _ = page.update_in(cx, |page, window, cx| {
                page.decision = None;
                // The file is another one than the page shows, or it is not open any more.
                let is_old = matches!(answer, Ok(()) | Err(Fault::Changed));
                if page.deciding.end(answer).is_some() {
                    cx.emit(Decided);
                }
                if is_old {
                    page.load(window, cx);
                    page.ask(window, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// What stays here: the file and how it is connected.
    fn stays(&self, asked: &StudyPage, cx: &Context<Self>) -> impl IntoElement + use<> {
        let language = language(cx);
        let choose = |label, look| {
            Button::new("choose-file", label)
                .look(look)
                .busy(common::loading(language), self.is_choosing())
                .disabled(self.deciding.is_running())
                .on_press(cx.listener(|page, _, window, cx| page.choose(window, cx)))
        };
        let id = self.id;
        let inside = match &self.file {
            Loaded::Waiting => {
                div().child(Late::new("file-loading", common::loading(language)).in_line())
            }
            Loaded::Ready(Some(file)) => {
                let open = file.findings.iter().filter(|view| is_open(view)).count();
                let missing = (!file.is_ready && open > 0).then(|| {
                    div()
                        .mt(L)
                        .child(said(file_texts::missing(language, open) + "."))
                });
                let look = if file.is_ready {
                    Look::Quiet
                } else {
                    Look::Main
                };
                let connection = Button::new("look-at-connection", words::change(language))
                    .look(look)
                    .on_press(cx.listener(move |_, _, _, cx| cx.emit(Opens(View::File(id)))));
                let other = choose(file_texts::other(language), Look::Quiet);
                div()
                    .child(own_file(file, &asked.content, language, &theme(cx)))
                    .children(missing)
                    .child(buttons().child(connection).child(other))
            }
            Loaded::Ready(None) | Loaded::Fault(_) => div()
                .child(
                    div()
                        .max_w(u(PROSE))
                        .child(said(words::no_file(language).in_sight())),
                )
                .child(buttons().child(choose(file_texts::open(language), Look::Main))),
        };
        let trouble = self.trouble(cx).map(|text| problem_line(text, cx));
        part("stays", words::stays(language), cx)
            .body()
            .child(inside)
            .children(trouble)
    }

    /// Why the person has no file or not the one that they chose.
    fn trouble(&self, cx: &App) -> Option<SharedString> {
        let language = language(cx);
        if self.has_no_dialog {
            return Some(file_texts::no_dialog(language).in_sight());
        }
        let file = match &self.file {
            Loaded::Fault(fault) => Some(fault),
            _ => None,
        };
        let fault = self.opening.fault().or(file);
        fault.map(|fault| faults::fault(language, fault).in_sight())
    }

    /// What would leave this computer.
    fn leaves(&mut self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (numbers, _) = self.numbers.as_ref()?;
        let numbers = numbers.clone();
        let language = language(cx);
        let is_arriving = mem::take(&mut self.is_arriving);
        // A place as tall as the window puts the start of this part at the top.
        let place = canvas(
            move |place, window, _| {
                if is_arriving {
                    let tall = size(px(1.0), window.viewport_size().height);
                    window.request_autoscroll(Bounds::new(place.origin, tall));
                }
            },
            |_, (), _, _| (),
        );
        Some(
            border("leaves", words::leaves(language), cx)
                .track_focus(&self.leaves)
                .body()
                .child(place.absolute().inset_0())
                .child(
                    div()
                        .max_w(u(PROSE))
                        .child(said(words::most(language).in_sight())),
                )
                .child(numbers),
        )
    }

    /// What left this computer, with the way to its record.
    fn left(&self, line: &StudyLine, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let language = language(cx);
        let sent = record_moment(language, line.sent?);
        let id = self.id;
        let look = Button::new("look-at-record", history::look(language))
            .on_press(cx.listener(move |_, _, _, cx| cx.emit(Opens(View::Record(id)))));
        Some(
            part("left", history::left_title(language), cx)
                .body()
                .child(said(history::left(language, sent)))
                .child(buttons().child(look)),
        )
    }

    /// The exact text that a person approves, one step deeper.
    fn definition(&self, asked: &StudyPage, cx: &Context<Self>) -> impl IntoElement + use<> {
        let language = language(cx);
        let colors = theme(cx);
        let text = self.is_exact.then(|| {
            let id = asked.line.id.to_string();
            let whole = asked.definition.clone();
            let copy = Button::new("copy-definition", common::copy(language))
                .look(Look::Quiet)
                .done(common::copied(language), self.copied.is_shown())
                .on_press(cx.listener(move |page, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(whole.clone()));
                    page.copied.starts(|page| &mut page.copied, cx);
                }));
            div()
                .child(
                    div()
                        .max_w(u(PROSE))
                        .child(said(words::definition_note(language).in_sight())),
                )
                .child(
                    div()
                        .mt(M)
                        .text_color(colors.text_2)
                        .child(said(words::identifier(language))),
                )
                .child(
                    div()
                        .note()
                        .child(Text::new("identifier".into(), id.into())),
                )
                .child(
                    div()
                        .mt(M)
                        .p(M)
                        .border_1()
                        .border_color(colors.rule)
                        .rounded(u(6.0))
                        .note()
                        .child(Text::new("exact".into(), asked.definition.clone().into())),
                )
                .child(div().mt(S).flex().child(copy))
        });
        let fold = Fold::new("exact-text", words::definition(language))
            .detail(text)
            .on_press(cx.listener(|page, _, _, cx| {
                page.is_exact = !page.is_exact;
                cx.notify();
            }));
        div()
            .id("exact-text")
            .role(Role::Group)
            .aria_label(words::definition(language))
            .mt(XL)
            .child(fold)
    }

    /// The buttons of the decision. A person approves only numbers that are in sight.
    fn decision(&self, shows: &Shows, cx: &Context<Self>) -> Option<Div> {
        let language = language(cx);
        let is_busy = self.is_choosing() || self.deciding.is_running();
        let is_ready = shows.can(Action::Approve);
        let is_approving = matches!(self.decision, Some(Decision::Approve { .. }));
        let approve = is_ready.then(|| {
            Button::new("approve", words::approve(language))
                .look(Look::Main)
                .busy(common::loading(language), is_approving)
                .disabled(!is_approving && (is_busy || self.seen(cx).is_none()))
                .on_press(cx.listener(|page, _, window, cx| page.approve(window, cx)))
        });
        let is_open = shows.can(Action::Decline);
        let is_declining = self.decision == Some(Decision::Decline);
        let decline = is_open.then(|| {
            Button::new("decline", words::decline(language))
                .look(Look::Quiet)
                .busy(common::loading(language), is_declining)
                .disabled(!is_declining && is_busy)
                .on_press(cx.listener(|page, _, window, cx| {
                    page.decide(Decision::Decline, window, cx);
                }))
        });
        let fault = self.deciding.fault().map(|fault| {
            let text = faults::fault(language, fault);
            problem_line(text.in_sight(), cx)
        });
        if approve.is_none() && decline.is_none() && fault.is_none() {
            return None;
        }
        let buttons = buttons().children(approve).children(decline);
        let unseen = (self.numbers.as_ref()).map_or(0, |(numbers, _)| numbers.read(cx).unseen());
        let unseen = (is_ready && unseen > 0).then(|| {
            let text = said(words::unseen_parts(language, unseen).in_sight());
            div().max_w(u(PROSE)).mt(XXL).child(text)
        });
        let buttons = buttons.mt(if unseen.is_some() { M } else { XXL });
        Some(div().body().children(unseen).child(buttons).children(fault))
    }

    /// What the page shows before the study is here.
    fn nothing(&self, cx: &Context<Self>) -> Div {
        let language = language(cx);
        match &self.asked {
            Loaded::Fault(fault) => {
                let again = faults::is_passing(fault).then(|| {
                    let again = Button::new("again", common::try_again(language))
                        .on_press(cx.listener(|page, _, window, cx| page.ask(window, cx)));
                    buttons().child(again)
                });
                div()
                    .body()
                    .child(problem(faults::fault(language, fault).in_sight(), cx))
                    .children(again)
            }
            _ => div()
                .body()
                .child(Late::new("study-loading", common::loading(language)).in_line()),
        }
    }
}

/// A line of buttons below a text.
fn buttons() -> Div {
    div()
        .mt(L)
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(M)
        .gap_y(S)
}

fn problem_line(text: impl Into<SharedString>, cx: &App) -> Div {
    div().mt(M).max_w(u(PROSE)).child(problem(text, cx))
}

impl Render for StudyView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line = self.line(cx).cloned();
        let leaves = self.leaves(cx);
        let (Some(study), Some(line)) = (self.asked.ready(), line) else {
            return self.nothing(cx);
        };
        let language = language(cx);
        let now = self.desk.read(cx).now();
        let purpose = (!study.content.purpose.is_empty()).then(|| {
            div()
                .body()
                .max_w(u(PROSE))
                .mb(M)
                .text_color(theme(cx).text_2)
                .child(Text::new(
                    "purpose".into(),
                    study.content.purpose.clone().into(),
                ))
        });
        let stale = self
            .stale
            .as_ref()
            .map(|fault| problem_line(faults::fault(language, fault).in_sight(), cx));
        let result = self.result.clone().map(|result| {
            part("result", result_texts::title(language), cx)
                .body()
                .child(div().mt(M).child(result))
        });
        let stays = line.can_decide.then(|| self.stays(study, cx));
        let shows = self.shows(&line, cx);
        let decision = self.decision(&shows, cx);
        div()
            .children(purpose)
            .child(state(&line, shows.sentence.clone(), now, cx))
            .child(self.manage.clone())
            .children(stale)
            .children(result)
            .child(asked(&study.content, cx))
            .child(people(study, cx))
            .children(stays)
            .children(leaves)
            .children(self.left(&line, cx))
            .child(sees(study, cx))
            .child(exposed(study, cx))
            .child(self.definition(study, cx))
            .children(decision)
    }
}
