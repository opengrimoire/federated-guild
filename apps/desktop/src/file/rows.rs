//! Which rows of the file count: the rows that the person leaves out, and how many rows the app uses.

use std::collections::BTreeMap;

use gpui::{
    App, Context, Div, Entity, FontWeight, SharedString, Stateful, Text, Window, div, prelude::*,
};
use guild_app::{Answer, FileView};
use guild_data::{ColumnRef, Filter, Keep, Report};

use super::FilePage;
use super::columns::{Columns, has};
use super::findings::{Found, Place, about_table};
use super::joins::{Of, WIDTH, joined};
use crate::assets::Icon;
use crate::format::count;
use crate::parts::button::{Button, Look};
use crate::parts::fold::Fold;
use crate::parts::heading::small;
use crate::parts::options::Choice;
use crate::parts::said::said;
use crate::parts::select::Select;
use crate::parts::space::{L, S, XL, XS, XXL};
use crate::parts::style::TextStyles;
use crate::texts::{file, language};
use crate::theme::{theme, u};

/// The most columns by which a person can leave out rows. The core accepts no more.
const FILTERS: usize = 10;
/// Width of a choice beside its name.
const CHOICE: f32 = 240.0;
/// The least width of the name of a choice. With less room the choice goes below its name.
const NAME: f32 = 200.0;
/// The largest width of the list of counts and of the list of choices, so both end at the same place.
const LIST: f32 = 480.0;

impl FilePage {
    /// Changes the columns by which the person leaves out rows.
    fn change_filters(
        &mut self,
        change: impl FnOnce(&FileView, &mut Vec<Filter>) -> bool + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let choice = move |file: &FileView| {
            let mut filters = file.mapping.filters.clone();
            change(file, &mut filters).then_some(Answer::Filters { filters })
        };
        self.answer_at(&Place::Rows, choice, window, cx);
    }

    fn add_filter(&mut self, column: ColumnRef, window: &mut Window, cx: &mut Context<Self>) {
        let add = move |file: &FileView, filters: &mut Vec<Filter>| {
            // The choice before can give the file other columns.
            let is_new = filters.iter().all(|filter| filter.column != column);
            let can_add = is_new && filters.len() < FILTERS && has(file, &column);
            if can_add {
                filters.push(Filter {
                    column,
                    texts: BTreeMap::new(),
                });
            }
            can_add
        };
        self.change_filters(add, window, cx);
    }

    fn remove_filter(&mut self, column: ColumnRef, window: &mut Window, cx: &mut Context<Self>) {
        let remove = move |_: &FileView, filters: &mut Vec<Filter>| {
            let before = filters.len();
            filters.retain(|filter| filter.column != column);
            filters.len() < before
        };
        self.change_filters(remove, window, cx);
    }
}

/// A choice between the use of some rows and their leaving out.
fn keep(
    id: &'static str,
    name: &'static str,
    value: Keep,
    answer: fn(Keep) -> Answer,
    page: &Entity<FilePage>,
    cx: &App,
) -> Select<Keep> {
    let language = language(cx);
    let choices = vec![
        Choice::new(Keep::Keep, file::keep(language)),
        Choice::new(Keep::LeaveOut, file::leave_out(language)),
    ];
    let page = page.clone();
    Select::new(id, name, choices, Some(value)).on_choose(move |keep: &Keep, window, cx| {
        let keep = *keep;
        page.update(cx, |page, cx| {
            if let Some(file) = page.file() {
                let choice = about_table(file, answer(keep));
                page.answer(choice, window, cx);
            }
        });
    })
}

/// One column by which the person leaves out rows, with what happens to the rows of each of its texts.
fn filter(
    place: usize,
    filter: &Filter,
    found: &Found,
    columns: &Columns,
    page: &FilePage,
    entity: &Entity<FilePage>,
    cx: &App,
) -> Stateful<Div> {
    let name = columns.name(&filter.column);
    let of = Of::Filter(filter.column.clone());
    let texts = joined(&of, name.clone(), found, page, entity, cx);
    // A list that needs no answer is behind a row that opens it, with the way to take the column back. When a finding is about the column, that way is the answer and stays in sight.
    let is_named = found.names_filter(&filter.column);
    if let Some(is_open) = page.folded_list(&of).filter(|_| !is_named) {
        let (opens, removes) = (entity.clone(), entity.clone());
        let column = filter.column.clone();
        let remove = Button::new("remove", file::remove_filter(language(cx), &name))
            .look(Look::Quiet)
            .on_press(move |_, window, cx| {
                let column = column.clone();
                removes.update(cx, |page, cx| page.remove_filter(column, window, cx));
            });
        let detail = div().children(texts).child(div().mt(S).child(remove));
        let fold = Fold::new("filter-fold", name)
            .detail(is_open.then_some(detail))
            .on_press(move |_, _, cx| opens.update(cx, |page, cx| page.fold_list(&of, cx)));
        return div().id(("filter", place)).max_w(u(WIDTH)).child(fold);
    }
    let (page, column) = (entity.clone(), filter.column.clone());
    let remove = Button::icon(
        "remove",
        Icon::Close,
        file::remove_filter(language(cx), &name),
    )
    .on_press(move |_, window, cx| {
        let column = column.clone();
        page.update(cx, |page, cx| page.remove_filter(column, window, cx));
    });
    let top = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(S)
        .min_w_0()
        .max_w(u(WIDTH))
        .child(div().min_w_0().child(small(name)))
        .child(remove);
    div()
        .id(("filter", place))
        .mt(L)
        .child(top)
        .children(texts.map(|texts| texts.mt(S)))
}

