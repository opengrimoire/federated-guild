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
use crate::parts::button::Button;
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
/// Usual width of a choice, and its largest width.
const CHOICE: (f32, f32) = (240.0, 288.0);
/// The largest width of the list of counts.
const COUNTS: f32 = 320.0;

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
        .mt(XL)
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
        .max_w(u(COUNTS))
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
        keep(
            "totals",
            file::chosen_totals(language),
            value,
            answer,
            entity,
            cx,
        )
        .into_any_element()
    });
    let equal = mapping.equal_rows.map(|value| {
        let answer = |keep| Answer::EqualRows { keep };
        keep(
            "equal",
            file::chosen_equal(language),
            value,
            answer,
            entity,
            cx,
        )
        .into_any_element()
    });
    let used: Vec<&ColumnRef> = mapping.filters.iter().map(|known| &known.column).collect();
    let free = columns.others(&used);
    let more = (used.len() < FILTERS && !free.is_empty()).then(|| {
        let page = entity.clone();
        Select::new("filter", file::filter(language), free, None)
            .empty(file::choose(language))
            .on_choose(move |column: &ColumnRef, window, cx| {
                let column = column.clone();
                page.update(cx, |page, cx| page.add_filter(column, window, cx));
            })
            .into_any_element()
    });
    let choices = totals.into_iter().chain(equal).chain(more).map(|control| {
        div()
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .flex_basis(u(CHOICE.0))
            .max_w(u(CHOICE.1))
            .min_w_0()
            .child(control)
    });
    let choices: Vec<Div> = choices.collect();
    let choices = (!choices.is_empty()).then(|| {
        div()
            .mt(L)
            .flex()
            .flex_wrap()
            .items_start()
            .gap(L)
            .children(choices)
    });
    page.part("rows", file::rows(language), &Place::Rows, cx)
        .children(found.show(&Place::Rows, page, entity, cx))
        .children(filters)
        .children(choices)
        .child(counts(&file.report, found.open() > 0, cx).mt(XL))
}
