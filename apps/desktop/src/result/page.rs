//! The result of a study: the numbers of the group beside the ones of the person, one chart for each part.

use std::collections::HashSet;
use std::rc::Rc;

use gpui::{
    App, Context, Div, Entity, FocusHandle, FontWeight, IntoElement, Render, SharedString, Text,
    Window, div, prelude::*,
};
use guild_app::{Most, ProposalId, ResultPage, ResultPart};
use guild_study::Study;

use super::chart::Chart;
use super::mark::{Series, mark};
use super::save::{Contents, SaveTable};
use super::scale::Axis;
use super::view::{PartView, Totals, part_name, table};
use crate::format::list;
use crate::parts::button::{Button, Look};
use crate::parts::doing::Doing;
use crate::parts::heading::{section, small};
use crate::parts::late::Late;
use crate::parts::problem::problem;
use crate::parts::said::said;
use crate::parts::style::{PROSE, TextStyles};
use crate::parts::table::Table;
use crate::texts::{Language, common, faults, language, result as words, study as study_words};
use crate::theme::{theme, u};

/// Least width of a name in the list of hidden parts. A wide window gets more than one column.
const NAME: f32 = 224.0;

/// One part, ready for the screen in one language.
struct Shown {
    view: PartView,
    axis: Rc<Axis>,
    has_own: bool,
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
    /// Which parts show their table, by their position.
    tables: HashSet<usize>,
    /// Whether the page explains the band.
    is_band_open: bool,
    /// Whether the page names the hidden parts.
    is_hidden_open: bool,
    /// The last page of parts, which gets the focus of the button that brought it.
    newest: FocusHandle,
}

impl ResultView {
    pub fn new(
        study: ProposalId,
        content: Study,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let contents = Contents::Result(content.row);
        let save = cx.new(|_| SaveTable::new(study, content.title.clone(), contents));
        let mut result = Self {
            study,
            content,
            pages: Vec::new(),
            shown: None,
            asking: Doing::default(),
            save,
            tables: HashSet::new(),
            is_band_open: false,
            is_hidden_open: false,
            newest: cx.focus_handle(),
        };
        result.ask(false, window, cx);
        result
    }

