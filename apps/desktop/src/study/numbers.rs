//! The own numbers of a study, exactly as they leave this computer, with one table for each part.

use gpui::{
    App, Context, EventEmitter, FocusHandle, IntoElement, Render, SharedString, Window, div,
    prelude::*,
};
use guild_app::{Fault, NumbersLine, NumbersPage, NumbersPart, ProposalId, SumView};
use guild_study::Study;

use crate::format::{average_decimals, count, number, period};
use crate::parts::button::{Button, Look};
use crate::parts::doing::Doing;
use crate::parts::late::Late;
use crate::parts::problem::problem;
use crate::parts::said::said;
use crate::parts::space::{L, M, XL};
use crate::parts::style::{PROSE, TextStyles};
use crate::parts::table::{Cell, Table};
use crate::texts::{Language, common, faults, history, language, study as words};
use crate::theme::{theme, u};
use crate::work::Work;

/// The numbers are about a file that is not open any more.
pub struct Outdated;

/// Where the numbers come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    /// The open file, at this revision. Another revision needs another value of `Numbers`, so no number of an old file stays in sight.
    File(u32),
    /// The record of what left this computer.
    Record,
}

/// The numbers that would leave this computer, or that left it.
pub struct Numbers {
    study: ProposalId,
    source: Source,
    content: Study,
    pages: Vec<NumbersPage>,
    asking: Doing,
    /// The first part of the last page, which gets the focus of the button that brought it.
    newest: FocusHandle,
}

impl EventEmitter<Outdated> for Numbers {}

impl Numbers {
    /// The numbers of the open file, as they would leave.
    pub fn planned(
        study: ProposalId,
        revision: u32,
        content: Study,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new(study, Source::File(revision), content, window, cx)
    }

    /// The numbers that left.
    pub fn sent(
        study: ProposalId,
        content: Study,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new(study, Source::Record, content, window, cx)
    }

    fn new(
        study: ProposalId,
        source: Source,
        content: Study,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut numbers = Self {
            study,
            source,
            content,
            pages: Vec::new(),
            asking: Doing::default(),
            newest: cx.focus_handle(),
        };
        numbers.ask(false, window, cx);
        numbers
    }

    /// The revision of the file that these numbers come from.
    pub fn revision(&self) -> Option<u32> {
        match self.source {
            Source::File(revision) => Some(revision),
            Source::Record => None,
        }
    }

    /// Whether the person can see the numbers.
    pub fn is_here(&self) -> bool {
        !self.pages.is_empty()
    }

    /// How many parts with data of the person are not on the page yet.
    pub fn unseen(&self) -> usize {
        let shown: usize = self.pages.iter().map(|page| page.parts.len()).sum();
        let first = self.pages.first();
        first.map_or(0, |page| page.with_data.saturating_sub(shown))
    }

