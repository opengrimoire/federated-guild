//! The chart of one part of a result: the average of the group with its band, and the numbers of the person. The pointer and the arrow keys read one period.

use std::rc::Rc;

use gpui::accesskit::ActionData;
use gpui::{
    AccessibleAction, App, Bounds, ElementId, Entity, FontWeight, IntoElement, MouseMoveEvent,
    PathBuilder, Pixels, Point, RenderOnce, Role, SharedString, TextAlign, Window, canvas, div,
    fill, point, prelude::*, px, relative, size,
};

use super::mark::{Series, mark, paint_point};
use super::scale::{Axis, across, after, nearest, runs, texts_that_fit};
use super::view::{Column, PartView};
use crate::app::keys::{ScrollBy, Step};
use crate::format::number;
use crate::parts::focus::{own_focus, place_of};
use crate::parts::space::{M, S, Space, XS};
use crate::parts::style::{NOTE, TextStyles, same_width_digits, shape};
use crate::parts::tooltip::tooltip_card;
use crate::texts::{Language, language, result as words};
use crate::theme::{Theme, t, theme, u};

const HEIGHT: f32 = 176.0;
/// Space around the lines for the marks.
const EDGE_X: f32 = 16.0;
const EDGE_Y: f32 = 8.0;
/// Space between two texts, and between a period and its reading.
const BETWEEN: Space = M;
/// Half of the width of the band of a period without neighbors.
const ALONE: f32 = 8.0;
/// Least width of the numbers of the axis, so the charts of a page line up when they can.
const NUMBERS: f32 = 32.0;
/// Height of the texts below the chart, and of one line of them.
const BELOW: f32 = 24.0;
const NOTE_LINE: f32 = 16.0;
/// Width of the line of a series.
const LINE: f32 = 2.0;
/// How much larger the marks of the period are that the person reads.
const LARGE: f32 = 1.35;

/// Which period the person reads.
#[derive(Default)]
struct Reading {
    /// The period below the pointer.
    pointed: Option<usize>,
    /// Where the keyboard is. Without it, the keyboard is at the newest period.
    chosen: Option<usize>,
    /// Where the chart was in the last frame.
    plot: Bounds<Pixels>,
}

/// One chart.
#[derive(IntoElement)]
pub struct Chart {
    name: SharedString,
    group_name: SharedString,
    axis: Rc<Axis>,
    columns: Rc<[Column]>,
    decimals: usize,
}

impl Chart {
    /// All charts with the same number have the same axis, so a person can compare them.
    pub fn new(view: &PartView, axis: Rc<Axis>) -> Self {
        Self {
            name: view.name.clone(),
            group_name: view.group_name.clone(),
            axis,
            columns: view.columns.clone(),
            decimals: view.decimals,
        }
    }

    /// Everything that the chart knows about one period.
    fn spoken(&self, column: &Column, language: Language) -> String {
        let show = |value| number(value, self.decimals);
        let own = match column.own {
            Some(own) => format!("{}: {}", words::you(language), show(own)),
            None => words::no_own_here(language).to_owned(),
        };
        let group = column
            .group
            .map(|group| format!("{}: {}", self.group_name, show(group)));
        let most = column.most.map(|most| {
            let range = words::range(language, show(most.low), show(most.high));
            format!("{}: {range}", words::most(language))
        });
        let parts = [Some(column.name.to_string()), Some(own), group, most];
        let parts = parts.into_iter().flatten();
        let parts: Vec<_> = parts.chain([column.note.to_string()]).collect();
        parts.join(". ")
    }

    /// The numbers of the axis, each beside its line.
    fn numbers(&self, colors: &Theme, window: &Window) -> impl IntoElement + use<> {
        let mut style = window.text_style();
        style.font_features = same_width_digits();
        style.font_size = t(NOTE).into();
        let mut widest = u(NUMBERS).to_pixels(window.rem_size());
        let mut texts = Vec::new();
        for tick in &self.axis.ticks {
            let text = SharedString::from(number(*tick, self.axis.decimals));
            widest = widest.max(shape(&text, &style, window).width.ceil());
            let below = 1.0 - self.axis.height(*tick);
            let top = (HEIGHT - EDGE_Y * 2.0).mul_add(below, EDGE_Y);
            // The text has a box without height at its line, so its middle is there with every size of text.
            texts.push(
                div()
                    .absolute()
                    .right_0()
                    .top(u(top))
                    .h_0()
                    .flex()
                    .items_center()
                    .child(div().flex_none().child(text)),
            );
        }
        div()
            .relative()
            .flex_none()
            .w(widest)
            .h(u(HEIGHT))
            .mr(XS)
            .note()
            .numbers()
            .text_color(colors.text_2)
            .children(texts)
    }

