//! The list of the studies that got numbers from this computer, from the last one.

use std::cmp::Reverse;

use gpui::{Context, Entity, EventEmitter, IntoElement, Render, Role, Window, div, prelude::*};
use guild_app::{GroupView, StudyLine};

use crate::app::route::{Opens, View};
use crate::format::{day, record_moment};
use crate::parts::empty::empty;
use crate::parts::page::Page;
use crate::parts::row::{BETWEEN, Row, in_line};
use crate::parts::space::{L, XS, line};
use crate::parts::style::{TextStyles, on_first_line};
use crate::texts::{common, history as words, language};
use crate::theme::{theme, u};
use crate::work::Desk;

/// Smallest width of the name in a row. In a narrower place the day stands below it.
const NAME: f32 = 240.0;

/// The page of the history.
pub struct HistoryPage {
    desk: Entity<Desk>,
}

impl EventEmitter<Opens> for HistoryPage {}

impl HistoryPage {
    pub fn new(desk: Entity<Desk>) -> Self {
        Self { desk }
    }

    /// One study with the day of its numbers. The whole row opens its record.
    fn row(
        index: usize,
        study: &StudyLine,
        sent: i64,
        group: Option<&GroupView>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let language = language(cx);
        let left = words::left(language, record_moment(language, sent));
        let group = group.map(|group| group.name.clone());
        let spoken = [Some(study.title.clone()), group.clone(), Some(left)];
        let spoken: Vec<_> = spoken.into_iter().flatten().collect();
        let quiet = theme(cx).text_2;
        let note = |text: String| div().note().text_color(quiet).child(text);
        let name = div()
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .flex_basis(u(NAME))
            .min_w_0()
            .child(div().child(study.title.clone()))
            .children(group.map(note));
        let view = View::Record(study.id);
        let row = Row::new(("record", index), spoken.join("\n"))
            .on_press(cx.listener(move |_, _, _, cx| cx.emit(Opens(view))))
            .child(
                line(L)
                    .flex_wrap()
                    .items_start()
                    .gap_y(XS)
                    .child(name)
                    .child(on_first_line(note(words::left_on(
                        language,
                        day(language, sent),
                    )))),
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
        let content = if sent.is_empty() {
            empty(words::none(language), None, cx)
        } else {
            let rows = sent.into_iter().enumerate();
            let rows = rows.map(|(index, (study, sent))| {
                Self::row(index, study, sent, desk.group(&study.group), cx)
            });
            let list = div()
                .id("records")
                .role(Role::List)
                .aria_label(name)
                .flex()
                .flex_col()
                .gap(BETWEEN)
                .children(rows);
            div().body().child(in_line(list))
        };
        Page::new(content).title(name)
    }
}