    /// Asks for the next parts.
    fn ask(&mut self, is_wanted: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.asking.begin() {
            return;
        }
        let (study, source, page) = (self.study, self.source, self.pages.len());
        let answer = cx.global::<Work>().run(move |core| async move {
            match source {
                Source::File(revision) => core.planned_numbers(&study, revision, page).await,
                Source::Record => core.sent_numbers(&study, page).await,
            }
        });
        cx.spawn_in(window, async move |numbers, cx| {
            let answer = answer.await;
            // The page or the window can be closed.
            let _ = numbers.update_in(cx, |numbers, window, cx| {
                if matches!(answer, Err(Fault::Changed)) {
                    cx.emit(Outdated);
                }
                if let Some(page) = numbers.asking.end(answer) {
                    numbers.pages.push(page);
                    if is_wanted {
                        window.focus(&numbers.newest, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask(true, window, cx);
    }

    /// What the page says after the tables, when a part has nothing.
    fn rest(&self, language: Language) -> Option<SharedString> {
        let page = self.pages.first()?;
        if page.with_data == 0 {
            let none = match self.source {
                Source::File(_) => words::no_parts(language).in_sight(),
                Source::Record => history::no_parts(language).into(),
            };
            return Some(none);
        }
        let others = page.total.saturating_sub(page.with_data);
        (others > 0).then(|| words::other_parts(language, others).into())
    }
}

/// One part as a table. Every number in it is of this organization.
fn table(index: usize, part: &NumbersPart, study: &Study, language: Language) -> Option<Table> {
    let field = study.field(&part.part.field)?;
    let decimals = usize::from(field.decimals);
    let has = |sum: fn(&guild_app::ValuesView) -> bool| {
        let mut values = part.lines.iter().filter_map(|line| line.values.as_ref());
        values.any(|values| values.has_data && sum(values))
    };
    let has_rows = has(|values| values.all_rows.is_some());
    let has_averages = has(|values| values.by_organization.is_some());
    let mut heads: Vec<SharedString> = vec![
        words::time(language).into(),
        words::units(language, study.row).into(),
    ];
    if has_rows {
        heads.push(words::column_sum(language).into());
        heads.push(words::column_squares(language).into());
    }
    if has_averages {
        heads.push(words::column_average(language).into());
        heads.push(words::column_average_square(language).into());
    }
    let sum = |view: Option<SumView>, decimals: usize| {
        let texts = view.map(|view| [view.sum, view.squares].map(|value| number(value, decimals)));
        texts.unwrap_or_default().map(|text| Cell::new(text).own())
    };
    let row = |line: &NumbersLine| {
        let mut row = vec![Cell::new(period(language, line.period))];
        let values = line.values.as_ref().filter(|values| values.has_data);
        let Some(values) = values.filter(|_| line.has_data) else {
            let note = if line.has_data {
                words::only_counted(language)
            } else {
                words::no_data(language)
            };
            row.push(Cell::new(note).note());
            return row;
        };
        row.push(Cell::new(count(values.rows)).own());
        if has_rows {
            row.extend(sum(values.all_rows, decimals));
        }
        if has_averages {
            row.extend(sum(values.by_organization, average_decimals(field)));
        }
        row
    };
    let rows = part.lines.iter().map(row).collect();
    let mut name = part.part.categories.clone();
    name.push(field.label.clone());
    let table = Table::new(("part", index), name.join(", "), heads, rows);
    Some(table.unit(field.unit.clone()))
}

impl Render for Numbers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let last = self.pages.len().saturating_sub(1);
        let mut index = 0;
        let mut pages = Vec::new();
        for (place, page) in self.pages.iter().enumerate() {
            let mut tables = Vec::new();
            for part in page.parts.iter().filter(|part| part.has_data) {
                let table = table(index, part, &self.content, language);
                tables.extend(table.map(|table| div().mt(XL).child(table)));
                index += 1;
            }
            let page = div()
                .id(("parts", place))
                .when(place == last, |page| page.track_focus(&self.newest))
                .children(tables);
            pages.push(page);
        }
        let first = self.pages.first();
        let has_more = first.is_some_and(|page| index < page.with_data);
        let has_squares = first.is_some_and(|page| page.with_data > 0);
        // The page of the study takes other numbers when the file changed.
        let fault = self
            .asking
            .fault()
            .filter(|fault| !(**fault == Fault::Changed && self.revision().is_some()));
        let is_stuck = fault.is_some_and(faults::is_passing);
        let more = (has_more || is_stuck).then(|| {
            let label = if self.is_here() {
                words::more_parts(language)
            } else {
                common::try_again(language)
            };
            let button = Button::new("more-parts", label)
                .look(Look::Quiet)
                .busy(common::loading(language), self.asking.is_running())
                .on_press(cx.listener(|numbers, _, window, cx| numbers.more(window, cx)));
            div().mt(L).flex().child(button)
        });
        let fault = fault.map(|fault| {
            let text = faults::fault(language, fault);
            div().mt(M).child(problem(text.in_sight(), cx))
        });
        let waits = (!self.is_here() && self.asking.is_running())
            .then(|| Late::new("numbers-loading", common::loading(language)).in_line());
        let note = |text: SharedString, cx: &App| {
            div()
                .mt(L)
                .max_w(u(PROSE))
                .text_color(theme(cx).text_2)
                .child(said(text))
        };
        let rest = self.rest(language).map(|text| note(text, cx));
        let squares = has_squares.then(|| note(words::squares_note(language).into(), cx));
        div()
            .body()
            .children(waits)
            .children(pages)
            .children(more)
            .children(fault)
            .children(rest)
            .children(squares)
    }
}
