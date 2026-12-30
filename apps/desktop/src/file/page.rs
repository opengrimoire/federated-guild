//! The file that a person connects, the choices about it, and the answers of the core.

use std::collections::{BTreeMap, VecDeque};
use std::mem;

use gpui::{
    Context, Div, EventEmitter, ExternalPaths, FocusHandle, FontWeight, IntoElement, ParentElement,
    Render, Role, Stateful, Styled, Task, Window, div, prelude::*,
};
use guild_app::{Answer, Fault, FileView, ProposalId, StudyPage};

use super::columns::Columns;
use super::date::Parts;
use super::findings::{Found, Place, is_open};
use super::joins::{Lists, Of};
use super::lines::lines;
use super::number::FactorField;
use super::reading::{reading, summary};
use super::rows::rows;
use super::sources::sources;
use super::steps::{Step, Way};
use crate::parts::button::{Button, Look};
use crate::parts::cut::cut;
use crate::parts::doing::Doing;
use crate::parts::focus::reveal;
use crate::parts::fold::Fold;
use crate::parts::late::Late;
use crate::parts::page::{Actions, Layout, Page, Side, to_top};
use crate::parts::problem::problem;
use crate::parts::said::said;
use crate::parts::space::{L, M, S, XL, line, stack};
use crate::parts::steps::Steps;
use crate::parts::style::TextStyles;
use crate::texts::faults::{self, Said};
use crate::texts::{common, file, language};
use crate::theme::theme;
use crate::work::{Chosen, Loaded, NoDialog, Work, choose_file};

/// The answer for the core. It gets the file as it is when its turn comes, because the choice before can change everything.
type Make = Box<dyn FnOnce(&FileView) -> Option<Answer>>;

/// One choice of the person.
struct Choice {
    answer: Make,
    /// The list whose texts without an answer the choice leaves out. The core names only the first ones of many, so the choice comes again for the next ones.
    again: Option<Of>,
}

/// The file has everything that the study asks for, and the person goes on to the decision.
pub struct Connected;

/// The page of the connection for one study.
pub struct FilePage {
    study: ProposalId,
    /// The file that the core has open for the study. The person sees nothing of the page before the core says whether it has one.
    file: Loaded<Option<FileView>>,
    /// What the study asks for.
    asked: Loaded<StudyPage>,
    /// The dialog of the system is open.
    choosing: Option<Task<()>>,
    has_no_dialog: bool,
    /// The person dropped more than one file.
    has_too_many: bool,
    opening: Doing,
    /// The choices that wait for their turn. The core gets one at a time.
    choices: VecDeque<Choice>,
    is_answering: bool,
    /// Why the last choice failed.
    fault: Option<Fault>,
    /// It counts the files, so the answer about an older file changes nothing.
    opened: u32,
    /// The parts of the date that the person chooses, while the core cannot use them yet.
    pub(super) parts: Option<Parts>,
    /// The place for the factor of each field that has a column, by the identifier of the field.
    pub(super) factors: BTreeMap<String, FactorField>,
    /// The focus of the first finding that waits for the person.
    pub(super) open: FocusHandle,
    /// The focus of the step that the person sees.
    step: FocusHandle,
    /// The focus of each part of the page. An answer can remove the control that gave it, and then the focus stays in its part.
    places: BTreeMap<Place, FocusHandle>,
    /// The person wants to go on, and some choices still wait for the core.
    goes_on: bool,
    /// What the page remembers about each list of texts of the file.
    pub(super) lists: Lists,
    /// The list whose texts the answer that the core works on leaves out, and the first of these texts.
    leaving: Option<(Of, String)>,
    /// The step that the person sees, and the open questions of each step.
    way: Way,
    /// The first finding that waits for the person gets the focus when the page is drawn again.
    seeks: bool,
    /// Whether how the app reads the file is open. A question about the reading opens it. The answer does not close it, because the person still uses its controls.
    reads: Option<bool>,
    /// Whether the person opened or closed the first lines of the file, on a page without a side panel.
    lines: Option<bool>,
}

