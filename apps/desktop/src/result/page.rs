//! The result of a study: one table with the numbers of every part, and the chart of the chosen one.

use std::mem;
use std::rc::Rc;

use gpui::{
    App, Bounds, Context, Div, Entity, FocusHandle, FontWeight, IntoElement, Pixels, Render,
    SharedString, Text, Window, canvas, div, prelude::*,
};
use guild_app::{Most, ProposalId, ResultPage, ResultPart};
use guild_study::Study;

use super::chart::Chart;
use super::mark::{Series, mark};
use super::save::{Contents, SaveTable};
use super::scale::Axis;
use super::view::{PartView, part_name, table};
use crate::app::keys::{ScrollBy, Step};
use crate::assets::Icon;
use crate::format::list;
use crate::parts::button::{Button, Look};
use crate::parts::doing::Doing;
use crate::parts::focus::reveal;
use crate::parts::fold::Fold;
use crate::parts::heading::small;
use crate::parts::help::help;
use crate::parts::icon::icon;
use crate::parts::late::Late;
use crate::parts::options::after;
use crate::parts::page::Layout;
use crate::parts::problem::problem;
use crate::parts::row::{Row, in_line};
use crate::parts::said::said;
use crate::parts::segmented::Segmented;
use crate::parts::space::{L, M, S, XL, XS, XXL, line, stack};
use crate::parts::style::{PROSE, TextStyles, on_first_line};
use crate::parts::table::Table;
use crate::texts::{Language, common, faults, language, result as words, study as study_words};
use crate::theme::{theme, u};

/// Least width of a name in the list of hidden parts. A wide window gets more than one column.
const NAME: f32 = 224.0;
/// Most hidden parts that the table names. More of them stay behind one line.
const FEW_HIDDEN: usize = 4;
/// Least width of a column with an average.
const AVERAGE: f32 = 80.0;
/// Least width of the columns whose names are longer.
const LONG: f32 = 104.0;
/// Width of one digit of a number.
const DIGIT: f32 = 8.0;
/// Width of the choice between the chart and the table.
const SHAPES: f32 = 200.0;
/// Largest width of the columns with numbers. Longer numbers go below the name of their part.
const NUMBERS: f32 = 480.0;

/// One part, ready for the screen in one language.
struct Shown {
    view: PartView,
    axis: Rc<Axis>,
    has_own: bool,
}

/// How the page shows the numbers of the chosen part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Shape {
    #[default]
    Chart,
    Table,
}

/// The widths of the columns with numbers. They are the same in every line, so the numbers stand below each other.
#[derive(Clone, Copy)]
struct Columns {
    average: f32,
    difference: f32,
    organizations: f32,
    /// Whether any part has a number of the person. Without one, two columns would be empty.
    has_own: bool,
}

impl Columns {
    /// The columns for these parts, if the window has room for them.
    fn of(parts: &[(usize, &Shown)], layout: Layout) -> Option<Self> {
        let widest = |least: f32, texts: &mut dyn Iterator<Item = &SharedString>| {
            texts.fold(least, |widest, text| {
                #[expect(clippy::cast_precision_loss, reason = "a number has few digits")]
                let width = text.chars().count() as f32 * DIGIT;
                widest.max(width)
            })
        };
        let totals = || {
            parts
                .iter()
                .filter_map(|(_, part)| part.view.totals.as_ref())
        };
        let own = || totals().filter_map(|totals| totals.own.as_ref());
        let averages = totals().map(|totals| &totals.group);
        let organizations = parts.iter().filter_map(|(_, part)| {
            let organizations = part.view.organizations.as_ref()?;
            Some(&organizations.count)
        });
        let columns = Self {
            average: widest(AVERAGE, &mut averages.chain(own().map(|own| &own.average))),
            difference: widest(LONG, &mut own().map(|own| &own.difference)),
            organizations: widest(LONG, &mut { organizations }),
            has_own: own().next().is_some(),
        };
        let numbers = columns.average * 2.0 + columns.difference + columns.organizations;
        (layout != Layout::Narrow && numbers <= NUMBERS).then_some(columns)
    }
}