    /// The texts below the chart. The newest period always has one.
    fn periods(&self, colors: &Theme) -> impl IntoElement + use<> {
        let columns = self.columns.clone();
        let texts = canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                let style = window.text_style();
                let texts = columns.iter();
                let texts: Vec<_> = texts
                    .map(|column| shape(&column.short, &style, window))
                    .collect();
                let widest = texts.iter().map(|text| text.width);
                let widest = widest.fold(px(0.0), Pixels::max);
                let rem = window.rem_size();
                let (edge, between) =
                    (u(EDGE_X).to_pixels(rem), u(BETWEEN.pixels()).to_pixels(rem));
                let count = texts.len();
                let room = bounds.size.width - edge * 2.0;
                let distance = room * (across(1, count.max(2)) - across(0, count.max(2)));
                let fit = texts_that_fit(count, distance.into(), (widest + between).into());
                for index in fit {
                    let text = &texts[index];
                    let middle = edge + room * across(index, count);
                    // The last one ends with the chart.
                    let left = (middle - text.width / 2.0).min(bounds.size.width - text.width);
                    let origin = bounds.origin + point(left, px(0.0));
                    let height = t(NOTE_LINE).to_pixels(rem);
                    // Without its letters the period is still in the reading and in the table.
                    let _ = text.paint(origin, height, TextAlign::Left, None, window, cx);
                }
            },
        );
        div()
            .h(u(BELOW))
            .pt(XS)
            .note()
            .numbers()
            .text_color(colors.text_2)
            .child(texts.size_full())
    }

    /// The lines, the bands and the marks.
    fn drawing(
        &self,
        active: Option<usize>,
        reading: Entity<Reading>,
        colors: Theme,
    ) -> impl IntoElement + use<> {
        let (axis, columns) = (self.axis.clone(), self.columns.clone());
        canvas(
            move |bounds, _, cx| reading.update(cx, |reading, _| reading.plot = bounds),
            move |bounds, (), window, _| {
                // A long result has many charts, and only a few are on the window.
                if !window.content_mask().bounds.intersects(&bounds) {
                    return;
                }
                let plot = Plot::new(bounds, &axis, columns.len(), window);
                plot.paint_bands(&columns, &colors, window);
                plot.paint_grid(&axis, active, &colors, window);
                for of in [Series::Group, Series::Own] {
                    plot.paint_line(of, &columns, &colors, window);
                }
                for of in [Series::Group, Series::Own] {
                    plot.paint_points(of, &columns, active, &colors, window);
                }
            },
        )
        .absolute()
        .size_full()
    }

    /// The numbers of one period, beside it at the side with more space.
    fn reading(&self, active: usize, language: Language, cx: &App) -> impl IntoElement + use<> {
        let column = &self.columns[active];
        let colors = theme(cx);
        let show = |value| number(value, self.decimals);
        let line = |of: Series, value: String, name: SharedString| {
            div()
                .flex()
                .items_center()
                .gap(S)
                .child(mark(of, cx))
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(value),
                )
                .child(div().min_w_0().text_color(colors.text_2).child(name))
        };
        let own = column.own.map(show);
        let own = own.map(|value| line(Series::Own, value, words::you(language).into()));
        let group = column.group.map(show);
        let group = group.map(|value| line(Series::Group, value, self.group_name.clone()));
        let most = column
            .most
            .map(|most| words::range(language, show(most.low), show(most.high)));
        let most = most.map(|value| line(Series::Most, value, words::most(language).into()));
        let small = |text: SharedString| div().note().text_color(colors.text_2).child(text);
        let at = across(active, self.columns.len());
        let card = tooltip_card(cx)
            .debug_selector(|| "reading".into())
            .absolute()
            .top_0()
            .px(M)
            .py(S)
            .body()
            .numbers()
            .text_color(colors.text)
            .child(small(column.name.clone()))
            .children(own)
            .children(group)
            .children(most)
            .child(small(column.note.clone()));
        let card = if at > 0.5 {
            card.right(relative(1.0 - at)).mr(BETWEEN)
        } else {
            card.left(relative(at)).ml(BETWEEN)
        };
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(u(EDGE_X))
            .right(u(EDGE_X))
            .child(card)
    }
}

