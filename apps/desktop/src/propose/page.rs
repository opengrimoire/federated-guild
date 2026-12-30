//! The form of a study in its steps, its check by the core, and what the study does beside it.

use std::time::Duration;

use gpui::{
    App, Context, EventEmitter, FocusHandle, IntoElement, ParentElement, Render, Role, Styled,
    Task, Window, div, prelude::*,
};
use guild_app::{DraftCheck, Fault, GroupId, Language, ProposalId, Template};

use super::content::Shown;
use super::errors::{Errors, errors};
use super::fields::{Fields, MeasureFields};
use super::form::Written;
use super::outcome::outcome;
use super::steps::{Step, Way};
use crate::assets::Icon;
use crate::parts::button::{Button, Look};
use crate::parts::doing::Doing;
use crate::parts::focus::reveal;
use crate::parts::icon::icon;
use crate::parts::late::Late;
use crate::parts::page::{Actions, Layout, Page, Side, to_top};
use crate::parts::problem::problem;
use crate::parts::space::{M, XL, XXL, stack};
use crate::parts::steps::Steps;
use crate::parts::style::{TextStyles, on_first_line};
use crate::texts::{common, faults, language, propose};
use crate::theme::theme;
use crate::work::{Loaded, Work};

/// How long the form stays still before the core looks at the study.
const PAUSE: Duration = Duration::from_millis(300);

/// The person leaves the form.
pub enum Leaves {
    /// The group has a new study.
    Proposed(ProposalId),
    /// The person looks at the templates again. The form stays as it is.
    Templates,
}

/// What the core did with a study that the person proposes.
enum Answer {
    Proposed(ProposalId),
    /// The study has problems, so nothing left this computer.
    Wrong(DraftCheck),
}

/// The page where the administrator writes a study for one group.
pub struct ProposePage {
    group: GroupId,
    template: Template,
    fields: Loaded<Fields>,
    /// What the core said last about the study.
    check: Option<DraftCheck>,
    /// The check that comes next. Another one takes its place, so an old answer never replaces a newer one.
    checking: Option<Task<()>>,
    /// Why the core could not look at the study.
    fault: Option<Fault>,
    proposing: Doing,
    way: Way,
    /// The step that the person wants to reach, while the core looks at the last change.
    wanted: Option<Step>,
    /// The focus of the content of the step, for a press on a button that the next step may not have.
    step: FocusHandle,
}

impl EventEmitter<Leaves> for ProposePage {}

impl ProposePage {
    pub fn new(
        group: GroupId,
        template: Template,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut page = Self {
            group,
            template,
            fields: Loaded::Waiting,
            check: None,
            checking: None,
            fault: None,
            proposing: Doing::default(),
            way: Way::new(),
            wanted: None,
            step: cx.focus_handle(),
        };
        page.start(window, cx);
        page
    }

    /// Whether the page is the study of this group from this template.
    pub fn is_for(&self, group: GroupId, template: Template) -> bool {
        self.group == group && self.template == template
    }