    /// Opens the first table and every explanation, to show them in a scene.
    #[cfg(any(test, feature = "scenes"))]
    pub fn open_all(&mut self, cx: &mut Context<Self>) {
        let is_new = self.tables.insert(0);
        self.is_band_open = true;
        self.is_hidden_open = true;
        if is_new {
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
                result.pages.push(page);
                result.shown = None;
                if is_wanted {
                    window.focus(&result.newest, cx);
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

    /// The explanation of the band, and the button that saves the numbers.
    fn above(&self, language: Language, cx: &Context<Self>) -> impl IntoElement + use<> {
        let has_band = self.parts().any(|part| {
            let mut groups = part.lines.iter().filter_map(|line| line.group);
            groups.any(|group| group.most.is_some())
        });
        let band = has_band.then(|| {
            let label = format!("{}: {}", words::most(language), words::most_help(language));
            let toggle = Button::new("most", label)
                .look(Look::Plain)
                .open(self.is_band_open)
                .arrow()
                .on_press(cx.listener(|result, _, _, cx| {
                    result.is_band_open = !result.is_band_open;
                    cx.notify();
                }));
            div()
                .flex()
                .items_center()
                .gap(u(4.0))
                .min_w_0()
                .child(mark(Series::Most, cx))
                .child(div().flex().min_w_0().child(toggle))
        });
        let note = (has_band && self.is_band_open).then(|| {
            div()
                .mt(u(4.0))
                .max_w(u(PROSE))
                .child(said(words::most_note(language)))
        });
        div()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .justify_between()
                    .gap_x(u(16.0))
                    .gap_y(u(8.0))
                    .children(band)
                    .child(self.save.clone()),
            )
            .children(note)
    }

    /// One part with its averages, its chart and its table.
    fn part(
        &self,
        index: usize,
        part: &ResultPart,
        shown: &Shown,
        language: Language,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = theme(cx);
        let view = &shown.view;
        let quiet = |text: SharedString| div().note().text_color(colors.text_2).child(said(text));
        let head = div()
            .flex()
            .flex_wrap()
            .items_baseline()
            .justify_between()
            .gap_x(u(16.0))
            .child(div().min_w_0().child(small(view.name.clone())))
            .children(view.organizations.clone().map(quiet));
        let totals = view.totals.as_ref();
        let totals = totals.map(|totals| self::totals(totals, view, language, cx));
        let hidden = (!view.hidden.is_empty()).then(|| {
            let periods = list(language, &view.hidden);
            quiet(words::too_few_in(language, periods).into()).mt(u(4.0))
        });
        let is_open = self.tables.contains(&index);
        let toggle = Button::new("table", words::table(language))
            .look(Look::Plain)
            .spoken(format!("{}, {}", view.name, words::table(language)))
            .open(is_open)
            .arrow()
            .on_press(cx.listener(move |result, _, _, cx| {
                if !result.tables.remove(&index) {
                    result.tables.insert(index);
                }
                cx.notify();
            }));
        let table = is_open.then(|| {
            let (heads, rows) = table(language, part, view.decimals);
            let table = Table::new("numbers", view.name.clone(), heads, rows);
            div().mt(u(4.0)).child(table.unit(view.unit.clone()))
        });
        div()
            .id(("part", index))
            .min_w_0()
            .child(head)
            .children(totals)
            .child(quiet(view.unit.clone()).mt(u(12.0)).mb(u(4.0)))
            .child(Chart::new(view, shown.axis.clone()))
            .children(hidden)
            .child(div().mt(u(4.0)).flex().ml(u(-9.0)).child(toggle))
            .children(table)
    }

    /// The parts of each page. The ones with numbers of the person come first.
    fn charts(&self, language: Language, cx: &Context<Self>) -> Vec<impl IntoElement + use<>> {
        let shown = self.shown.as_ref().map(|(_, shown)| shown.as_slice());
        let shown = shown.unwrap_or_default();
        let has_any_own = shown
            .first()
            .and_then(Option::as_ref)
            .is_some_and(|part| part.has_own);
        let last = self.pages.len().saturating_sub(1);
        let mut shown = shown.iter().enumerate();
        let mut is_after_own = false;
        let mut pages = Vec::new();
        for (place, page) in self.pages.iter().enumerate() {
            let mut parts = Vec::new();
            for (part, (index, shown)) in page.parts.iter().zip(shown.by_ref()) {
                let Some(shown) = shown else {
                    continue;
                };
                let starts_others = is_after_own && !shown.has_own;
                is_after_own = shown.has_own;
                let heading = starts_others.then(|| {
                    div()
                        .mt(u(32.0))
                        .child(section(words::others(language), cx))
                });
                let is_first = index == 0;
                let has_line = !is_first && !starts_others;
                let part = div()
                    .mt(u(if is_first && has_any_own { 16.0 } else { 24.0 }))
                    .when(has_line, |part| {
                        part.pt(u(20.0)).border_t_1().border_color(theme(cx).rule)
                    })
                    .child(self.part(index, part, shown, language, cx));
                parts.push(div().children(heading).child(part));
            }
            pages.push(
                div()
                    .id(("parts", place))
                    .when(place == last, |page| page.track_focus(&self.newest))
                    .children(parts),
            );
        }
        pages
    }

    /// The names of the parts without any visible number.
    fn hidden(&self, language: Language, cx: &Context<Self>) -> Option<Div> {
        let hidden = &self.pages.first()?.hidden;
        if hidden.is_empty() {
            return None;
        }
        let toggle = Button::new("hidden", words::hidden_parts(language, hidden.len()))
            .look(Look::Plain)
            .open(self.is_hidden_open)
            .arrow()
            .on_press(cx.listener(|result, _, _, cx| {
                result.is_hidden_open = !result.is_hidden_open;
                cx.notify();
            }));
        let names = self.is_hidden_open.then(|| {
            let names = hidden.iter().enumerate().map(|(index, part)| {
                let name = part_name(part, &self.content);
                div()
                    .flex_grow(1.0)
                    .flex_basis(u(NAME))
                    .min_w_0()
                    .child(Text::new(("hidden", index).into(), name.into()))
            });
            div()
                .mt(u(4.0))
                .flex()
                .flex_wrap()
                .gap_x(u(32.0))
                .gap_y(u(4.0))
                .children(names)
        });
        let toggle = div().flex().ml(u(-9.0)).child(toggle);
        Some(div().mt(u(20.0)).child(toggle).children(names))
    }
}

fn has_own(part: &ResultPart) -> bool {
    part.lines.iter().any(|line| line.own.is_some())
}

/// The averages over all periods, and what they compare.
fn totals(totals: &Totals, view: &PartView, language: Language, cx: &App) -> Div {
    let colors = theme(cx);
    let total = |id: &'static str,
                 of: Option<Series>,
                 name: SharedString,
                 value: SharedString,
                 share: Option<SharedString>| {
        let name = div()
            .flex()
            .items_center()
            .gap(u(6.0))
            .note()
            .text_color(colors.text_2)
            .children(of.map(|of| mark(of, cx)))
            .child(said(name));
        let value = div()
            .section()
            .numbers()
            .font_weight(FontWeight::SEMIBOLD)
            .child(Text::new("value".into(), value));
        let share = share.map(|share| {
            div()
                .text_color(colors.text_2)
                .child(Text::new("share".into(), share))
        });
        let value = div()
            .flex()
            .flex_wrap()
            .items_baseline()
            .gap_x(u(6.0))
            .child(value)
            .children(share);
        div().id(id).min_w_0().child(name).child(value)
    };
    let Totals {
        own,
        group,
        difference,
        share,
        over,
        is_far,
    } = totals.clone();
    let you = words::you(language).into();
    let difference_name = words::difference(language).into();
    let far = is_far.then(|| {
        div()
            .mt(u(4.0))
            .max_w(u(PROSE))
            .child(said(words::far(language)))
    });
    div()
        .mt(u(8.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_x(u(32.0))
                .gap_y(u(8.0))
                .child(total("own", Some(Series::Own), you, own, None))
                .child(total(
                    "group",
                    Some(Series::Group),
                    view.group_name.clone(),
                    group,
                    None,
                ))
                .child(total(
                    "difference",
                    None,
                    difference_name,
                    difference,
                    share,
                )),
        )
        .child(
            div()
                .mt(u(4.0))
                .note()
                .text_color(colors.text_2)
                .child(said(over)),
        )
        .children(far)
}

impl Render for ResultView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        self.prepare(language);
        let is_here = !self.pages.is_empty();
        let has_own = self.parts().any(has_own);
        let has_more = self
            .pages
            .first()
            .is_some_and(|first| self.parts().count() < first.total);
        let above = is_here.then(|| self.above(language, cx));
        let no_own = (is_here && !has_own).then(|| {
            div()
                .mt(u(12.0))
                .max_w(u(PROSE))
                .child(said(words::no_own(language)))
        });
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
            div().mt(u(24.0)).flex().child(button)
        });
        let fault = fault.map(|fault| {
            let text = faults::fault(language, fault);
            div().mt(u(12.0)).child(problem(text, cx))
        });
        let waits = (!is_here && self.asking.is_running())
            .then(|| Late::new("result-loading", common::loading(language)).in_line());
        div()
            .body()
            .children(waits)
            .children(above)
            .children(no_own)
            .children(self.charts(language, cx))
            .children(more)
            .children(fault)
            .children(self.hidden(language, cx))
    }
}
