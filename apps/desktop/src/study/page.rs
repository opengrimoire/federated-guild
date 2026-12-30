//! The page of a study, its file, and the decision of the person.

use std::mem;

use gpui::{
    App, Bounds, ClipboardItem, Context, Div, Entity, EventEmitter, FocusHandle, IntoElement,
    ParentElement, Render, Role, SharedString, Subscription, Task, Text, Window, canvas, div,
    prelude::*, px, size,
};
use guild_app::{Fault, FileView, ProposalId, Situation, StudyLine, StudyPage};

use super::Row;
use super::asked::{asked, asked_line};
use super::manage::{Act, Manage, Managed};
use super::numbers::{Numbers, Outdated};
use super::own_file::{columns_in_use, own_file};
use super::part;
use super::people::{people, people_line};
use super::seen::{HasLines, Seen, exposed, sees};
use super::shows::{Action, First, OwnFile, Rows, Shows, Step, shows};
use super::state::state;
use crate::app::route::{Opens, View};
use crate::assets::Icon;
use crate::file::findings::is_open;
use crate::format::{count, record_moment};
use crate::parts::button::{Button, Look};
use crate::parts::cut::cut;
use crate::parts::dialog::text_dialog;
use crate::parts::doing::Doing;
use crate::parts::focus::Borrowed;
use crate::parts::fold::{Fold, Folds};
use crate::parts::help::help;
use crate::parts::icon::icon;
use crate::parts::late::Late;
use crate::parts::marker::marker;
use crate::parts::page::{Actions, Layout, Page, Side};
use crate::parts::problem::problem;
use crate::parts::recent::Recent;
use crate::parts::said::said;
use crate::parts::space::{self, L, M, S, XL, XS, stack};
use crate::parts::steps::Steps;
use crate::parts::style::{PROSE, TextStyles, on_first_line};
use crate::result::ResultView;
use crate::texts::faults::{self, Said};
use crate::texts::{common, file as file_texts, history, language, study as words};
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
    /// Whether the rows of a study that ended are open.
    is_about_open: bool,
    /// The result, when the study has one.
    result: Option<Entity<ResultView>>,
    /// The dialog of the system. Without this value, its answer goes nowhere.
    choosing: Option<Task<()>>,
    has_no_dialog: bool,
    opening: Doing,
    deciding: Doing,
    decision: Option<Decision>,
    /// Which row of the page is open.
    folds: Folds<Row>,
    /// The line about who sees what, or about what the others find out, whose whole text is open.
    lines: Folds<Seen>,
    /// The dialog with the exact text, when it is open, with the focus that it gives back.
    exact: Option<Borrowed>,
    /// The dialog opens when the study is here. A dialog that is not drawn cannot keep the focus.
    opens_exact: bool,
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
            is_about_open: false,
            result: None,
            choosing: None,
            has_no_dialog: false,
            opening: Doing::default(),
            deciding: Doing::default(),
            decision: None,
            folds: Folds::default(),
            lines: Folds::default(),
            exact: None,
            opens_exact: false,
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

    /// Opens a row, to show it in a scene.
    #[cfg(any(test, feature = "scenes"))]
    pub(crate) fn show_row(&mut self, row: Row, cx: &mut Context<Self>) {
        self.folds.open(row);
        cx.notify();
    }

    /// Opens the whole text of a line about who sees what, to show it in a scene.
    #[cfg(any(test, feature = "scenes"))]
    pub fn show_line(&mut self, line: Seen, cx: &mut Context<Self>) {
        self.lines.open(line);
        cx.notify();
    }

    /// Opens the exact text, to show it in a scene.
    #[cfg(any(test, feature = "scenes"))]
    pub fn show_exact_text(&mut self, cx: &mut Context<Self>) {
        self.opens_exact = true;
        cx.notify();
    }

    /// Shows the table of the chosen part of the result, for a scene.
    #[cfg(any(test, feature = "scenes"))]
    pub fn show_table(&self, cx: &mut Context<Self>) {
        if let Some(result) = &self.result {
            result.update(cx, ResultView::show_table);
        }
    }

    /// The study as the core knows it.
    #[cfg(test)]
    pub fn study(&self) -> Option<&StudyPage> {
        self.asked.ready()
    }

    /// The numbers that would leave, when the page has them.
    #[cfg(test)]
    pub fn numbers(&self) -> Option<&Entity<Numbers>> {
        self.numbers.as_ref().map(|(numbers, _)| numbers)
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

    /// Goes to what leaves this computer and opens its numbers, once and only when they are here. The focus goes there too, so a screen reader says where the person is.
    fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shows_leaves && self.seen(cx).is_some() {
            self.shows_leaves = false;
            self.is_arriving = true;
            self.folds.open(Row::Leaves);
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
        // The person went on with the file that is here, so why another one did not open is old.
        self.opening.forget();
        self.has_no_dialog = false;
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

    /// The button that opens the page of the file.
    fn look(&self, label: impl Into<SharedString>, look: Look, cx: &Context<Self>) -> Button {
        let id = self.id;
        Button::new("look-at-connection", label)
            .look(look)
            .on_press(cx.listener(move |_, _, _, cx| cx.emit(Opens(View::File(id)))))
    }

    /// The button that opens the dialog of the system for a file.
    fn choose_button(
        &self,
        label: impl Into<SharedString>,
        look: Look,
        cx: &Context<Self>,
    ) -> Button {
        Button::new("choose-file", label)
            .look(look)
            .busy(common::loading(language(cx)), self.is_choosing())
            .disabled(self.deciding.is_running())
            .on_press(cx.listener(|page, _, window, cx| page.choose(window, cx)))
    }

    /// What stays here: the file and how it is connected.
    fn stays(&self, asked: &StudyPage, layout: Layout, cx: &Context<Self>) -> Div {
        let language = language(cx);
        match &self.file {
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
                // With a side panel, the way to the file is there. A file with open questions has it as the main action.
                let connection = (file.is_ready && !layout.has_side_panel())
                    .then(|| self.look(words::change(language), Look::Quiet, cx));
                let other = self.choose_button(file_texts::other(language), Look::Quiet, cx);
                div()
                    .child(own_file(file, &asked.content, language, &theme(cx)))
                    .children(missing)
                    .child(buttons().children(connection).child(other))
            }
            Loaded::Ready(None) | Loaded::Fault(_) => space::line(XS)
                .items_start()
                .child(div().min_w_0().child(said(words::no_file(language))))
                .child(help("no-file", words::no_file_help(language))),
        }
    }

    /// The file in one line: its name and how many columns the study uses, or what the app still needs.
    fn stays_line(&self, asked: &StudyPage, cx: &App) -> SharedString {
        let language = language(cx);
        match &self.file {
            Loaded::Waiting => common::loading(language).into(),
            Loaded::Ready(Some(file)) => {
                let open = file.findings.iter().filter(|view| is_open(view)).count();
                if !file.is_ready && open > 0 {
                    let answers = file_texts::missing(language, open);
                    words::file_open(language, &file.name, answers).into()
                } else {
                    let columns = columns_in_use(file, &asked.content);
                    words::file_line(language, columns, &file.name).into()
                }
            }
            Loaded::Ready(None) | Loaded::Fault(_) => words::no_file_line(language).into(),
        }
    }

    /// One row of the page: its name, its line, and its detail when it is the open one.
    fn row(
        &self,
        row: Row,
        name: &'static str,
        line: SharedString,
        detail: impl FnOnce() -> Div,
        cx: &Context<Self>,
    ) -> gpui::Stateful<Div> {
        let detail = self.folds.is_open(&row).then(detail);
        let fold = Fold::new(row.id(), name)
            .answer(line)
            .detail(detail)
            .of(&self.folds)
            .on_press(cx.listener(move |page, event, _, cx| {
                page.folds.press(row, event, cx);
                cx.notify();
            }));
        div()
            .id(("row", row as usize))
            .role(Role::Group)
            .aria_label(name)
            .child(fold)
    }

    /// Why the last action of the person did nothing: the decision, or the file that they chose.
    fn trouble(&self, cx: &App) -> Option<Said> {
        let language = language(cx);
        if self.has_no_dialog {
            return Some(file_texts::no_dialog(language).into());
        }
        let file = match &self.file {
            Loaded::Fault(fault) => Some(fault),
            _ => None,
        };
        let fault = self.opening.fault().or(self.deciding.fault()).or(file);
        fault.map(|fault| faults::fault(language, fault))
    }

    /// The line of what would leave: how many numbers at most, from the same answer as the tables.
    fn leaves_line(&self, cx: &App) -> SharedString {
        let language = language(cx);
        let Some((numbers, _)) = &self.numbers else {
            let line = match &self.file {
                Loaded::Waiting | Loaded::Ready(Some(FileView { is_ready: true, .. })) => {
                    common::loading(language)
                }
                Loaded::Ready(Some(_)) => words::answer_to_see(language),
                Loaded::Ready(None) | Loaded::Fault(_) => words::connect_to_see(language),
            };
            return line.into();
        };
        let numbers = numbers.read(cx);
        if let Some((parts, most)) = numbers.sizes() {
            words::leaves_line(language, parts, count(most)).into()
        } else if let Some(fault) = numbers.fault() {
            faults::fault(language, fault).lines()
        } else {
            common::loading(language).into()
        }
    }

    /// What would leave this computer, below the line that divides the computer from the rest. The row opens the numbers of each part.
    fn leaves(&self, is_arriving: bool, cx: &Context<Self>) -> impl IntoElement + use<> {
        let language = language(cx);
        let name = words::leaves(language);
        let row = Row::Leaves;
        let fold = Fold::new(row.id(), name)
            .answer(self.leaves_line(cx))
            .of(&self.folds);
        let fold = match &self.numbers {
            Some((numbers, _)) => {
                let detail = self.folds.is_open(&row).then(|| numbers.clone());
                fold.detail(detail)
                    .on_press(cx.listener(move |page, event, _, cx| {
                        page.folds.press(row, event, cx);
                        cx.notify();
                    }))
            }
            None => fold,
        };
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
        div()
            .id("leaves")
            .role(Role::Group)
            .aria_label(name)
            .debug_selector(|| "leaves".to_owned())
            .relative()
            .mt(M)
            .pt(M)
            .border_t_2()
            .border_color(theme(cx).text)
            .track_focus(&self.leaves)
            .child(place.absolute().inset_0())
            .child(fold)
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

    /// The way to the exact text that a person approves.
    fn definition(cx: &Context<Self>) -> Div {
        let open = Button::new("exact-text", words::definition(language(cx)))
            .look(Look::Quiet)
            .on_press(cx.listener(|page, _, window, cx| {
                page.exact = Some(Borrowed::take(window, cx));
                cx.notify();
            }));
        div().mt(L).flex().child(open)
    }

    /// The dialog with the identifier of the study and the text that the computers compare.
    fn exact_text(
        &self,
        asked: &StudyPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let focus = self.exact.as_ref()?;
        let language = language(cx);
        let colors = theme(cx);
        let whole = asked.definition.clone();
        let copy = Button::new("copy-definition", common::copy(language))
            .done(common::copied(language), self.copied.is_shown())
            .on_press(cx.listener(move |page, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(whole.clone()));
                page.copied.starts(|page| &mut page.copied, cx);
            }));
        let done = Button::new("done", common::done(language))
            .look(Look::Main)
            .on_press(cx.listener(|page, _, window, cx| page.hide_exact_text(window, cx)));
        let identifier = stack(XS)
            .child(
                div()
                    .text_color(colors.text_2)
                    .child(said(words::identifier(language))),
            )
            .child(div().note().child(Text::new(
                "identifier".into(),
                asked.line.id.to_string().into(),
            )));
        let text = div()
            .flex()
            .items_center()
            .gap(S)
            .text_color(colors.text_2)
            .child(said(words::definition_text(language)))
            .child(help("exact-note", words::definition_note(language)));
        let exact = div()
            .p(M)
            .border_1()
            .border_color(colors.rule)
            .rounded(u(6.0))
            .note()
            .child(Text::new("exact".into(), asked.definition.clone().into()));
        let content = stack(M)
            .child(identifier)
            .child(stack(XS).child(text).child(exact));
        let page = cx.weak_entity();
        let hide = move |window: &mut Window, cx: &mut App| {
            // The dialog is on the page, so the page is there.
            let _ = page.update(cx, |page, cx| page.hide_exact_text(window, cx));
        };
        Some(text_dialog(
            words::definition(language),
            focus.handle(),
            content,
            div().flex().flex_wrap().gap(S).child(copy).child(done),
            hide,
            window,
            cx,
        ))
    }

    fn hide_exact_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = self.exact.take() {
            focus.give_back(window, cx);
            cx.notify();
        }
    }

    /// The button of an action. A person approves only while the numbers of the file as it is now are here, one press away in their row.
    fn button(&self, action: Action, look: Look, cx: &Context<Self>) -> Option<Button> {
        let language = language(cx);
        let is_busy = self.is_choosing() || self.deciding.is_running();
        let manage = |act: Act| {
            Button::new(act.id(), act.name(language))
                .look(look)
                .on_press(cx.listener(move |page, _, window, cx| {
                    page.manage
                        .update(cx, |manage, cx| manage.ask(act, window, cx));
                }))
        };
        Some(match action {
            Action::Connect => self.choose_button(words::connect(language), look, cx),
            Action::Again => self.choose_button(words::again(language), look, cx),
            Action::Answer { questions } => self.look(words::answer(language, questions), look, cx),
            Action::Look => self.look(words::change(language), look, cx),
            Action::Approve => {
                let is_approving = matches!(self.decision, Some(Decision::Approve { .. }));
                Button::new("approve", words::approve(language))
                    .look(look)
                    .busy(common::loading(language), is_approving)
                    .disabled(!is_approving && (is_busy || self.seen(cx).is_none()))
                    .on_press(cx.listener(|page, _, window, cx| page.approve(window, cx)))
            }
            Action::Decline => {
                let is_declining = self.decision == Some(Decision::Decline);
                Button::new("decline", words::decline(language))
                    .look(look)
                    .busy(common::loading(language), is_declining)
                    .disabled(!is_declining && is_busy)
                    .on_press(cx.listener(|page, _, window, cx| {
                        page.decide(Decision::Decline, window, cx);
                    }))
            }
            Action::Start => manage(Act::Start),
            Action::Stop => manage(Act::Stop),
            Action::Withdraw => manage(Act::Withdraw),
            Action::Record => {
                let id = self.id;
                Button::new("look-at-record", history::left_title(language))
                    .look(look)
                    .on_press(cx.listener(move |_, _, _, cx| cx.emit(Opens(View::Record(id)))))
            }
            // The result has the button that saves it, and the side panel shows that one.
            Action::Save => return None,
        })
    }

    /// Why the main action is not possible now.
    fn reason(&self, shows: &Shows, line: &StudyLine, cx: &App) -> Option<SharedString> {
        let language = language(cx);
        if shows.dim == Some(Action::Start) {
            return Some(words::start_needs(language, count(line.required)).into());
        }
        let (numbers, _) = self.numbers.as_ref()?;
        if shows.main != Some(Action::Approve) {
            return None;
        }
        let numbers = numbers.read(cx);
        if numbers.fault().is_some() {
            return Some(words::needs_numbers(language).into());
        }
        let unseen = numbers.unseen();
        (unseen > 0).then(|| words::unseen_parts(language, unseen).into())
    }

    /// The side panel: the state, the file in use and what the person can do now. In one column the frame makes the bar of it. Why the last action did nothing takes the place of the state, because that is beside the button and always in sight.
    fn side(&self, shows: &Shows, line: &StudyLine, layout: Layout, cx: &Context<Self>) -> Side {
        let language = language(cx);
        let name = match shows.step {
            Step::Decide => words::side_decision(language),
            Step::Wait | Step::Calculate | Step::Result => words::side_study(language),
        };
        let mut actions = if let Some(trouble) = self.trouble(cx) {
            let sign = icon(Icon::Warning).text_color(theme(cx).problem);
            Actions::new().marker(on_first_line(sign)).line(trouble)
        } else {
            let mark = marker(shows.kind, words::marks(language, shows.mark), cx);
            let actions = Actions::new().marker(mark);
            // The heading of the result says the sentence of a study that ended.
            if self.result.is_none() {
                actions.line(shows.sentence.clone())
            } else {
                actions
            }
        };
        let save = self.result.as_ref().filter(|_| shows.can(Action::Save));
        if let Some(save) = save.and_then(|result| result.read(cx).save()) {
            actions = actions.main(save);
        }
        let main = shows
            .main
            .and_then(|action| self.button(action, Look::Main, cx));
        let dim = shows
            .dim
            .and_then(|action| self.button(action, Look::Main, cx));
        if let Some(button) = main.or(dim.map(|button| button.disabled(true))) {
            actions = actions.main(button);
        }
        for action in &shows.quiet {
            if let Some(button) = self.button(*action, Look::Quiet, cx) {
                actions = actions.quiet(button);
            }
        }
        if let Some(reason) = self.reason(shows, line, cx) {
            actions = actions.reason(reason);
        }
        let file = self
            .file()
            .filter(|file| layout.has_side_panel() && file.is_ready && line.can_decide)
            .map(|file| {
                stack(XS)
                    .items_start()
                    .child(cut("side-file", file.name.clone()))
                    .child(self.look(words::change(language), Look::Quiet, cx))
            });
        Side::new().name(name).actions(actions).children(file)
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
                    .child(problem(faults::fault(language, fault), cx))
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

fn problem_line(text: impl Into<Said>, cx: &App) -> Div {
    div().mt(M).max_w(u(PROSE)).child(problem(text, cx))
}

impl Render for StudyView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line = self.line(cx).cloned();
        let is_arriving = mem::take(&mut self.is_arriving);
        if self.opens_exact && self.asked.ready().is_some() {
            self.opens_exact = false;
            self.exact = Some(Borrowed::take(window, cx));
        }
        let title = line.as_ref().map(|line| line.title.clone());
        let frame = |main: Div| Page::new(main).back().question(title.unwrap_or_default());
        let (Some(study), Some(line)) = (self.asked.ready(), line) else {
            return frame(self.nothing(cx));
        };
        let language = language(cx);
        let layout = Layout::in_window(window);
        let now = self.desk.read(cx).now();
        let shows = self.shows(&line, cx);
        // A state with nothing to do has its marker beside the question, and its sentence on the page.
        let has_side =
            shows.has_actions() || !matches!(shows.first, First::Sentence | First::Reason);
        let purpose = (!study.content.purpose.is_empty()).then(|| {
            div()
                .body()
                .max_w(u(PROSE))
                .text_color(theme(cx).text_2)
                .child(Text::new(
                    "purpose".into(),
                    study.content.purpose.clone().into(),
                ))
        });
        let names = Step::ALL.map(|step| words::steps(language, step));
        let steps = Steps::new("steps", names, shows.step.place());
        let sentence = (!has_side).then(|| shows.sentence.clone());
        let state = state(&line, sentence, now, cx).map(|state| state.mt(L));
        let stale = self
            .stale
            .as_ref()
            .map(|fault| problem_line(faults::fault(language, fault), cx));
        let trouble = self.trouble(cx).filter(|_| !has_side);
        let trouble = trouble.map(|text| problem_line(text, cx));
        let result = self.result.clone().map(|result| {
            part("result", shows.sentence.clone(), cx)
                .body()
                .child(div().mt(M).child(result))
        });
        let content = &study.content;
        let asked_row = self.row(
            Row::Asked,
            words::asked(language),
            asked_line(content, language),
            || asked(content, cx),
            cx,
        );
        let people_row = self.row(
            Row::People,
            words::people(language),
            people_line(study, line.invited as usize, language),
            || people(study, cx),
            cx,
        );
        let stays = line.can_decide.then(|| {
            self.row(
                Row::Stays,
                words::stays(language),
                self.stays_line(study, cx),
                || self.stays(study, layout, cx),
                cx,
            )
        });
        let rows = div()
            .mt(L)
            .child(asked_row)
            .child(people_row)
            .children(stays);
        // The way to the record is an action of the page when the study is done.
        let left = (!shows.can(Action::Record))
            .then(|| self.left(&line, cx))
            .flatten();
        let main = div()
            .children(purpose)
            .child(div().mt(M).child(steps))
            .children(state)
            .child(self.manage.clone())
            .children(stale)
            .children(trouble)
            .children(result);
        let can_decide = line.can_decide;
        let about = |cx: &mut Context<Self>| {
            rows.children(can_decide.then(|| self.leaves(is_arriving, cx)))
                .children(left)
                .child(sees(study, &self.lines, cx))
                .child(exposed(study, &self.lines, cx))
                .child(Self::definition(cx))
        };
        let main = match shows.rows {
            Rows::Open => main.child(about(cx)),
            // A study that ended keeps what it said, one step deeper.
            Rows::Folded => {
                let detail = self.is_about_open.then(|| about(cx));
                let fold = Fold::new("about", words::about(language))
                    .detail(detail)
                    .on_press(cx.listener(|page, _, _, cx| {
                        page.is_about_open = !page.is_about_open;
                        cx.notify();
                    }));
                main.child(div().mt(XL).child(fold))
            }
        };
        // The dialog stays when the state changes and the part with its button closes.
        let page = frame(main.children(self.exact_text(study, window, cx)));
        if has_side {
            page.side(self.side(&shows, &line, layout, cx))
        } else {
            page.marker(marker(shows.kind, words::marks(language, shows.mark), cx))
        }
    }
}

impl HasLines for StudyView {
    fn lines(&mut self) -> &mut Folds<Seen> {
        &mut self.lines
    }
}