    /// Asks the core for a new study.
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fields = Loaded::Waiting;
        cx.notify();
        let (group, template) = (self.group, self.template);
        let answer = cx
            .global::<Work>()
            .run(move |core| async move { core.start_draft(&group, template).await });
        cx.spawn_in(window, async move |page, cx| {
            let answer = answer.await;
            // The page or the window can be closed.
            let _ = page.update_in(cx, |page, window, cx| {
                let start = propose::start(language(cx), template);
                let fields = answer.map(|draft| Fields::new(&draft, start.as_ref(), window, cx));
                page.fields = fields.into();
                page.look(Duration::ZERO, cx);
            });
        })
        .detach();
    }

    /// After a change of the person. The first check comes at once.
    pub fn changed(&mut self, cx: &mut Context<Self>) {
        self.proposing.forget();
        self.wanted = None;
        let pause = if self.check.is_some() {
            PAUSE
        } else {
            Duration::ZERO
        };
        self.look(pause, cx);
    }

    /// Asks the core what is wrong with the study now, after a pause.
    fn look(&mut self, pause: Duration, cx: &mut Context<Self>) {
        cx.notify();
        self.checking = None;
        let written = self.fields.ready().map(|fields| fields.written(cx));
        // Without a number in each of its fields, the page says the problem alone.
        let Some(draft) = written.and_then(|written| written.draft()) else {
            return;
        };
        let work = cx.global::<Work>().clone();
        let group = self.group;
        self.checking = Some(cx.spawn(async move |page, cx| {
            if !pause.is_zero() {
                cx.background_executor().timer(pause).await;
            }
            let answer =
                work.run(move |core| async move { core.check_draft(&group, &draft).await });
            let answer = answer.await;
            let _ = page.update(cx, |page, cx| page.checked(answer, cx));
        }));
    }

    fn checked(&mut self, answer: Result<DraftCheck, Fault>, cx: &mut Context<Self>) {
        self.checking = None;
        cx.notify();
        match answer {
            Ok(check) => {
                self.fault = None;
                let newest = check.newest;
                let is_limited = match &mut self.fields {
                    Loaded::Ready(fields) => fields.time.limit(newest),
                    Loaded::Waiting | Loaded::Fault(_) => false,
                };
                if is_limited {
                    // The answer was about months that the study does not have now.
                    self.look(Duration::ZERO, cx);
                } else {
                    self.check = Some(check);
                }
            }
            Err(fault) => self.fault = Some(fault),
        }
    }

    /// Changes something that is no text.
    pub(super) fn change(&mut self, change: impl FnOnce(&mut Fields), cx: &mut Context<Self>) {
        if let Loaded::Ready(fields) = &mut self.fields {
            change(fields);
            self.changed(cx);
        }
    }

    /// Changes one number to compare.
    pub(super) fn change_measure(
        &mut self,
        index: usize,
        change: impl FnOnce(&mut MeasureFields),
        cx: &mut Context<Self>,
    ) {
        let change = |fields: &mut Fields| {
            if let Some(measure) = fields.measures.get_mut(index) {
                change(measure);
            }
        };
        self.change(change, cx);
    }

    /// Adds or removes a part of the study. The answers before counted the parts in another way.
    pub(super) fn arrange(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        arrange: impl FnOnce(&mut Fields, &mut Window, &mut Context<Self>),
    ) {
        if let Loaded::Ready(fields) = &mut self.fields {
            arrange(fields, window, cx);
            if let Some(check) = &mut self.check {
                check.problems.clear();
            }
            self.proposing.forget();
            self.wanted = None;
            self.look(Duration::ZERO, cx);
            reveal(cx);
        }
    }

    /// Proposes the study, or shows the first problem that it still has.
    pub fn propose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Loaded::Ready(fields) = &self.fields else {
            return;
        };
        if self.proposing.is_running() {
            return;
        }
        self.way.try_all();
        self.wanted = None;
        cx.notify();
        let Some(draft) = fields.written(cx).draft() else {
            self.show_problem(window, cx);
            return;
        };
        // The core looks at the study as it is now, before it proposes it.
        self.checking = None;
        let group = self.group;
        self.proposing.starts(
            |page: &mut Self| &mut page.proposing,
            move |core| async move {
                let check = core.check_draft(&group, &draft).await?;
                if check.problems.is_empty() {
                    core.propose(&group, &draft).await.map(Answer::Proposed)
                } else {
                    Ok(Answer::Wrong(check))
                }
            },
            |page, answer, window, cx| match answer {
                Answer::Proposed(study) => cx.emit(Leaves::Proposed(study)),
                // The person changed the study in the meantime, and its next check is on its way.
                Answer::Wrong(_) if page.checking.is_some() => {}
                Answer::Wrong(check) => {
                    page.checked(Ok(check), cx);
                    let is_shown = page.show_problem(window, cx);
                    if !is_shown && page.checking.is_none() {
                        // The core refuses the study for a reason that no field has.
                        page.fault = Some(Fault::UnfitStudy);
                    }
                }
            },
            window,
            cx,
        );
    }

    /// What each field says now.
    fn errors(&self, written: &Written, language: Language) -> Errors {
        errors(language, written, self.check.as_ref(), &self.way)
    }
}

/// The way through the steps. The page is drawn again by the callers.
impl ProposePage {
    /// Opens a step at its top.
    fn open(&mut self, step: Step, window: &mut Window, cx: &mut App) {
        self.way.go(step);
        window.focus(&self.step, cx);
        to_top(cx);
    }

    /// Goes to the first problem of the form. It answers whether there is one.
    fn show_problem(&mut self, window: &mut Window, cx: &mut App) -> bool {
        let Loaded::Ready(fields) = &self.fields else {
            return false;
        };
        let errors = self.errors(&fields.written(cx), language(cx));
        let Some(step) = errors.first_step() else {
            return false;
        };
        if let Some(focus) = fields.first_wrong(step, &errors, cx) {
            window.focus(&focus, cx);
            reveal(cx);
        }
        self.way.go(step);
        true
    }

    /// Opens a step, or shows the first problem of the steps before it.
    fn arrive(&mut self, target: Step, window: &mut Window, cx: &mut App) {
        let Loaded::Ready(fields) = &self.fields else {
            return;
        };
        let errors = self.errors(&fields.written(cx), language(cx));
        let is_open = errors.first_step().is_none_or(|step| step >= target);
        if is_open {
            self.open(target, window, cx);
        } else {
            self.show_problem(window, cx);
        }
    }

    /// The person goes to a step. The way back is always open, and the way on needs the steps before it without a problem.
    pub fn go(&mut self, target: Step, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        self.wanted = None;
        if target == Step::Template {
            cx.emit(Leaves::Templates);
        } else if target <= self.way.now() {
            self.open(target, window, cx);
        } else {
            self.way.try_before(target);
            if self.checking.is_some() || self.fault.is_some() {
                // The core did not look at the last change yet. The answer opens the step.
                self.wanted = Some(target);
                self.look(Duration::ZERO, cx);
            } else {
                self.arrive(target, window, cx);
            }
        }
    }

    /// The form that the person writes in.
    #[cfg(any(test, feature = "scenes"))]
    pub fn fields(&self) -> Option<&Fields> {
        self.fields.ready()
    }