/// The result of one study.
pub struct ResultView {
    study: ProposalId,
    content: Study,
    pages: Vec<ResultPage>,
    /// The parts of the pages in one language, so a new frame does not write every number again.
    shown: Option<(Language, Vec<Option<Shown>>)>,
    asking: Doing,
    save: Entity<SaveTable>,
    /// The part below the table, by its position.
    chosen: usize,
    shape: Shape,
    /// The focus of the line of each part.
    rows: Vec<FocusHandle>,
    /// The person chose a part, and its numbers have to become visible.
    is_arriving: bool,
    /// Whether the page names the hidden parts.
    is_hidden_open: bool,
}

impl ResultView {
    pub fn new(
        study: ProposalId,
        content: Study,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let contents = Contents::Result(content.row);
        let title = content.title.clone();
        let save = cx.new(|_| SaveTable::new(study, title, contents));
        let mut result = Self {
            study,
            content,
            pages: Vec::new(),
            shown: None,
            asking: Doing::default(),
            save,
            chosen: 0,
            shape: Shape::default(),
            rows: Vec::new(),
            is_arriving: false,
            is_hidden_open: false,
        };
        result.ask(false, window, cx);
        result
    }

    /// The button that saves the complete result, when the result is here.
    pub fn save(&self) -> Option<Entity<SaveTable>> {
        (!self.pages.is_empty()).then(|| self.save.clone())
    }

    /// Shows the table of the chosen part, for a scene.
    #[cfg(any(test, feature = "scenes"))]
    pub fn show_table(&mut self, cx: &mut Context<Self>) {
        if self.shape != Shape::Table {
            self.shape = Shape::Table;
            cx.notify();
        }
    }

    /// Asks for the next parts.
    fn ask(&mut self, is_wanted: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (study, page) = (self.study, self.pages.len());
        self.asking.starts(
            |result: &mut Self| &mut result.asking,
            move |core| async move { core.result(&study, page).await },
            move |result, page, window, cx| {
                let first = result.rows.len();
                let stops = page.parts.iter().map(|_| cx.focus_handle().tab_stop(true));
                result.rows.extend(stops);
                result.pages.push(page);
                result.shown = None;
                // The keyboard goes on from the first new part.
                if let Some(row) = result.rows.get(first).filter(|_| is_wanted) {
                    result.chosen = first;
                    window.focus(row, cx);
                    reveal(cx);
                }
            },
            window,
            cx,
        );
    }

    /// The axis of a part. The parts with the same number share it, and a part with an own number has another one than the parts without.
    fn range(&self, part: &ResultPart) -> Most {
        let ranges = self.pages.first().map(|page| page.ranges.as_slice());
        let range = ranges
            .unwrap_or_default()
            .iter()
            .find(|range| range.field == part.part.field && range.has_own == has_own(part));
        range.map_or(
            Most {
                low: 0.0,
                high: 1.0,
            },
            |range| Most {
                low: range.low,
                high: range.high,
            },
        )
    }

    fn parts(&self) -> impl Iterator<Item = &ResultPart> {
        self.pages.iter().flat_map(|page| &page.parts)
    }

    fn has_more(&self) -> bool {
        let first = self.pages.first();
        first.is_some_and(|first| self.parts().count() < first.total)
    }

    /// Prepares the parts for a language.
    fn prepare(&mut self, language: Language) {
        if self.shown.as_ref().is_some_and(|(of, _)| *of == language) {
            return;
        }
        let shown = self.parts().map(|part| {
            Some(Shown {
                view: PartView::new(language, part, &self.content)?,
                axis: Rc::new(Axis::new(self.range(part))),
                has_own: has_own(part),
            })
        });
        self.shown = Some((language, shown.collect()));
    }

