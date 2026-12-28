//! One page with all controls.

use gpui::{
    App, Context, Entity, FocusHandle, FontWeight, IntoElement, Render, Role, ScrollHandle,
    SharedString, Window, div, prelude::*,
};
use guild_study::Period;

use crate::app::keys::{NextControl, PreviousControl};
use crate::assets::{FONT, Icon};
use crate::parts::button::{Button, Look, Status};
use crate::parts::checkbox::checkbox;
use crate::parts::copy_field::CopyField;
use crate::parts::field::{Field, Lines, TextField};
use crate::parts::focus::{focus_next, focus_previous};
use crate::parts::help::help;
use crate::parts::menu::{Menu, MenuAction};
use crate::parts::news::news;
use crate::parts::options::Choice;
use crate::parts::period::periods;
use crate::parts::problem::problem;
use crate::parts::scroll::{Scroll, keys_scroll, smooth_wheel};
use crate::parts::segmented::Segmented;
use crate::parts::select::Select;
use crate::parts::style::TextStyles;
use crate::parts::table::{Cell, Table};
use crate::texts::language;
use crate::theme::{theme, u};

/// The state of the page.
pub struct Controls {
    focus: FocusHandle,
    scroll: ScrollHandle,
    pub question: Entity<Field>,
    pub nights: Entity<Field>,
    pub notes: Entity<Field>,
    pub sentence: Entity<Field>,
    pub invitation: Entity<CopyField>,
    pub row: Option<usize>,
    pub period: Period,
    pub decimals: u8,
    pub combine: usize,
    pub is_checked: bool,
    /// What the person did last.
    pub done: SharedString,
}

impl Controls {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut field = |lines, longest| cx.new(|cx| Field::new(lines, longest, window, cx));
        let question = field(Lines::One, Some(80));
        let nights = field(Lines::One, Some(12));
        let notes = field(Lines::Several, Some(1000));
        nights.update(cx, |field, cx| field.set_text("12,5", cx));
        let sentence = cx.new(|cx| {
            let mut field = Field::new(Lines::Several, None, window, cx)
                .read_only()
                .rows(1..=8);
            field.set_text(
                "A person can select a part of this sentence and copy it.",
                cx,
            );
            field
        });
        let text = "guild1".to_owned() + &"q7x4m2nd9k".repeat(24);
        let invitation = cx.new(|cx| CopyField::new("Invitation", &text, window, cx));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            focus,
            scroll: ScrollHandle::new(),
            question,
            nights,
            notes,
            sentence,
            invitation,
            row: None,
            period: "2025-12".parse().expect("a correct period"),
            decimals: 0,
            combine: 0,
            is_checked: true,
            done: "Nothing".into(),
        }
    }

    /// A button that only says that somebody pressed it.
    fn button(name: &'static str, button: Button, cx: &mut Context<Self>) -> Button {
        button.on_press(cx.listener(move |page, _, _, cx| page.did(name, cx)))
    }

    fn did(&mut self, what: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.done = what.into();
        cx.notify();
    }

    fn fields(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_empty = self.question.read(cx).text().is_empty();
        column()
            .child(
                TextField::new(&self.question, "Question")
                    .placeholder("What do you want to compare?")
                    .error(is_empty.then(|| "Write a question.".into())),
            )
            .child(
                TextField::new(&self.nights, "Largest value")
                    .unit("nights")
                    .note(Some("No row can have more.".into())),
            )
            .child(TextField::new(&self.notes, "Notes"))
            .child(TextField::new(&self.sentence, "Sentence").plain())
            .child(self.invitation.clone())
    }

    fn choices(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rows = vec![
            Choice::new(0, "One booking"),
            Choice::new(1, "One night of a room").note("The usual one for hotels"),
            Choice::new(2, "One guest").unavailable(Some("This file has no guests".into())),
            Choice::new(3, "One day"),
        ];
        let decimals = (0..=6).map(|count: u8| Choice::new(count, count.to_string()));
        let page = cx.weak_entity();
        let acts = ["Withdraw", "Save a copy"].map(|name| {
            let page = page.clone();
            MenuAction::new(name, move |_: &mut Window, cx: &mut App| {
                let _ = page.update(cx, |page, cx| page.did(name, cx));
            })
        });
        let stop = MenuAction::new("Stop", |_, _| ())
            .unavailable(Some("Only the administrator can do it".into()));
        column()
            .child(
                Select::new("row", "Each row is", rows, self.row)
                    .empty("Choose")
                    .error(self.row.is_none().then(|| "Choose what a row is.".into()))
                    .on_choose(cx.listener(|page, row, _, cx| {
                        page.row = Some(*row);
                        cx.notify();
                    })),
            )
            .child(
                Select::new(
                    "period",
                    "Last period",
                    periods(
                        "2025-12".parse().expect("a correct period"),
                        10,
                        &[self.period],
                        language(cx),
                    ),
                    Some(self.period),
                )
                .on_choose(cx.listener(|page, period, _, cx| {
                    page.period = *period;
                    cx.notify();
                })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child("Decimals")
                    .child(
                        Select::new(
                            "decimals",
                            "Decimals",
                            decimals.collect(),
                            Some(self.decimals),
                        )
                        .small()
                        .on_choose(cx.listener(|page, decimals, _, cx| {
                            page.decimals = *decimals;
                            cx.notify();
                        })),
                    ),
            )
            .child(
                Select::new(
                    "closed",
                    "Not possible now",
                    vec![Choice::new((), "One")],
                    Some(()),
                )
                .disabled(true),
            )
            .child(
                Segmented::new(
                    "combine",
                    "How to combine",
                    vec![
                        Choice::new(0, "Sum"),
                        Choice::new(1, "Average"),
                        Choice::new(2, "Share"),
                    ],
                    self.combine,
                )
                .note(Some("An average needs the number of rows.".into()))
                .on_choose(cx.listener(|page, combine, _, cx| {
                    page.combine = *combine;
                    cx.notify();
                })),
            )
            .child(Menu::new(
                "more",
                "More actions",
                Button::new("more-button", "More").arrow(),
                acts.into_iter().chain([stop]).collect(),
            ))
    }

    fn buttons(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let line = || div().flex().flex_wrap().items_center().gap(u(8.0));
        let check = cx.listener(|page, _, _, cx| {
            page.is_checked = !page.is_checked;
            cx.notify();
        });
        let checked = checkbox("check", "I read it", self.is_checked, check, window, cx);
        column()
            .child(
                line()
                    .child(Self::button(
                        "main",
                        Button::new("main", "Approve").look(Look::Main),
                        cx,
                    ))
                    .child(Self::button("quiet", Button::new("quiet", "Decline"), cx))
                    .child(Button::new("off", "Not now").disabled(true))
                    .child(
                        Button::new("busy", "Send the numbers")
                            .look(Look::Main)
                            .status(Some(Status::Busy("Sending".into()))),
                    )
                    .child(
                        Button::new("done", "Save the table")
                            .status(Some(Status::Done("Saved".into()))),
                    ),
            )
            .child(
                line()
                    .child(Self::button(
                        "small",
                        Button::new("small", "Folder").look(Look::Small),
                        cx,
                    ))
                    .child(Self::button(
                        "reset",
                        Button::icon("reset", Icon::Reset, "Usual size").look(Look::Beside),
                        cx,
                    ))
                    .child(Self::button(
                        "settings",
                        Button::icon("settings", Icon::Settings, "Settings"),
                        cx,
                    ))
                    .child(help("why", "The server sees only the sum of the group."))
                    .child(checked),
            )
            .child(problem(
                "The server does not answer. The app tries again.",
                cx,
            ))
            .child(news("did", Some(self.done.clone())).text_color(theme(cx).text_2))
    }
}