    /// The step that the person sees.
    #[cfg(test)]
    pub fn step(&self) -> Step {
        self.way.now()
    }
}

/// The steps of a new study in one line. A step is done when the person left it without a problem.
pub fn steps(now: Step, done: impl Fn(Step) -> bool, language: Language) -> Steps {
    let names = Step::ALL.map(|step| propose::steps(language, step));
    Steps::new("propose-steps", names, now.number()).done(Step::ALL.map(done))
}

impl ProposePage {
    /// The whole form in its frame, with what the study does in the side panel.
    fn form(&self, fields: &Fields, window: &Window, cx: &Context<Self>) -> Page {
        let language = language(cx);
        let now = self.way.now();
        let written = fields.written(cx);
        let errors = self.errors(&written, language);
        let shown = Shown {
            fields,
            written: &written,
            errors: &errors,
            check: self.check.as_ref(),
            language,
        };
        let is_done =
            |step| step == Step::Template || (self.way.has_tried(step) && errors.count(step) == 0);
        let page = cx.weak_entity();
        let steps = steps(now, is_done, language).on_go(move |at, window, cx| {
            let Some(step) = Step::at(at) else {
                return;
            };
            // The page is there, because the person pressed a step of it.
            let _ = page.update(cx, |page, cx| page.go(step, window, cx));
        });
        let content = div()
            .id("step")
            .role(Role::Group)
            .aria_label(propose::steps(language, now))
            .track_focus(&self.step)
            .child(shown.step(now, cx));
        let outcome = outcome(&written, shown.check, cx);
        let has_panel = Layout::in_window(window).has_side_panel();
        let (panel, below) = if has_panel {
            (Some(Side::new().child(outcome)), None)
        } else {
            // In one column, what the study does comes right before the person proposes it.
            (None, (now == Step::Rules).then_some(outcome))
        };
        let main = stack(XL)
            .child(steps)
            .child(stack(XXL).child(content).children(below));
        let page = self.page(main, cx).bar(self.bar(&errors, cx));
        match panel {
            Some(panel) => page.side(panel),
            None => page,
        }
    }

    /// The bar of the page: what failed or how many problems there are, and the way to the steps beside this one. The bar is always in sight, so a fault is too.
    fn bar(&self, errors: &Errors, cx: &Context<Self>) -> Actions {
        let language = language(cx);
        let now = self.way.now();
        let actions = Actions::new();
        let fault = self.proposing.fault().or(self.fault.as_ref());
        let actions = match (fault, errors.first_step()) {
            (Some(fault), _) => {
                let sign = icon(Icon::Warning).text_color(theme(cx).problem);
                actions
                    .marker(on_first_line(sign))
                    .line(faults::fault(language, fault).in_sight())
            }
            (None, Some(step)) => {
                let count = errors.total();
                let line = if step == now {
                    propose::problems(language, count)
                } else {
                    propose::problems_in(language, count, propose::steps(language, step))
                };
                actions
                    .line(line)
                    .on_line(cx.listener(|page, _, window, cx| {
                        page.show_problem(window, cx);
                        cx.notify();
                    }))
            }
            (None, None) => actions,
        };
        // The templates are a step above the page, and the way back at its top leads there.
        let actions = match now.before().filter(|&step| step != Step::Template) {
            Some(step) => {
                let go = cx.listener(move |page, _, window, cx| page.go(step, window, cx));
                let back = Button::new("step-before", propose::back_to(language, step));
                actions.quiet(back.look(Look::Quiet).on_press(go))
            }
            None => actions,
        };
        let next = match now.next() {
            Some(step) => Button::new("next", propose::next_step(language, step))
                .on_press(cx.listener(move |page, _, window, cx| page.go(step, window, cx))),
            None => Button::new("propose", propose::propose(language))
                .busy(common::loading(language), self.proposing.is_running())
                .on_press(cx.listener(|page, _, window, cx| page.propose(window, cx))),
        };
        actions.main(next.look(Look::Main))
    }

    /// The frame of the page, with the name of the template.
    fn page(&self, main: impl IntoElement, cx: &App) -> Page {
        let name = propose::templates(language(cx), self.template);
        Page::new(div().body().child(main)).back().title(name)
    }
}

impl Render for ProposePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        if self.checking.is_none()
            && let Some(target) = self.wanted.take()
        {
            self.arrive(target, window, cx);
        }
        match &self.fields {
            Loaded::Waiting => {
                let waiting = Late::new("start", common::loading(language)).in_line();
                self.page(waiting, cx)
            }
            Loaded::Ready(fields) => self.form(fields, window, cx),
            Loaded::Fault(fault) => {
                let again = faults::is_passing(fault).then(|| {
                    Button::new("start-again", common::try_again(language))
                        .on_press(cx.listener(|page, _, window, cx| page.start(window, cx)))
                });
                let content = stack(M)
                    .items_start()
                    .child(problem(faults::fault(language, fault).in_sight(), cx))
                    .children(again);
                self.page(content, cx)
            }
        }
    }
}