/// Where the numbers of a chart are on the screen.
struct Plot {
    bounds: Bounds<Pixels>,
    edge: Point<Pixels>,
    alone: Pixels,
    line: Pixels,
    count: usize,
    axis: Axis,
}

impl Plot {
    fn new(bounds: Bounds<Pixels>, axis: &Axis, count: usize, window: &Window) -> Self {
        let pixels = |size: f32| u(size).to_pixels(window.rem_size());
        Self {
            bounds,
            edge: point(pixels(EDGE_X), pixels(EDGE_Y)),
            alone: pixels(ALONE),
            line: pixels(LINE),
            count,
            axis: axis.clone(),
        }
    }

    fn x(&self, index: usize) -> Pixels {
        let room = self.bounds.size.width - self.edge.x * 2.0;
        self.bounds.left() + self.edge.x + room * across(index, self.count)
    }

    fn y(&self, value: f64) -> Pixels {
        let room = self.bounds.size.height - self.edge.y * 2.0;
        self.bounds.bottom() - self.edge.y - room * self.axis.height(value)
    }

    /// The band of each run. A period alone has a short one, because a band needs two places.
    fn paint_bands(&self, columns: &[Column], colors: &Theme, window: &mut Window) {
        for run in runs(columns.iter().map(|column| column.most)) {
            let sides: Vec<_> = match run.as_slice() {
                [(index, most)] => [-self.alone, self.alone]
                    .map(|side| (self.x(*index) + side, *most))
                    .into(),
                run => run
                    .iter()
                    .map(|(index, most)| (self.x(*index), *most))
                    .collect(),
            };
            let top = sides.iter().map(|(x, most)| point(*x, self.y(most.high)));
            let bottom = sides.iter().rev();
            let bottom = bottom.map(|(x, most)| point(*x, self.y(most.low)));
            let around: Vec<_> = top.chain(bottom).collect();
            let mut path = PathBuilder::fill();
            path.add_polygon(&around, true);
            // A band without height has no surface, and the line stands there.
            if let Ok(path) = path.build() {
                window.paint_path(path, Series::Most.color(colors));
            }
        }
    }

    fn paint_grid(&self, axis: &Axis, active: Option<usize>, colors: &Theme, window: &mut Window) {
        let has_below = axis.ticks.first().is_some_and(|low| *low < 0.0);
        for tick in &axis.ticks {
            let color = if has_below && tick.abs() < f64::EPSILON {
                colors.rule_strong
            } else {
                colors.rule
            };
            let origin = point(self.bounds.left(), self.y(*tick));
            let line = Bounds::new(origin, size(self.bounds.size.width, px(1.0)));
            window.paint_quad(fill(line, color));
        }
        if let Some(active) = active {
            let origin = point(self.x(active), self.bounds.top());
            let line = Bounds::new(origin, size(px(1.0), self.bounds.size.height));
            window.paint_quad(fill(line, colors.rule_strong));
        }
    }

    fn paint_line(&self, of: Series, columns: &[Column], colors: &Theme, window: &mut Window) {
        for run in runs(columns.iter().map(|column| value_of(of, column))) {
            let mut places = run.iter().map(|(index, value)| {
                // The number is the middle of the line.
                point(self.x(*index), self.y(*value))
            });
            let Some(first) = places.next().filter(|_| run.len() > 1) else {
                continue;
            };
            let mut path = PathBuilder::stroke(self.line);
            path.move_to(first);
            places.for_each(|place| path.line_to(place));
            if let Ok(path) = path.build() {
                window.paint_path(path, of.color(colors));
            }
        }
    }