impl Render for Controls {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx);
        let parts = div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(u(32.0))
            .child(self.fields(cx))
            .child(self.choices(cx))
            .child(self.buttons(window, cx));
        let area = div()
            .id("controls")
            .role(Role::Main)
            .aria_label("Controls")
            .flex()
            .flex_col()
            .gap(u(32.0))
            .p(u(24.0))
            .child(div().title().child("Controls"))
            .child(parts)
            .child(div().max_w(u(760.0)).child(table()));
        let view = cx.entity_id();
        keys_scroll(div(), &self.scroll, view)
            .track_focus(&self.focus)
            .on_action(|_: &NextControl, window, cx| focus_next(window, cx))
            .on_action(|_: &PreviousControl, window, cx| focus_previous(window, cx))
            .size_full()
            .font_family(FONT)
            .font_weight(FontWeight::NORMAL)
            .bg(colors.surface)
            .text_color(colors.text)
            .body()
            .flex()
            .flex_col()
            .child(smooth_wheel())
            .child(Scroll::new("page", area).track(&self.scroll))
    }
}

/// A column of the page.
fn column() -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(u(20.0))
        .w(u(360.0))
        .max_w_full()
}

/// Numbers of an invented study.
fn table() -> Table {
    let heads = [
        "Period",
        "Your organization",
        "Group",
        "Difference",
        "Low",
        "High",
        "Organizations",
    ];
    let row = |cells: [&'static str; 7]| {
        let cells = cells.into_iter().enumerate();
        cells
            .map(|(column, text)| {
                let cell = Cell::new(text);
                if column == 1 { cell.own() } else { cell }
            })
            .collect::<Vec<_>>()
    };
    let rows = vec![
        row([
            "January 2025",
            "1,204.5",
            "988.1",
            "+216.4",
            "411.0",
            "1,911.7",
            "12",
        ]),
        row([
            "February 2025",
            "977.0",
            "1,011.3",
            "−34.3",
            "398.2",
            "2,000.4",
            "11",
        ]),
        vec![
            Cell::new("March 2025"),
            Cell::new("Too few organizations sent numbers.").note(),
        ],
        row([
            "April 2025",
            "1,480.2",
            "1,311.9",
            "+168.3",
            "520.6",
            "2,417.3",
            "12",
        ]),
    ];
    let heads = heads.into_iter().map(SharedString::from).collect();
    Table::new("nights", "Nights by month", heads, rows).unit("nights")
}

#[cfg(test)]
mod tests;