    /// The parts in the order of the table, with their positions. The ones with numbers of the person come first.
    fn in_order(&self) -> Vec<(usize, &Shown)> {
        let shown = self.shown.as_ref().map(|(_, shown)| shown.as_slice());
        let shown = shown.unwrap_or_default().iter().enumerate();
        let mut parts: Vec<_> = shown
            .filter_map(|(index, part)| Some((index, part.as_ref()?)))
            .collect();
        parts.sort_by_key(|(_, part)| !part.has_own);
        parts
    }

    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        self.chosen = index;
        cx.notify();
    }

    /// The arrow keys go from one part to the next one and choose it.
    fn step(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        let order: Vec<usize> = self
            .in_order()
            .into_iter()
            .map(|(index, _)| index)
            .collect();
        let now = order
            .iter()
            .position(|index| self.rows[*index].is_focused(window));
        if let Some(next) = after(step, now, order.len()) {
            let index = order[next];
            window.focus(&self.rows[index], cx);
            reveal(cx);
            self.choose(index, cx);
        }
    }

    /// The table with one line for each part.
    fn list(
        &self,
        parts: &[(usize, &Shown)],
        chosen: usize,
        language: Language,
        layout: Layout,
        cx: &Context<Self>,
    ) -> Div {
        let columns = Columns::of(parts, layout);
        let row = |(index, part): &(usize, &Shown)| {
            let (index, view) = (*index, &part.view);
            let row = Row::new(("result-part", index), view.spoken(language))
                .chosen(index == chosen)
                .focus(&self.rows[index])
                .on_press(cx.listener(move |result, _, _, cx| {
                    result.is_arriving = true;
                    result.choose(index, cx);
                }));
            match columns {
                Some(columns) => row.child(in_columns(view, columns, cx)),
                None => row.child(in_one_column(view, language, cx)),
            }
        };
        let own = parts.partition_point(|(_, part)| part.has_own);
        let (own, others) = parts.split_at(own);
        let heading = (!own.is_empty() && !others.is_empty())
            .then(|| div().mt(L).mb(XS).child(small(words::others(language))));
        stack(XS)
            .children(columns.map(|columns| heads(columns, language, cx)))
            .child(in_line(stack(XS).children(own.iter().map(row))))
            .children(heading)
            .child(in_line(stack(XS).children(others.iter().map(row))))
            .on_action(
                cx.listener(|result, action: &ScrollBy, window, cx| match action.0 {
                    step @ (Step::Up | Step::Down) => result.step(step, window, cx),
                    _ => cx.propagate(),
                }),
            )
    }

    /// The parts without any visible number: few of them as lines of the table, and many behind one line.
    fn hidden(&self, language: Language, cx: &Context<Self>) -> Option<Div> {
        let hidden = &self.pages.first()?.hidden;
        if hidden.is_empty() {
            return None;
        }
        let names = hidden
            .iter()
            .enumerate()
            .map(|(index, part)| (index, SharedString::from(part_name(part, &self.content))));
        if hidden.len() <= FEW_HIDDEN {
            let rows = names.map(|(index, name)| {
                div()
                    .id(("hidden", index))
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .justify_between()
                    .gap_x(L)
                    .py(S)
                    .child(div().min_w_0().child(said(name)))
                    .child(quiet(words::too_few(language), cx))
            });
            return Some(div().mt(XS).children(rows));
        }
        let names = self.is_hidden_open.then(|| {
            let names = names.map(|(index, name)| {
                div()
                    .flex_grow(1.0)
                    .flex_basis(u(NAME))
                    .min_w_0()
                    .child(Text::new(("hidden", index).into(), name))
            });
            div()
                .flex()
                .flex_wrap()
                .gap_x(XXL)
                .gap_y(XS)
                .children(names)
        });
        let fold = Fold::new("hidden", words::hidden_parts(language, hidden.len()))
            .detail(names)
            .on_press(cx.listener(|result, _, _, cx| {
                result.is_hidden_open = !result.is_hidden_open;
                cx.notify();
            }));
        Some(div().mt(S).child(fold))
    }

    /// The numbers of the chosen part in each period.
    fn part(
        &self,
        index: usize,
        shown: &Shown,
        is_arriving: bool,
        language: Language,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let part = self.parts().nth(index)?;
        let view = &shown.view;
        let shapes = [
            (Shape::Chart, words::chart(language)),
            (Shape::Table, words::table(language)),
        ];
        let shapes = shapes.map(|(shape, name)| (shape, name.into())).to_vec();
        let result = cx.weak_entity();
        let shape = Segmented::new("shape", words::shape(language), shapes, self.shape)
            .without_label()
            .on_choose(move |shape, _, cx| {
                // The page can be closed.
                let _ = result.update(cx, |result, cx| {
                    result.shape = *shape;
                    cx.notify();
                });
            });
        let head = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_x(L)
            .gap_y(S)
            .child(div().min_w_0().child(small(view.name.clone())))
            .child(div().flex_none().w(u(SHAPES)).child(shape));
        let totals = view.totals.as_ref();
        let over = totals.map(|totals| div().max_w(u(PROSE)).child(said(totals.over.clone())));
        let is_far = totals
            .and_then(|totals| totals.own.as_ref())
            .is_some_and(|own| own.is_far);
        let far = is_far.then(|| {
            div()
                .max_w(u(PROSE))
                .child(problem(words::far(language), cx))
        });
        let numbers = match self.shape {
            Shape::Chart => stack(XS)
                .child(quiet(view.unit.clone(), cx))
                .child(Chart::new(view, shown.axis.clone())),
            Shape::Table => {
                let (heads, rows) = table(language, part, view.decimals);
                let table = Table::new("numbers", view.name.clone(), heads, rows);
                div().child(table.unit(view.unit.clone()).below_its_name())
            }
        };
        let hidden = (!view.hidden.is_empty()).then(|| {
            let periods = list(language, &view.hidden);
            quiet(words::too_few_in(language, periods), cx)
        });
        let place = canvas(
            move |place: Bounds<Pixels>, window, _| {
                if is_arriving {
                    window.request_autoscroll(place);
                }
            },
            |_, (), _, _| (),
        );
        let part = stack(M)
            .id(("part", index))
            .debug_selector(|| "chosen-part".to_owned())
            .relative()
            .child(place.absolute().inset_0())
            .min_w_0()
            .mt(XL)
            .pt(XL)
            .border_t_1()
            .border_color(theme(cx).rule)
            .child(head)
            .children(over)
            .children(far)
            .child(legend(part, view, language, cx))
            .child(numbers)
            .children(hidden);
        Some(part)
    }
}

