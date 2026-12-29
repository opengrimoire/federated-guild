//! The list of the studies that got numbers from this computer, from the last one.

use std::cmp::Reverse;

use gpui::{Context, Entity, EventEmitter, IntoElement, Render, Role, Window, div, prelude::*};
use guild_app::{GroupView, StudyLine};

use crate::app::route::{Opens, View};
use crate::format::record_moment;
use crate::parts::heading::title;
use crate::parts::row::{BETWEEN, Row};
use crate::parts::said::said;
use crate::parts::space::{XL, XS, XXL};
use crate::parts::style::{PROSE, TextStyles};
use crate::texts::{common, history as words, language};
use crate::theme::{theme, u};
use crate::work::Desk;

/// Smallest width of a side of a line. In a narrower place the time stands below the name.
const SIDE: f32 = 240.0;

/// The page of the history.
pub struct HistoryPage {
    desk: Entity<Desk>,
}

impl EventEmitter<Opens> for HistoryPage {}

impl HistoryPage {
    pub fn new(desk: Entity<Desk>) -> Self {
        Self { desk }
    }

    /// One study with the time of its numbers. The whole line opens its record.
    fn line(
        index: usize,
        study: &StudyLine,
        sent: i64,
        group: Option<&GroupView>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let left = words::left(language(cx), record_moment(language(cx), sent));
        let group = group.map(|group| group.name.clone());
        let spoken = [Some(study.title.clone()), group.clone(), Some(left.clone())];
        let spoken: Vec<_> = spoken.into_iter().flatten().collect();
        let side = || {
            div()
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .flex_basis(u(SIDE))
                .min_w_0()
        };
        let quiet = theme(cx).text_2;
        let group = group.map(|group| div().note().text_color(quiet).child(group));
        let view = View::Record(study.id);
        let row = Row::new(("record", index), spoken.join("\n"))
            .on_press(cx.listener(move |_, _, _, cx| cx.emit(Opens(view))))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(XXL)
                    .gap_y(XS)
                    .child(
                        side()
                            .child(div().child(study.title.clone()))
                            .children(group),
                    )
                    .child(side().child(left)),
            );
        div().id(("line", index)).role(Role::ListItem).child(row)
    }
}

impl Render for HistoryPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = language(cx);
        let name = common::history(language);
        let desk = self.desk.read(cx);
        let overview = desk.overview().ready();
        let studies = overview.map(|overview| overview.studies.as_slice());
        let studies = studies.unwrap_or_default().iter();
        let mut sent: Vec<_> = studies
            .filter_map(|study| Some((study, study.sent?)))
            .collect();
        sent.sort_by_key(|(_, sent)| Reverse(*sent));
        let lines = sent.into_iter().enumerate().map(|(index, (study, sent))| {
            Self::line(index, study, sent, desk.group(&study.group), cx)
        });
        let lines: Vec<_> = lines.collect();
        let none = lines
            .is_empty()
            .then(|| div().max_w(u(PROSE)).child(said(words::none(language))));
        let list = (!lines.is_empty()).then(|| {
            div()
                .id("records")
                .role(Role::List)
                .aria_label(name)
                .flex()
                .flex_col()
                .gap(BETWEEN)
                .children(lines)
        });
        div()
            .body()
            .child(title(name))
            .child(div().mt(XL).children(none).children(list))
    }
}