impl Choice {
    /// The choice that leaves out the texts of a list that have no answer.
    fn leaves(of: Of) -> Self {
        let list = of.clone();
        Self {
            answer: Box::new(move |file| list.leave_out(file)),
            again: Some(of),
        }
    }
}

impl EventEmitter<Connected> for FilePage {}

impl FilePage {
    pub fn new(study: ProposalId, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut page = Self {
            study,
            file: Loaded::Waiting,
            asked: Loaded::Waiting,
            choosing: None,
            has_no_dialog: false,
            has_too_many: false,
            opening: Doing::default(),
            choices: VecDeque::new(),
            is_answering: false,
            fault: None,
            opened: 0,
            parts: None,
            factors: BTreeMap::new(),
            open: cx.focus_handle(),
            step: cx.focus_handle(),
            places: BTreeMap::new(),
            goes_on: false,
            lists: Lists::default(),
            leaving: None,
            way: Way::default(),
            seeks: false,
            reads: None,
            lines: None,
        };
        page.load(window, cx);
        page.ask(window, cx);
        page
    }

    /// The file that the person sees.
    pub fn file(&self) -> Option<&FileView> {
        self.file.ready().and_then(Option::as_ref)
    }

    /// Whether the page waits for the core or for the dialog of the system.
    pub fn is_busy(&self) -> bool {
        self.choosing.is_some() || self.opening.is_running()
    }