fn has_own(part: &ResultPart) -> bool {
    part.lines.iter().any(|line| line.own.is_some())
}

/// A text that says more about another one.
fn quiet(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .min_w_0()
        .note()
        .text_color(theme(cx).text_2)
        .child(said(text))
}

/// A number at the end of its column.
fn cell(width: f32) -> Div {
    div().flex_none().w(u(width)).text_right().numbers()
}

/// The names of the columns. A screen reader hears them in each line.
fn heads(columns: Columns, language: Language, cx: &App) -> Div {
    let head = |width: f32, of: Option<Series>, name: &'static str| {
        line(XS)
            .flex_none()
            .w(u(width))
            .justify_end()
            .children(of.map(|of| mark(of, cx)))
            .child(name)
    };
    let Columns {
        average,
        difference,
        organizations,
        has_own,
    } = columns;
    let own = has_own.then(|| head(average, Some(Series::Own), words::you(language)));
    let difference = has_own.then(|| head(difference, None, words::difference(language)));
    line(M)
        .justify_end()
        .note()
        .text_color(theme(cx).text_2)
        .children(own)
        .child(head(
            average,
            Some(Series::Group),
            words::column_group(language),
        ))
        .children(difference)
        .child(head(
            organizations,
            None,
            words::column_organizations(language),
        ))
}

/// The name of a part, what its numbers count, and what the person must know about it.
fn name_and_unit(view: &PartView, cx: &App) -> Div {
    let note = |text: SharedString| div().note().text_color(theme(cx).text_2).child(text);
    let remark = view.remark.clone().map(|remark| {
        // The numbers are there, so the person has something to check.
        let sign = view.totals.is_some().then(|| {
            let sign = icon(Icon::Warning).text_color(theme(cx).problem);
            on_first_line(sign)
        });
        line(XS).items_start().children(sign).child(note(remark))
    });
    div()
        .min_w_0()
        .child(view.name.clone())
        .child(note(view.unit.clone()))
        .children(remark)
}

/// The averages of a part below the names of the columns.
fn in_columns(view: &PartView, columns: Columns, cx: &App) -> Div {
    let totals = view.totals.as_ref();
    let own = totals.and_then(|totals| totals.own.as_ref());
    let average = columns.has_own.then(|| {
        cell(columns.average)
            .font_weight(FontWeight::SEMIBOLD)
            .children(own.map(|own| own.average.clone()))
    });
    let difference = columns.has_own.then(|| {
        let share = own.and_then(|own| own.share.clone());
        let share = share.map(|share| div().note().text_color(theme(cx).text_2).child(share));
        cell(columns.difference)
            .children(own.map(|own| own.difference.clone()))
            .children(share)
    });
    let organizations = view.organizations.as_ref();
    line(M)
        .items_start()
        .child(name_and_unit(view, cx).flex_1())
        .children(average)
        .child(cell(columns.average).children(totals.map(|totals| totals.group.clone())))
        .children(difference)
        .child(
            cell(columns.organizations)
                .children(organizations.map(|organizations| organizations.count.clone())),
        )
}