    fn paint_points(
        &self,
        of: Series,
        columns: &[Column],
        active: Option<usize>,
        colors: &Theme,
        window: &mut Window,
    ) {
        for (index, column) in columns.iter().enumerate() {
            if let Some(value) = value_of(of, column) {
                let scale = if active == Some(index) { LARGE } else { 1.0 };
                let center = point(self.x(index), self.y(value));
                paint_point(of, center, scale, colors, window);
            }
        }
    }
}

/// The number of a series in one period.
fn value_of(of: Series, column: &Column) -> Option<f64> {
    match of {
        Series::Own => column.own,
        Series::Group => column.group,
        Series::Most => None,
    }
}

impl RenderOnce for Chart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name("chart".into());
        let colors = theme(cx);
        let language = language(cx);
        let count = self.columns.len();
        let state = window.use_keyed_state((id.clone(), "state"), cx, |_, _| Reading::default());
        let focus = own_focus(&id, window, cx);
        let last = count.saturating_sub(1);
        let (pointed, chosen) = {
            let reading = state.read(cx);
            (reading.pointed, reading.chosen.unwrap_or(last).min(last))
        };
        let has_keyboard = focus.is_focused(window) && window.last_input_was_keyboard();
        let active = pointed.or(has_keyboard.then_some(chosen));
        let active = active.filter(|active| *active < count);
        let spoken = self.columns.get(chosen);
        let spoken = spoken.map(|column| self.spoken(column, language));
        #[expect(clippy::cast_precision_loss, reason = "a chart has few periods")]
        let (place, places) = ((chosen + 1) as f64, count as f64);
        let go = {
            let state = state.clone();
            move |step: Step, cx: &mut App| {
                let next = after(step, chosen, count);
                if next.is_some() {
                    state.update(cx, |reading, cx| {
                        reading.chosen = next;
                        reading.pointed = None;
                        cx.notify();
                    });
                }
                next.is_some()
            }
        };
        let by_reader = |step: Step| {
            let go = go.clone();
            move |_: Option<&ActionData>, _: &mut Window, cx: &mut App| {
                go(step, cx);
            }
        };
        let plot = div()
            .id(id)
            .debug_selector(|| "plot".into())
            .role(Role::Slider)
            .aria_label(self.name.clone())
            .aria_min_numeric_value(1.0)
            .aria_max_numeric_value(places)
            .aria_numeric_value(place)
            .aria_value(spoken.unwrap_or_default())
            .on_a11y_action(AccessibleAction::Increment, by_reader(Step::Right))
            .on_a11y_action(AccessibleAction::Decrement, by_reader(Step::Left))
            .track_focus(&focus)
            .relative()
            .h(u(HEIGHT))
            .w_full()
            .child(place_of(&focus))
            .child(self.drawing(active, state.clone(), colors))
            .child(
                div()
                    .absolute()
                    .size_full()
                    .rounded(u(6.0))
                    .border_1()
                    .border_color(if has_keyboard {
                        colors.select
                    } else {
                        gpui::transparent_black()
                    }),
            )
            .on_action(move |action: &ScrollBy, _, cx| {
                if !go(action.0, cx) {
                    cx.propagate();
                }
            })
            .on_mouse_move({
                let state = state.clone();
                move |event: &MouseMoveEvent, window, cx| {
                    let edge = u(EDGE_X).to_pixels(window.rem_size());
                    let plot = state.read(cx).plot;
                    let room = plot.size.width - edge * 2.0;
                    if count == 0 || room <= px(0.0) {
                        return;
                    }
                    let at = (event.position.x - plot.left() - edge) / room;
                    let pointed = Some(nearest(at, count));
                    if state.read(cx).pointed != pointed {
                        state.update(cx, |reading, cx| {
                            reading.pointed = pointed;
                            cx.notify();
                        });
                    }
                }
            })
            .on_hover(move |is_over, _, cx| {
                if !is_over {
                    state.update(cx, |reading, cx| {
                        reading.pointed = None;
                        cx.notify();
                    });
                }
            })
            .children(active.map(|active| self.reading(active, language, cx)));
        div()
            .flex()
            .w_full()
            .child(self.numbers(&colors, window))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(plot)
                    .child(self.periods(&colors)),
            )
    }
}