    /// Asks the core for the file that it has open.
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let study = self.study;
        let answer = cx
            .global::<Work>()
            .run(move |core| async move { Ok(core.file(&study).await) });
        cx.spawn_in(window, async move |page, cx| {
            let answer = answer.await;
            // The page or the window can be closed.
            let _ = page.update_in(cx, |page, window, cx| {
                match answer {
                    Ok(Some(file)) => page.take(file, window, cx),
                    Ok(None) if page.file().is_none() => page.file = Loaded::Ready(None),
                    // A file that came in the meantime is newer than this answer.
                    Ok(None) => {}
                    Err(fault) => page.file = Loaded::Fault(fault),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks the core what the study asks for.
    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let study = self.study;
        let answer = cx
            .global::<Work>()
            .run(move |core| async move { core.study(&study).await });
        cx.spawn_in(window, async move |page, cx| {
            let answer = answer.await;
            let _ = page.update(cx, |page, cx| {
                page.asked = answer.into();
                if let Loaded::Ready(asked) = &page.asked {
                    let places = Place::all(&asked.content).into_iter();
                    page.places = places.map(|place| (place, cx.focus_handle())).collect();
                }
                page.count();
                cx.notify();
            });
        })
        .detach();
    }

    /// Keeps a view of the file, unless the page already has a newer one.
    fn take(&mut self, file: FileView, window: &mut Window, cx: &mut Context<Self>) {
        if self.file().is_some_and(|now| now.revision >= file.revision) {
            return;
        }
        // The core has the parts now, so the page does not need its own.
        let chosen = self.parts.as_ref().and_then(Parts::source);
        if chosen.is_some() && chosen == file.mapping.date {
            self.parts = None;
        }
        self.lists.follow(&file, cx);
        self.file = Loaded::Ready(Some(file));
        self.count();
        self.arrange_factors(window, cx);
    }

    /// Counts the open questions of each step again. The page needs the file and what the study asks for.
    fn count(&mut self) {
        let (Some(file), Loaded::Ready(asked)) = (self.file(), &self.asked) else {
            return;
        };
        let open = Found::new(file, &asked.content).open_by_step();
        self.way.follow(open);
        if self.way.open_at(Step::File) > 0 && self.reads.is_none() {
            self.reads = Some(true);
        }
    }

    /// Opens the dialog of the system for a file.
    pub fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() {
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
        if let Ok(Some(file)) = answer {
            self.open(&file, window, cx);
        }
        cx.notify();
    }

    /// Takes the files that the person dropped on the window.
    pub fn dropped(&mut self, files: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>) {
        let file = Chosen::dropped(files);
        self.has_too_many = file.is_none();
        if let Some(file) = file {
            // The step of the file says that the app reads it.
            self.go(Step::File, cx);
            self.open(&file, window, cx);
        }
        cx.notify();
    }

    /// Reads a file. A file that the core cannot read leaves the one before in its place.
    pub fn open(&mut self, file: &Chosen, window: &mut Window, cx: &mut Context<Self>) {
        // The person found a way to give a file, so what the dialog could not do is old.
        self.has_no_dialog = false;
        self.has_too_many = false;
        if !self.opening.begin() {
            return;
        }
        Doing::waits(
            |page: &mut Self| &mut page.opening,
            cx.global::<Work>().open_file(self.study, file),
            |page, file, window, cx| {
                // The choices were about the file before.
                page.choices.clear();
                page.goes_on = false;
                page.parts = None;
                // A factor that the person wrote was for the file before.
                page.factors.clear();
                page.fault = None;
                page.lists = Lists::default();
                page.leaving = None;
                page.opened += 1;
                page.way.forget();
                page.reads = None;
                page.lines = None;
                page.take(file, window, cx);
            },
            window,
            cx,
        );
    }

    /// Sends a choice of the person to the core, after the choices that still wait.
    pub fn answer(
        &mut self,
        choice: impl FnOnce(&FileView) -> Option<Answer> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.choices.push_back(Choice {
            answer: Box::new(choice),
            again: None,
        });
        self.send(window, cx);
    }

    /// Leaves out every text of a list that has no answer.
    pub(super) fn leave_others(&mut self, of: Of, window: &mut Window, cx: &mut Context<Self>) {
        // The button goes away with the last text.
        if let Some(focus) = self.places.get(&of.place()) {
            window.focus(focus, cx);
        }
        self.choices.push_back(Choice::leaves(of));
        self.send(window, cx);
    }

    /// Leaves out the next texts of a list, if the answer before brought other ones. The same first text means that the answer changed nothing.
    fn leave_next(&mut self, of: Of, last: &str) {
        let first = self.file().and_then(|file| of.first_open(file));
        if first.is_some_and(|first| first != last) {
            self.choices.push_front(Choice::leaves(of));
        }
    }

    /// Sends a choice that a control of one part of the page gave. The answer can remove that control, so the focus goes to the part.
    pub(super) fn answer_at(
        &mut self,
        place: &Place,
        choice: impl FnOnce(&FileView) -> Option<Answer> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(focus) = self.places.get(place) {
            window.focus(focus, cx);
        }
        self.answer(choice, window, cx);
    }

    /// Goes on to the decision, or to the first finding that waits for the person.
    pub fn next(&mut self, cx: &mut Context<Self>) {
        // The choices that wait can change what is open.
        self.goes_on = self.is_answering || !self.choices.is_empty();
        // The page still shows the file before, and nobody saw the new one.
        if self.goes_on || self.opening.is_running() {
            return;
        }
        let Some(file) = self.file() else {
            return;
        };
        if file.is_ready {
            cx.emit(Connected);
        } else if file.findings.iter().any(is_open) {
            self.seek(cx);
        }
    }

    /// A part of the page that keeps the focus when an answer removes its control. A screen reader says its name.
    pub(super) fn group(
        &self,
        id: &'static str,
        name: &'static str,
        place: &Place,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .role(Role::Group)
            .aria_label(name)
            .when_some(self.places.get(place), |part, focus| {
                part.track_focus(focus)
            })
    }

    /// The focus of one part of the page.
    pub(super) fn place(&self, place: &Place) -> Option<&FocusHandle> {
        self.places.get(place)
    }

    /// Sends the next choice, if the core does not work on one.
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_answering {
            return;
        }
        let (revision, answer, leaving) = loop {
            let Some(choice) = self.choices.pop_front() else {
                return;
            };
            let Some(file) = self.file() else {
                self.choices.clear();
                return;
            };
            if let Some(answer) = (choice.answer)(file) {
                let first = |of: Of| Some((of.first_open(file)?, of));
                let leaving = choice.again.and_then(first);
                break (file.revision, answer, leaving);
            }
        };
        self.leaving = leaving.map(|(first, of)| (of, first));
        let (study, opened) = (self.study, self.opened);
        let answer = cx
            .global::<Work>()
            .run(move |core| async move { core.answer(&study, revision, answer).await });
        self.is_answering = true;
        self.fault = None;
        // The person went on with the file that is here, so why another one did not open is old.
        self.opening.forget();
        cx.spawn_in(window, async move |page, cx| {
            let answer = answer.await;
            let _ = page.update_in(cx, |page, window, cx| {
                page.is_answering = false;
                page.answered(answer, opened, window, cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn answered(
        &mut self,
        answer: Result<FileView, Fault>,
        opened: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let leaving = self.leaving.take();
        match answer {
            Ok(file) => {
                self.take(file, window, cx);
                if let Some((of, last)) = leaving {
                    self.leave_next(of, &last);
                }
            }
            // The core has another state than the page, so the choices that wait are about something old.
            Err(Fault::Changed) if opened == self.opened => {
                self.choices.clear();
                self.goes_on = false;
                self.load(window, cx);
            }
            Err(fault) if opened == self.opened => {
                self.choices.clear();
                self.goes_on = false;
                self.fault = Some(fault);
            }
            // The fault is about the file before.
            Err(_) => {}
        }
        self.send(window, cx);
        if self.goes_on {
            self.next(cx);
        }
    }

    /// The sentence about what went wrong, if something did.
    fn trouble(&self, cx: &Context<Self>) -> Option<Said> {
        let language = language(cx);
        if self.has_no_dialog {
            return Some(file::no_dialog(language).into());
        }
        if self.has_too_many {
            return Some(file::one_file(language).into());
        }
        let fault = match (&self.file, &self.asked) {
            (Loaded::Fault(fault), _) | (_, Loaded::Fault(fault)) => Some(fault),
            _ => None,
        };
        let fault = self.opening.fault().or(self.fault.as_ref()).or(fault);
        fault.map(|fault| faults::fault(language, fault))
    }
}

impl FilePage {
    /// The person goes to a step, which starts at its top.
    pub fn go(&mut self, step: Step, cx: &mut Context<Self>) {
        self.way.go(step);
        to_top(cx);
        cx.notify();
    }

    /// The person goes to a step with a button that the next step may not have, so the focus goes to the step.
    fn go_from_bar(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        self.go(step, cx);
        window.focus(&self.step, cx);
    }

    /// Opens how the app reads the file, to show it in a scene.
    #[cfg(any(test, feature = "scenes"))]
    pub fn show_reading(&mut self, cx: &mut Context<Self>) {
        self.reads = Some(true);
        cx.notify();
    }

    /// The step that the person sees.
    #[cfg(test)]
    pub fn step(&self) -> Step {
        self.way.now()
    }

    /// Goes to the first finding that waits for the person, in whichever step it is.
    pub fn seek(&mut self, cx: &mut Context<Self>) {
        let Some(step) = self.way.asks() else {
            return;
        };
        self.way.go(step);
        if step == Step::File {
            // The question is among the choices about the reading.
            self.reads = Some(true);
        }
        // The finding gets the focus when its step is drawn.
        self.seeks = true;
        cx.notify();
    }

    /// Whether the page shows how the app reads the file.
    fn shows_reading(&self) -> bool {
        self.reads.unwrap_or_default()
    }

    /// How the app reads the file: one row that says it in a few words, and the choices under it.
    fn read(&self, file: &FileView, found: &Found, cx: &Context<Self>) -> Stateful<Div> {
        let language = language(cx);
        let this = cx.entity();
        let findings = found.show(&Place::Reading, self, &this, cx);
        let is_open = self.shows_reading();
        let fold = Fold::new("reading-fold", file::reading(language))
            .answer(summary(file, cx))
            .detail(is_open.then(|| reading(file, &this, cx)))
            .on_press(cx.listener(move |page, _, _, cx| {
                page.reads = Some(!is_open);
                cx.notify();
            }));
        self.group("reading", file::reading(language), &Place::Reading)
            .flex()
            .flex_col()
            .gap(L)
            .children(findings)
            .child(fold)
    }

    /// The file that the person chose, with the button for another one. Without a file it says which files the app reads.
    fn chosen_file(&self, cx: &Context<Self>) -> Div {
        let language = language(cx);
        let file = self.file();
        let label = if file.is_some() {
            file::other(language)
        } else {
            file::open(language)
        };
        let button = Button::new("choose-file", label)
            .look(if file.is_some() {
                Look::Quiet
            } else {
                Look::Main
            })
            .busy(common::loading(language), self.is_busy())
            .on_press(cx.listener(|page, _, window, cx| page.choose(window, cx)));
        let name = file.map(|file| {
            div()
                .min_w_0()
                .font_weight(FontWeight::SEMIBOLD)
                .child(cut("file-name", file.name.clone()))
        });
        let top = line(L)
            .flex_wrap()
            .gap_y(S)
            .min_w_0()
            .children(name)
            .child(button);
        let hint = file.is_none().then(|| {
            div()
                .note()
                .text_color(theme(cx).text_2)
                .child(said(file::kinds(language)))
                .child(said(file::stays(language)))
        });
        stack(M).child(top).children(hint)
    }

    /// The bar of the page: how many answers the app needs, and the way to the steps beside this one.
    fn bar(&self, file: &FileView, cx: &Context<Self>) -> Actions {
        let language = language(cx);
        let now = self.way.now();
        let open = self.way.open();
        let actions = Actions::new();
        let actions = if open > 0 {
            let line = match self.way.asks() {
                Some(step) if step != now => {
                    file::missing_in(language, open, file::steps(language, step))
                }
                _ => file::missing(language, open),
            };
            actions
                .line(line)
                .on_line(cx.listener(|page, _, _, cx| page.seek(cx)))
        } else if file.is_ready {
            actions.line(file::complete(language))
        } else {
            actions
        };
        let actions = match now.before() {
            Some(step) => {
                let go = cx.listener(move |page, _, window, cx| page.go_from_bar(step, window, cx));
                let back = Button::new("step-before", file::back_to(language, step));
                actions.quiet(back.look(Look::Quiet).on_press(go))
            }
            None => actions,
        };
        let next = match now.next() {
            Some(step) => Button::new("next", file::next_step(language, step)).on_press(
                cx.listener(move |page, _, window, cx| page.go_from_bar(step, window, cx)),
            ),
            None => Button::new("next", file::next(language))
                .disabled(!file.is_ready)
                .on_press(cx.listener(|page, _, _, cx| page.next(cx))),
        };
        actions.main(next.look(Look::Main))
    }
}

impl Render for FilePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        if mem::take(&mut self.seeks) {
            window.focus(&self.open, cx);
            reveal(cx);
        }
        let frame = |main: Div| Page::new(main).back().title(file::title(language));
        if matches!(self.file, Loaded::Waiting) {
            return frame(div().child(Late::new("file", common::loading(language)).in_line()));
        }
        let this = cx.entity();
        let now = self.way.now();
        let file = self.file();
        let asked = file.zip(self.asked.ready());
        let names = Step::ALL.map(|step| file::steps(language, step));
        // A step with a question that waits has no check.
        let done = Step::ALL.map(|step| asked.is_some() && self.way.open_at(step) == 0);
        let steps = Steps::new("file-steps", names, now.number()).done(done);
        // Without a file the other steps have nothing.
        let steps = if asked.is_some() {
            let page = cx.weak_entity();
            steps.on_go(move |at, _, cx| {
                let Some(step) = Step::at(at) else {
                    return;
                };
                // The page is there, because the person pressed a step of it.
                let _ = page.update(cx, |page, cx| page.go(step, cx));
            })
        } else {
            steps
        };
        let trouble = self.trouble(cx).map(|text| problem(text, cx));
        // Without the study the page has no steps, and the app does not ask again alone.
        let again = matches!(&self.asked, Loaded::Fault(fault) if faults::is_passing(fault));
        let again = again.then(|| {
            let again = Button::new("again", common::try_again(language))
                .on_press(cx.listener(|page, _, window, cx| page.ask(window, cx)));
            div().flex().child(again)
        });
        let step = match (asked, now) {
            (Some((file, asked)), Step::Columns) => {
                let found = Found::new(file, &asked.content);
                let columns = Columns::new(file, language);
                sources(&found, &columns, self, &this, window, cx).into_any_element()
            }
            (Some((file, asked)), Step::Rows) => {
                let found = Found::new(file, &asked.content);
                let columns = Columns::new(file, language);
                rows(file, &found, &columns, self, &this, cx).into_any_element()
            }
            (asked, _) => {
                let read = asked.map(|(file, asked)| {
                    let found = Found::new(file, &asked.content);
                    self.read(file, &found, cx)
                });
                // The study can come after the file.
                let is_late = file.is_some() && matches!(self.asked, Loaded::Waiting);
                let late = is_late.then(|| Late::new("asked", common::loading(language)).in_line());
                stack(XL)
                    .child(self.chosen_file(cx))
                    .children(late)
                    .children(read)
                    .into_any_element()
            }
        };
        // The app knows the open questions only with the file and the study.
        let bar = asked.map(|(file, _)| self.bar(file, cx));
        // The part with the focus says which columns of the file stand out.
        let mut part = self.places.iter();
        let part = part.find(|(_, focus)| focus.contains_focused(window, cx));
        let part = part.map(|(part, _)| part);
        let has_panel = Layout::in_window(window).has_side_panel();
        // In the step of the file, the lines come after the name of the file and the choices that change them.
        let lines_come_after = now == Step::File;
        let (panel, fold) = match file {
            Some(file) if has_panel => {
                let lines = lines(file, file::preview(language), part, cx);
                (Some(Side::new().child(lines)), None)
            }
            Some(file) => {
                // The choices about the reading change these lines, so the lines are open beside them.
                let asks = now == Step::File && self.shows_reading();
                let is_open = self.lines.unwrap_or(asks);
                let fold =
                    Fold::new("lines-fold", file::preview(language))
                        .detail(is_open.then(|| {
                            lines(file, file::preview(language), part, cx).below_its_name()
                        }))
                        .on_press(cx.listener(move |page, _, _, cx| {
                            page.lines = Some(!is_open);
                            cx.notify();
                        }));
                (None, Some(fold))
            }
            None => (None, None),
        };
        let (before, after) = if lines_come_after {
            (None, fold)
        } else {
            (fold, None)
        };
        // Without a file, the page says that the file stays on this computer.
        let before_approval = file.is_some().then(|| {
            div()
                .note()
                .text_color(theme(cx).text_2)
                .child(said(file::before_approval(language)))
        });
        let step = div()
            .id("step")
            .role(Role::Group)
            .aria_label(file::steps(language, now))
            .track_focus(&self.step)
            .child(step);
        let main = stack(XL)
            .body()
            .child(stack(M).child(steps).children(before_approval))
            .children(trouble)
            .children(again)
            .children(before)
            .child(step)
            .children(after);
        let page = frame(main);
        let page = match panel {
            Some(panel) => page.side(panel),
            None => page,
        };
        match bar {
            Some(bar) => page.bar(bar),
            None => page,
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
    use guild_app::Preferences;
    use guild_data::{Dash, DateOrder, DateSource, Header, Keep, Mark, NumberSource};

    use super::*;
    use crate::file::date::source_column;
    use crate::file::findings::about_table;
    use crate::file::number::{column_of, number_column};
    use crate::scenes::{Example, MARKET, ORDERS, PICTURE, SALES, SHOP, Start};
    use crate::testing::dress;

    #[gpui::test]
    fn a_system_without_a_window_for_files_does_not_stay_silent(cx: &mut TestAppContext) {
        cx.update(|cx| {
            dress(cx);
            cx.set_global(
                Work::example(Example::new(Start::Usual, Preferences::default())).unwrap(),
            );
        });
        let (page, cx) =
            cx.add_window_view(|window, cx| FilePage::new(Example::undecided(), window, cx));
        cx.run_until_parked();
        page.update_in(cx, |page, window, cx| {
            page.chosen(Err(NoDialog), window, cx);
            assert_eq!(page.trouble(cx), Some(file::no_dialog(language(cx)).into()));
            page.chosen(Ok(None), window, cx);
            assert_eq!(page.trouble(cx), None);
        });
    }

    /// The page alone in a window, with the invented file of a shop.
    fn with_sales(cx: &mut TestAppContext) -> (Entity<FilePage>, &mut VisualTestContext) {
        let (page, cx) = alone(cx);
        open(&page, SALES, cx);
        (page, cx)
    }

    fn open(page: &Entity<FilePage>, name: &str, cx: &mut VisualTestContext) {
        page.update_in(cx, |page, window, cx| {
            page.open(&Chosen::example(name), window, cx);
        });
        cx.run_until_parked();
    }

    fn file(page: &Entity<FilePage>, cx: &VisualTestContext) -> FileView {
        page.read_with(cx, |page, _| page.file().cloned()).unwrap()
    }

    /// The page alone in a window, before the person chose a file.
    fn alone(cx: &mut TestAppContext) -> (Entity<FilePage>, &mut VisualTestContext) {
        cx.update(|cx| {
            dress(cx);
            cx.set_global(
                Work::example(Example::new(Start::Usual, Preferences::default())).unwrap(),
            );
        });
        let (page, cx) =
            cx.add_window_view(|window, cx| FilePage::new(Example::undecided(), window, cx));
        cx.run_until_parked();
        (page, cx)
    }

    /// The step that the person sees, and the open questions of each step.
    fn way(page: &Entity<FilePage>, cx: &VisualTestContext) -> (Step, [usize; 3]) {
        page.read_with(cx, |page, _| {
            (page.way.now(), Step::ALL.map(|step| page.way.open_at(step)))
        })
    }

    #[gpui::test]
    fn a_file_that_needs_no_answer_opens_at_the_rows(cx: &mut TestAppContext) {
        let (page, cx) = alone(cx);
        assert_eq!(way(&page, cx), (Step::File, [0, 0, 0]));
        open(&page, SHOP, cx);
        assert_eq!(way(&page, cx), (Step::Rows, [0, 0, 0]));
    }

    #[gpui::test]
    fn a_file_with_questions_opens_at_the_first_step_that_has_one(cx: &mut TestAppContext) {
        let (page, cx) = alone(cx);
        open(&page, MARKET, cx);
        let (now, asked) = way(&page, cx);
        assert_eq!(now, Step::Columns);
        assert_eq!(asked, [0, 1, 1]);
        // The orders have the names of the study, and only their rows ask something.
        open(&page, ORDERS, cx);
        assert_eq!(way(&page, cx), (Step::Rows, [0, 0, 3]));
        // Another file opens at its own step, whatever step the person was at.
        page.update(cx, |page, _| page.way.go(Step::File));
        open(&page, SHOP, cx);
        assert_eq!(way(&page, cx).0, Step::Rows);
    }

    #[gpui::test]
    fn a_file_that_the_app_cannot_read_stays_at_the_file(cx: &mut TestAppContext) {
        let (page, cx) = alone(cx);
        open(&page, PICTURE, cx);
        assert_eq!(way(&page, cx), (Step::File, [0, 0, 0]));
        // The file before stays in its place, at the step where the person was.
        open(&page, SALES, cx);
        open(&page, PICTURE, cx);
        assert_eq!(way(&page, cx).0, Step::Columns);
    }

    #[gpui::test]
    fn a_study_that_did_not_come_can_be_asked_again(cx: &mut TestAppContext) {
        let (page, cx) = with_sales(cx);
        page.update(cx, |page, cx| {
            page.asked = Loaded::Fault(Fault::Busy);
            cx.notify();
        });
        cx.run_until_parked();
        let again = cx.debug_bounds("again").expect("a way to ask again");
        cx.simulate_click(again.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(page.read_with(cx, |page, _| page.asked.ready().is_some()));
        assert!(cx.debug_bounds("again").is_none());
    }

    #[gpui::test]
    fn the_problem_of_a_new_file_takes_the_place_of_the_one_of_the_dialog(cx: &mut TestAppContext) {
        let (page, cx) = with_sales(cx);
        page.update_in(cx, |page, window, cx| {
            page.chosen(Err(NoDialog), window, cx);
        });
        // The person drops a file that is no table.
        open(&page, PICTURE, cx);
        page.update_in(cx, |page, _, cx| {
            let trouble = page.trouble(cx);
            assert!(trouble.is_some());
            assert_ne!(trouble, Some(file::no_dialog(language(cx)).into()));
        });
    }

    #[gpui::test]
    fn a_choice_about_a_number_is_only_for_the_column_that_the_person_saw(cx: &mut TestAppContext) {
        let (page, cx) = with_sales(cx);
        let seen = file(&page, cx);
        let before = number_column(&seen, "clients").cloned().unwrap();
        let columns = seen.columns.iter().map(|view| &view.column);
        let other = columns.clone().find(|column| **column != before);
        let other = NumberSource::column(other.unwrap().clone());
        let source = Some(other.clone());
        page.update_in(cx, |page, window, cx| {
            // The first choice is still on its way when the person makes the second one.
            let field = "clients".to_owned();
            page.answer(move |_| Some(Answer::Field { field, source }), window, cx);
            let comma = |mark: &mut Option<Mark>, _: &mut Option<Dash>| *mark = Some(Mark::Comma);
            page.read_number("clients".to_owned(), comma, window, cx);
        });
        cx.run_until_parked();
        assert_eq!(column_of(&file(&page, cx), "clients"), Some(&other));
    }

    #[gpui::test]
    fn a_choice_about_the_date_is_only_for_the_column_that_the_person_saw(cx: &mut TestAppContext) {
        let (page, cx) = with_sales(cx);
        let seen = file(&page, cx);
        let before = seen.mapping.date.as_ref().and_then(source_column).cloned();
        let columns = seen.columns.iter().map(|view| &view.column);
        let other = columns
            .clone()
            .find(|column| Some(*column) != before.as_ref());
        let other = DateSource::Column {
            column: other.unwrap().clone(),
            order: None,
        };
        let source = Some(other.clone());
        page.update_in(cx, |page, window, cx| {
            page.answer(move |_| Some(Answer::Date { source }), window, cx);
            page.choose_order(DateOrder::YearFirst, window, cx);
        });
        cx.run_until_parked();
        assert_eq!(file(&page, cx).mapping.date, Some(other));
    }

    #[gpui::test]
    fn a_choice_about_rows_is_only_for_the_table_that_the_person_saw(cx: &mut TestAppContext) {
        let (page, cx) = with_sales(cx);
        let seen = file(&page, cx);
        let answer = Answer::EqualRows { keep: Keep::Keep };
        let choice = about_table(&seen, answer.clone());
        assert_eq!(choice(&seen), Some(answer));
        // The person chose another way to read the file, and it has other rows.
        let mut other = seen.clone();
        other.mapping.choices.header = Some(Header::None);
        assert_eq!(choice(&other), None);
    }
}
