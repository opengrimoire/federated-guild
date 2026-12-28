//! The file that a person connects, the choices about it, and the answers of the core.

use std::collections::{BTreeMap, VecDeque};

use gpui::{
    Context, ExternalPaths, FontWeight, IntoElement, ParentElement, Render, SharedString, Styled,
    Task, Window, div, prelude::*,
};
use guild_app::{Answer, Fault, FileView, ProposalId, StudyPage};

use super::date::Parts;
use super::number::FactorField;
use super::reading::reading;
use super::sources::sources;
use crate::parts::button::{Button, Look};
use crate::parts::cut::cut;
use crate::parts::doing::Doing;
use crate::parts::heading::section;
use crate::parts::late::Late;
use crate::parts::problem::problem;
use crate::parts::said::said;
use crate::parts::style::TextStyles;
use crate::texts::{common, faults, file, language};
use crate::theme::{theme, u};
use crate::work::{Chosen, Loaded, NoDialog, Work, choose_file};

/// One choice of the person. It gets the file as it is when its turn comes, because the choice before can change everything.
type Choice = Box<dyn FnOnce(&FileView) -> Option<Answer>>;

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
}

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
        self.file = Loaded::Ready(Some(file));
        self.arrange_factors(window, cx);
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
            self.open(&file, window, cx);
        }
        cx.notify();
    }

    /// Reads a file. A file that the core cannot read leaves the one before in its place.
    pub fn open(&mut self, file: &Chosen, window: &mut Window, cx: &mut Context<Self>) {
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
                page.parts = None;
                page.fault = None;
                page.opened += 1;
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
        self.choices.push_back(Box::new(choice));
        self.send(window, cx);
    }

    /// Sends the next choice, if the core does not work on one.
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_answering {
            return;
        }
        let (revision, answer) = loop {
            let Some(choice) = self.choices.pop_front() else {
                return;
            };
            let Some(file) = self.file() else {
                self.choices.clear();
                return;
            };
            if let Some(answer) = choice(file) {
                break (file.revision, answer);
            }
        };
        let (study, opened) = (self.study, self.opened);
        let answer = cx
            .global::<Work>()
            .run(move |core| async move { core.answer(&study, revision, answer).await });
        self.is_answering = true;
        self.fault = None;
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
        match answer {
            Ok(file) => self.take(file, window, cx),
            // The core has another state than the page, so the choices that wait are about something old.
            Err(Fault::Changed) => {
                self.choices.clear();
                self.load(window, cx);
            }
            Err(fault) if opened == self.opened => {
                self.choices.clear();
                self.fault = Some(fault);
            }
            // The fault is about the file before.
            Err(_) => {}
        }
        self.send(window, cx);
    }

    /// The sentence about what went wrong, if something did.
    fn trouble(&self, cx: &Context<Self>) -> Option<SharedString> {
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
        fault.map(|fault| faults::fault(language, fault).into())
    }
}

impl Render for FilePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let colors = theme(cx);
        let is_known = !matches!(self.file, Loaded::Waiting);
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
        let top = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(u(16.0))
            .gap_y(u(8.0))
            .min_w_0()
            .children(name)
            .child(button);
        let hint = file.is_none().then(|| {
            div()
                .note()
                .text_color(colors.text_2)
                .child(said(file::drop(language)))
        });
        let trouble = self.trouble(cx).map(|text| problem(text, cx));
        let asked = file.zip(self.asked.ready());
        let content = asked.map(|(file, asked)| {
            let this = cx.entity();
            let sources = sources(file, &asked.content, self, &this, window, cx);
            div()
                .mt(u(16.0))
                .child(section(file::connection(language), cx))
                .child(sources)
                .child(section(file::reading(language), cx).mt(u(32.0)))
                .child(reading(file, &this, cx))
        });
        // The study can come after the file.
        let is_late = file.is_some() && matches!(self.asked, Loaded::Waiting);
        let late = is_late.then(|| Late::new("asked", common::loading(language)).in_line());
        div()
            .flex()
            .flex_col()
            .gap(u(12.0))
            .body()
            .map(|page| {
                if is_known {
                    page.child(top).children(hint)
                } else {
                    page.child(Late::new("file", common::loading(language)).in_line())
                }
            })
            .children(trouble)
            .children(late)
            .children(content)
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
                Work::example(Example::new(Start::Usual, Preferences::default())).unwrap(),
            );
        });
        let (page, cx) =
            cx.add_window_view(|window, cx| FilePage::new(Example::undecided(), window, cx));
        cx.run_until_parked();
        page.update_in(cx, |page, window, cx| {
            page.chosen(Err(NoDialog), window, cx);
            assert_eq!(
                page.trouble(cx).as_deref(),
                Some(file::no_dialog(language(cx)))
            );
            page.chosen(Ok(None), window, cx);
            assert_eq!(page.trouble(cx), None);
        });
    }
}
