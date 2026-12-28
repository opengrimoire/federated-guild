//! One page with the parts that were a doubt: text fields, a table, a change that a screen reader says, and a long list.

use std::time::{Duration, Instant};

use gpui::accesskit::Live;
use gpui::{
    App, Context, Entity, IntoElement, KeyBinding, Render, Role, ScrollStrategy, SharedString,
    UniformListScrollHandle, Window, actions, div, prelude::*, px, uniform_list,
};

use crate::parts::field::{Field, FieldEvent, Lines};
use crate::theme::theme;

actions!(trial, [Next, Previous, Scroll]);

/// Rows of the long list.
const ROWS: usize = 10_000;
/// How long the list scrolls to measure its frames.
const MEASURED: Duration = Duration::from_secs(5);

/// Connects the keys of this page.
pub fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", Next, None),
        KeyBinding::new("shift-tab", Previous, None),
        KeyBinding::new("f5", Scroll, None),
    ]);
}

/// The state of the page.
pub struct Trial {
    question: Entity<Field>,
    notes: Entity<Field>,
    /// A text to copy.
    invitation: Entity<Field>,
    status: SharedString,
    list: UniformListScrollHandle,
    /// Start and number of frames of a scroll that is measured.
    scroll: Option<(Instant, u32)>,
}

impl Trial {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let question = cx.new(|cx| {
            Field::new("Question", Lines::One, Some(80), window, cx)
                .with_placeholder("What do you want to compare?")
        });
        let notes = cx.new(|cx| Field::new("Notes", Lines::Several, Some(1000), window, cx));
        let invitation =
            cx.new(|cx| Field::new("Invitation", Lines::One, None, window, cx).read_only());
        invitation.update(cx, |field, cx| field.set_text("An invitation to copy", cx));
        window.focus(&gpui::Focusable::focus_handle(&question, cx), cx);
        for field in [&question, &notes] {
            // The output lets a check from outside compare the text with its keys.
            cx.subscribe(field, |_, field, _: &FieldEvent, cx| {
                println!("text: {:?}", field.read(cx).text());
            })
            .detach();
        }
        Self {
            question,
            notes,
            invitation,
            status: "Waiting".into(),
            list: UniformListScrollHandle::new(),
            scroll: None,
        }
    }

    fn send(&mut self, cx: &mut Context<Self>) {
        let is_empty = self.question.read(cx).text().is_empty();
        let error = is_empty.then(|| "Write a question".into());
        self.question
            .update(cx, |field, cx| field.set_error(error, cx));
        self.status = if is_empty { "Not sent" } else { "Sent" }.into();
        cx.notify();
    }

    fn start_scroll(&mut self, _: &Scroll, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll = Some((Instant::now(), 0));
        self.scroll_on(window, cx);
    }

    /// Moves the list by one row for each frame, until the time is over.
    fn scroll_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((start, frames)) = &mut self.scroll else {
            return;
        };
        let time = start.elapsed();
        if time >= MEASURED {
            println!(
                "frames per second: {:.1}",
                f64::from(*frames) / time.as_secs_f64()
            );
            self.scroll = None;
            return;
        }
        *frames += 1;
        let row = usize::try_from(*frames).map_or(0, |frames| frames % ROWS);
        self.list.scroll_to_item_strict(row, ScrollStrategy::Top);
        cx.notify();
        cx.on_next_frame(window, Self::scroll_on);
    }
}

impl Render for Trial {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("trial")
            .role(Role::Main)
            .size_full()
            .font_family(crate::assets::FONT)
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .bg(theme(cx).surface)
            .text_color(theme(cx).text)
            .on_action(cx.listener(|_, _: &Next, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &Previous, window, cx| window.focus_prev(cx)))
            .on_action(cx.listener(Self::start_scroll))
            .child(div().w(px(420.0)).child(self.question.clone()))
            .child(div().w(px(420.0)).child(self.notes.clone()))
            .child(div().w(px(420.0)).child(self.invitation.clone()))
            .child(
                div()
                    .id("send")
                    .role(Role::Button)
                    .aria_label("Send")
                    .tab_index(0)
                    .w(px(80.0))
                    .p_1()
                    .border_1()
                    .child("Send")
                    .on_click(cx.listener(|trial, _, _, cx| trial.send(cx))),
            )
            .child(
                div()
                    .id("status")
                    .role(Role::Status)
                    .aria_label(self.status.clone())
                    .a11y_synthetic_children(|builder| builder.parent_node().set_live(Live::Polite))
                    .child(self.status.clone()),
            )
            .child(table())
            .child(
                uniform_list("rows", ROWS, |range, _, _| {
                    range.map(row).collect::<Vec<_>>()
                })
                .track_scroll(&self.list)
                .flex_1(),
            )
    }
}

fn row(index: usize) -> impl IntoElement {
    div()
        .flex()
        .gap_4()
        .h(px(28.0))
        .children((0..6).map(|column| div().w(px(140.0)).child(format!("{index} / {column}"))))
}

fn table() -> impl IntoElement {
    let rows = [["Month", "Nights"], ["January", "120"], ["February", "98"]];
    let lines = rows.into_iter().enumerate().map(|(index, cells)| {
        let role = if index == 0 {
            Role::ColumnHeader
        } else {
            Role::Cell
        };
        let cells = cells.into_iter().enumerate().map(move |(column, text)| {
            div()
                .id(("cell", column))
                .role(role)
                .aria_label(text)
                .aria_row_index(index)
                .aria_column_index(column)
                .w(px(120.0))
                .child(text)
        });
        div()
            .id(("row", index))
            .role(Role::Row)
            .aria_row_index(index)
            .flex()
            .children(cells)
    });
    div()
        .id("table")
        .role(Role::Table)
        .aria_label("Nights by month")
        .aria_row_count(rows.len())
        .aria_column_count(rows[0].len())
        .children(lines)
}