/// The averages of a part below its name, for a narrow window.
fn in_one_column(view: &PartView, language: Language, cx: &App) -> Div {
    let colors = theme(cx);
    let number = |of: Option<Series>, name: SharedString, value: SharedString| {
        line(XS)
            .children(of.map(|of| mark(of, cx)))
            .child(name)
            .child(div().numbers().text_color(colors.text).child(value))
    };
    let totals = view.totals.as_ref();
    let own = totals.and_then(|totals| totals.own.as_ref());
    let average = own.map(|own| {
        let you = words::you(language).into();
        number(Some(Series::Own), you, own.average.clone()).font_weight(FontWeight::SEMIBOLD)
    });
    let group = totals.map(|totals| {
        let group = words::column_group(language).into();
        number(Some(Series::Group), group, totals.group.clone())
    });
    let difference = own.map(|own| {
        let value = match &own.share {
            Some(share) => format!("{}, {share}", own.difference).into(),
            None => own.difference.clone(),
        };
        number(None, words::difference(language).into(), value)
    });
    let organizations = view.organizations.as_ref();
    let numbers = div()
        .flex()
        .flex_wrap()
        .gap_x(M)
        .gap_y(XS)
        .note()
        .text_color(colors.text_2)
        .children(average)
        .children(group)
        .children(difference)
        .children(organizations.map(|organizations| organizations.whole.clone()));
    stack(XS).child(name_and_unit(view, cx)).child(numbers)
}

/// What each mark of the chart means, with the explanation of the band.
fn legend(part: &ResultPart, view: &PartView, language: Language, cx: &App) -> Div {
    let item = |of: Series, name: SharedString| {
        line(XS)
            .min_w_0()
            .child(mark(of, cx))
            .child(quiet(name, cx))
    };
    let mut groups = part.lines.iter().filter_map(|line| line.group);
    let band = groups.any(|group| group.most.is_some()).then(|| {
        item(Series::Most, words::most(language).into())
            .child(help("most", words::most_note(language)))
    });
    let own = has_own(part).then(|| item(Series::Own, words::you(language).into()));
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(L)
        .gap_y(XS)
        .children(own)
        .child(item(Series::Group, view.group_name.clone()))
        .children(band)
}

impl Render for ResultView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let layout = Layout::in_window(window);
        self.prepare(language);
        let is_arriving = mem::take(&mut self.is_arriving);
        let is_here = !self.pages.is_empty();
        let has_more = self.has_more();
        let no_own = (is_here && !self.parts().any(has_own)).then(|| {
            div()
                .mb(M)
                .max_w(u(PROSE))
                .child(said(words::no_own(language)))
        });
        let parts = self.in_order();
        // A part that the study does not have is not in the table.
        let chosen = parts
            .iter()
            .find(|(index, _)| *index == self.chosen)
            .or(parts.first())
            .copied();
        let list = chosen.map(|(chosen, _)| self.list(&parts, chosen, language, layout, cx));
        let part =
            chosen.and_then(|(index, shown)| self.part(index, shown, is_arriving, language, cx));
        let fault = self.asking.fault();
        let is_stuck = fault.is_some_and(faults::is_passing);
        let more = (has_more || is_stuck).then(|| {
            let label = if is_here {
                study_words::more_parts(language)
            } else {
                common::try_again(language)
            };
            let button = Button::new("more-results", label)
                .look(Look::Quiet)
                .busy(common::loading(language), self.asking.is_running())
                .on_press(cx.listener(|result, _, window, cx| result.ask(true, window, cx)));
            div().mt(M).flex().child(button)
        });
        let fault = fault.map(|fault| {
            let text = faults::fault(language, fault);
            div().mt(M).child(problem(text.in_sight(), cx))
        });
        let waits = (!is_here && self.asking.is_running())
            .then(|| Late::new("result-loading", common::loading(language)).in_line());
        div()
            .body()
            .children(waits)
            .children(no_own)
            .children(list)
            .children(self.hidden(language, cx))
            .children(more)
            .children(fault)
            .children(part)
    }
}
