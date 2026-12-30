//! The button that saves a table as a file.

use std::pin::Pin;

use gpui::{Context, IntoElement, Render, SharedString, Task, Window, div, prelude::*};
use guild_app::{Fault, ProposalId};
use guild_study::RowUnit;

use crate::format::table_name;
use crate::parts::button::{Button, Look};
use crate::parts::doing::Doing;
use crate::parts::problem::problem;
use crate::parts::recent::Recent;
use crate::parts::space::S;
use crate::texts::{Language, common, faults, file, history, language, result as words, study};
use crate::work::{Chosen, NoDialog, Work, choose_place};

/// Which table the file gets. The names of its columns are in the language of the app at the moment of the press.
#[derive(Clone, Copy, Debug)]
pub enum Contents {
    /// The complete result of a study with this kind of rows.
    Result(RowUnit),
    /// The numbers of a study that left this computer.
    Sent,
}

impl Contents {
    /// The name that a study without a usable title gets.
    fn name(self, language: Language) -> &'static str {
        match self {
            Self::Result(_) => words::title(language),
            Self::Sent => common::history(language),
        }
    }
}

/// Asks for a place and writes one table there.
pub struct SaveTable {
    study: ProposalId,
    title: String,
    contents: Contents,
    look: Look,
    /// The dialog of the system. Without this value, its answer goes nowhere.
    choosing: Option<Task<()>>,
    has_no_dialog: bool,
    writing: Doing,
    saved: Recent,
}

impl SaveTable {
    pub fn new(study: ProposalId, title: String, contents: Contents, look: Look) -> Self {
        Self {
            study,
            title,
            contents,
            look,
            choosing: None,
            has_no_dialog: false,
            writing: Doing::default(),
            saved: Recent::default(),
        }
    }

    /// Asks where to save the table.
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.choosing.is_some() || self.writing.is_running() {
            return;
        }
        self.writing.forget();
        self.has_no_dialog = false;
        self.saved.ends();
        let language = language(cx);
        let title = match self.contents {
            Contents::Result(_) => self.title.clone(),
            Contents::Sent => history::file_name(language, &self.title),
        };
        let name = table_name(&title, self.contents.name(language));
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
            && self.writing.begin()
        {
            let language = language(cx);
            let work = cx.global::<Work>();
            let write: Pin<Box<dyn Future<Output = Result<(), Fault>>>> = match self.contents {
                Contents::Result(row) => {
                    let words = words::file_words(language, row);
                    Box::pin(work.export_result(self.study, &target, words))
                }
                Contents::Sent => {
                    let words = study::file_words(language);
                    Box::pin(work.export_numbers(self.study, &target, words))
                }
            };
            Doing::waits(
                |this: &mut Self| &mut this.writing,
                write,
                |this, (), _, cx| this.saved.starts(|this| &mut this.saved, cx),
                window,
                cx,
            );
        }
        cx.notify();
    }

    fn trouble(&self, language: Language) -> Option<SharedString> {
        if self.has_no_dialog {
            return Some(file::no_dialog(language).into());
        }
        let fault = self.writing.fault()?;
        Some(faults::fault(language, fault).in_sight())
    }
}

impl Render for SaveTable {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let trouble = self.trouble(language);
        let trouble = trouble.map(|text| div().mt(S).child(problem(text, cx)));
        let button = Button::new("save-table", common::save_table(language))
            .look(self.look)
            .busy(common::save_table(language), self.writing.is_running())
            .done(common::saved(language), self.saved.is_shown())
            .on_press(cx.listener(|this, _, window, cx| this.start(window, cx)));
        div()
            .min_w_0()
            .child(div().flex().child(button))
            .children(trouble)
    }
}