/// How many rows the file has, and why the app does not use some of them.
fn counts(report: &Report, is_waiting: bool, cx: &App) -> Div {
    let language = language(cx);
    let colors = theme(cx);
    let parts = [
        (file::totals(language), report.totals),
        (file::equal(language), report.equal),
        (file::without_date(language), report.without_date),
        (file::filtered(language), report.filtered),
        (file::other_categories(language), report.other_categories),
        (file::other_periods(language), report.other_periods),
    ];
    let parts = parts.into_iter().filter(|(_, rows)| *rows > 0);
    let all = [(file::rows_in_file(language), report.rows)].into_iter();
    let lines = all.chain(parts).map(|line| (line, false));
    // While answers are missing, the core uses no row. A zero would look like a fault of the file.
    let used =
        (report.used > 0 || !is_waiting).then(|| ((file::used(language), report.used), true));
    let lines = lines.chain(used);
    let lines = lines.map(|((name, rows), is_result)| {
        let rows = SharedString::from(count(rows));
        div()
            .id(name)
            .flex()
            .justify_between()
            .gap(XXL)
            .map(|line| {
                if is_result {
                    line.font_weight(FontWeight::SEMIBOLD)
                } else {
                    line.text_color(colors.text_2)
                }
            })
            .child(div().min_w_0().child(said(name)))
            .child(
                div()
                    .flex_none()
                    .numbers()
                    .when(!is_result, |rows| rows.text_color(colors.text))
                    .child(Text::new("rows".into(), rows)),
            )
    });
    div()
        .body()
        .max_w(u(LIST))
        .flex()
        .flex_col()
        .gap(XS)
        .children(lines)
}

/// The part of the page about the rows of the file.
pub fn rows(
    file: &FileView,
    found: &Found,
    columns: &Columns,
    page: &FilePage,
    entity: &Entity<FilePage>,
    cx: &App,
) -> Stateful<Div> {
    let language = language(cx);
    let mapping = &file.mapping;
    let filters = mapping.filters.iter().enumerate();
    let filters =
        filters.map(|(place, known)| filter(place, known, found, columns, page, entity, cx));
    let totals = mapping.totals.map(|value| {
        let answer = |keep| Answer::Totals { keep };
        let name = file::chosen_totals(language);
        let choice = keep("totals", name, value, answer, entity, cx);
        (name, choice.without_label().into_any_element())
    });
    let equal = mapping.equal_rows.map(|value| {
        let answer = |keep| Answer::EqualRows { keep };
        let name = file::chosen_equal(language);
        let choice = keep("equal", name, value, answer, entity, cx);
        (name, choice.without_label().into_any_element())
    });
    let used: Vec<&ColumnRef> = mapping.filters.iter().map(|known| &known.column).collect();
    let free = columns.others(&used);
    let more = (used.len() < FILTERS && !free.is_empty()).then(|| {
        let page = entity.clone();
        let name = file::filter(language);
        let choice = Select::new("filter", name, free, None)
            .without_label()
            .empty(file::choose(language))
            .on_choose(move |column: &ColumnRef, window, cx| {
                let column = column.clone();
                page.update(cx, |page, cx| page.add_filter(column, window, cx));
            });
        (name, choice.into_any_element())
    });
    let colors = theme(cx);
    // One line for each choice: its name, and the choice at the right. With less room the choice goes below.
    let choices = totals.into_iter().chain(equal).chain(more);
    let choices = choices.map(|(name, control)| {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_x(L)
            .gap_y(XS)
            .py(S)
            .border_b_1()
            .border_color(colors.rule)
            // The choice says this name to a screen reader.
            .child(div().flex_1().min_w(u(NAME)).child(name))
            .child(div().flex_none().w(u(CHOICE)).max_w_full().child(control))
    });
    let choices: Vec<Div> = choices.collect();
    let choices = (!choices.is_empty()).then(|| div().mt(XL).max_w(u(LIST)).children(choices));
    // The step starts with what the app does with the rows, then what it found, then what the person can change.
    page.group("rows", file::rows(language), &Place::Rows)
        .child(counts(&file.report, found.open() > 0, cx))
        .children(
            found
                .show(&Place::Rows, page, entity, cx)
                .map(|found| found.mt(XL)),
        )
        .children(choices)
        .children(filters)
}
