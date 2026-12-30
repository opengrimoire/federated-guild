//! The own numbers of a study, exactly as they leave this computer, with one table for each part.

use gpui::{
    App, Context, Div, EventEmitter, FocusHandle, IntoElement, Render, Role, SharedString, Window,
    div, prelude::*,
};
use guild_app::{Fault, NumbersLine, NumbersPage, NumbersPart, ProposalId, SumView, ValuesView};
use guild_study::Study;

use crate::format::{average_decimals, count, number, period};
use crate::parts::button::{Button, Look};
use crate::parts::detail::paragraphs;
use crate::parts::doing::Doing;
use crate::parts::late::Late;
use crate::parts::page::Layout;
use crate::parts::problem::problem;
use crate::parts::row::{BETWEEN, Row, in_line};
use crate::parts::said::said;
use crate::parts::space::{L, M, S, XL, XS, stack};
use crate::parts::style::{PROSE, TextStyles};
use crate::parts::table::{Cell, Table};
use crate::texts::{Language, common, faults, history, language, study as words};
use crate::theme::{theme, u};
use crate::work::Work;

/// The width of the list of the parts beside the table.
const NAMES: f32 = 220.0;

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
    /// The place among the parts with data of the one whose table is in sight.
    chosen: usize,
    /// The table in sight, which gets the focus of the button that brought more parts.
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
            chosen: 0,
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

    /// How many parts the study has, and how many numbers leave at most. Both come with the parts of the tables, so they are about the same file.
    pub fn sizes(&self) -> Option<(usize, usize)> {
        let page = self.pages.first()?;
        Some((page.total, page.numbers))
    }

    /// The problem that keeps the numbers away, while none is here.
    pub fn fault(&self) -> Option<&Fault> {
        self.asking.fault().filter(|_| !self.is_here())
    }

    /// The parts that are here, in the order of the list.
    fn parts(&self) -> impl Iterator<Item = &NumbersPart> {
        self.pages.iter().flat_map(|page| &page.parts)
    }

    /// The numbers that the tables of the parts here show, with the ones that only say whether there is data, and the zeros that leave for a period without data.
    #[cfg(test)]
    pub fn in_tables(&self, language: Language) -> usize {
        let with_data = self.parts().filter(|part| part.has_data);
        let tables = with_data.filter_map(|part| table(0, part, &self.content, language));
        let own: usize = tables.map(|table| table.own_cells()).sum();
        let lines = || self.parts().flat_map(|part| &part.lines);
        let zeros = lines().filter_map(|line| line.values);
        let zeros = zeros.filter(|values| !values.has_data);
        own + lines().map(NumbersLine::flags).sum::<usize>()
            + zeros.map(|values| values.own()).sum::<usize>()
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
                    let before = numbers.parts().filter(|part| part.has_data).count();
                    let has_new = page.parts.iter().any(|part| part.has_data);
                    numbers.pages.push(page);
                    if is_wanted {
                        // The first new part shows its table, so the press has an answer in sight.
                        if has_new {
                            numbers.chosen = before;
                        }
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
    fn rest(&self, language: Language) -> Vec<SharedString> {
        let Some(page) = self.pages.first() else {
            return Vec::new();
        };
        if page.with_data == 0 {
            return match self.source {
                Source::File(_) => vec![
                    words::no_parts(language).into(),
                    words::no_numbers(language).into(),
                ],
                Source::Record => vec![history::no_parts(language).into()],
            };
        }
        let others = page.total.saturating_sub(page.with_data);
        let others = (others > 0).then(|| words::other_parts(language, others).into());
        others.into_iter().collect()
    }
}

/// One part as a table. Every number in it is of this organization.
fn table(index: usize, part: &NumbersPart, study: &Study, language: Language) -> Option<Table> {
    let field = study.field(&part.part.field)?;
    let decimals = usize::from(field.decimals);
    let has_rows = has_values(part, |values| values.all_rows.is_some());
    let has_averages = has_values(part, |values| values.by_organization.is_some());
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
    let table = Table::new(("part", index), name(part, study)?, heads, rows);
    // Without a sum, no number of the table has the unit of the field.
    Some(if has_rows || has_averages {
        table.unit(field.unit.clone())
    } else {
        table
    })
}

/// Says whether a line of the part has numbers of this kind from data of the person.
fn has_values(part: &NumbersPart, kind: impl Fn(&ValuesView) -> bool) -> bool {
    let mut values = part.lines.iter().filter_map(|line| line.values.as_ref());
    values.any(|values| values.has_data && kind(values))
}

/// The name of a part: its categories and its measure.
fn name(part: &NumbersPart, study: &Study) -> Option<SharedString> {
    let field = study.field(&part.part.field)?;
    let mut name = part.part.categories.clone();
    name.push(field.label.clone());
    Some(name.join(", ").into())
}

impl Render for Numbers {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let colors = theme(cx);
        let shown = self.parts().filter(|part| part.has_data).count();
        let chosen = self.chosen.min(shown.saturating_sub(1));
        let mut names = Vec::new();
        let mut place = 0;
        for (index, part) in self.parts().enumerate() {
            let Some(name) = name(part, &self.content) else {
                continue;
            };
            if part.has_data {
                let at = place;
                place += 1;
                let line = Row::new(("part-name", index), name.clone())
                    .chosen(at == chosen)
                    .on_press(cx.listener(move |numbers, _, _, cx| {
                        numbers.chosen = at;
                        cx.notify();
                    }))
                    .child(name);
                names.push(line.into_any_element());
            } else {
                // Its only numbers say that the organization has no data in it.
                let note = div()
                    .note()
                    .text_color(colors.text_2)
                    .child(said(words::no_data(language)));
                let line = div()
                    .id(("part-name", index))
                    .p(S)
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .text_color(colors.text_2)
                    .child(said(name))
                    .child(note);
                names.push(line.into_any_element());
            }
        }
        let part = self.parts().filter(|part| part.has_data).nth(chosen);
        let table = part.and_then(|part| table(chosen, part, &self.content, language));
        let is_wide = Layout::in_window(window).has_side_panel();
        let list = (!names.is_empty()).then(|| {
            let list = div()
                .id("part-names")
                .role(Role::Group)
                .aria_label(words::parts_list(language))
                .flex()
                .flex_col()
                .gap(BETWEEN)
                .children(names);
            in_line(list).when(is_wide, |list| list.flex_none().w(u(NAMES)))
        });
        let table = div()
            .id("part-shown")
            .track_focus(&self.newest)
            .flex_1()
            .min_w_0()
            .children(table);
        let parts = list.map(|list| {
            div()
                .mt(M)
                .flex()
                .when(!is_wide, gpui::Styled::flex_col)
                .gap(XL)
                .child(list)
                .child(table)
        });
        let first = self.pages.first();
        let has_more = first.is_some_and(|page| shown < page.with_data);
        let has_squares = self.parts().any(|part| {
            has_values(part, |values| {
                values.all_rows.is_some() || values.by_organization.is_some()
            })
        });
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
            div().mt(M).child(problem(text, cx))
        });
        let waits = (!self.is_here() && self.asking.is_running())
            .then(|| Late::new("numbers-loading", common::loading(language)).in_line());
        let note = |text: Div, cx: &App| text.mt(L).max_w(u(PROSE)).text_color(theme(cx).text_2);
        let rest = self.rest(language);
        let rest =
            (!rest.is_empty()).then(|| note(stack(XS).children(rest.into_iter().map(said)), cx));
        // The whole text about what leaves is for numbers that did not leave yet.
        let most = self
            .revision()
            .map(|_| note(paragraphs(&words::most(language)), cx));
        let squares =
            has_squares.then(|| note(div().child(said(words::squares_note(language))), cx));
        div()
            .body()
            .children(waits)
            .children(parts)
            .children(more)
            .children(fault)
            .children(rest)
            .children(most)
            .children(squares)
    }
}
