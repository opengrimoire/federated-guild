//! One page with all controls.

use gpui::{
    Context, Entity, FocusHandle, FontWeight, IntoElement, Render, Role, ScrollHandle,
    SharedString, Window, div, prelude::*,
};
use guild_study::Period;

use crate::app::keys::{NextControl, PreviousControl};
use crate::assets::{FONT, Icon};
use crate::parts::button::{Button, Look};
use crate::parts::copy_field::CopyField;
use crate::parts::empty::empty;
use crate::parts::field::{Field, Lines, TextField};
use crate::parts::focus::{focus_next, focus_previous};
use crate::parts::fold::{Fold, Folds};
use crate::parts::help::help;
use crate::parts::marker::{Kind, marker};
use crate::parts::news::news;
use crate::parts::notice::notice;
use crate::parts::options::Choice;
use crate::parts::page::{Layout, scroll_with};
use crate::parts::period::periods;
use crate::parts::problem::problem;
use crate::parts::said::said;
use crate::parts::scroll::{Scroll, keys_scroll, smooth_wheel};
use crate::parts::segmented::Segmented;
use crate::parts::select::Select;
use crate::parts::setting::setting;
use crate::parts::space::{L, XL, XS, line, stack};
use crate::parts::steps::Steps;
use crate::parts::style::{MAIN_COLUMN, PROSE, TextStyles};
use crate::parts::switch::switch;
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
    /// Which row of the group of rows is open.
    pub folds: Folds<usize>,
    /// The step of the process that a person can walk.
    pub step: usize,
    pub is_smooth: bool,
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
        let invitation = cx.new(|cx| CopyField::new(|_| "Invitation".into(), &text, window, cx));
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
            folds: Folds::new(Some(0)),
            step: 1,
            is_smooth: true,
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
                    .note(Some("No row can have more.".into())),
            )
            .child(TextField::new(&self.notes, "Notes"))
            .child(TextField::new(&self.sentence, "Sentence").plain())
            .child(self.invitation.clone())
    }

    fn choices(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rows = vec![
            Choice::new(0, "One booking"),
            Choice::new(1, "One night of a room"),
            Choice::new(2, "One guest"),
            Choice::new(3, "One day"),
        ];
        let decimals = (0..=6).map(|count: u8| Choice::new(count, count.to_string()));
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
                Segmented::new(
                    "combine",
                    "How to combine",
                    vec![
                        (0, "Sum".into()),
                        (1, "Average".into()),
                        (2, "Share".into()),
                    ],
                    self.combine,
                )
                .note(Some("An average needs the number of rows.".into()))
                .on_choose(cx.listener(|page, combine, _, cx| {
                    page.combine = *combine;
                    cx.notify();
                })),
            )
    }

    fn buttons(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let line = || div().flex().flex_wrap().items_center().gap(u(8.0));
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
                            .busy("Sending", true),
                    )
                    .child(Button::new("done", "Save the table").done("Saved", true)),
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
                    )),
            )
            .child(problem(
                "The server does not answer. The app tries again.",
                cx,
            ))
            .child(news("did", Some(self.done.clone())).text_color(theme(cx).text_2))
    }

    /// The parts that a page is made of, beside its controls.
    fn parts(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let process = ["Decide", "Wait for the others", "Calculate", "Result"];
        let places = ["File", "Columns", "Rows"];
        let markers = [
            (Kind::NeedsYou, "Needs your decision"),
            (Kind::Waits, "Waits for 3 more"),
            (Kind::Works, "Calculates"),
            (Kind::Done, "Result ready"),
            (Kind::Ended, "Ended without a result"),
            (Kind::Problem, "No file"),
        ];
        let markers = markers.map(|(kind, text)| marker(kind, text, cx));
        let rows = [
            (
                "asked",
                "What is asked",
                "Nights and guests, each month of 2025",
                "The app adds the nights and the guests of each month. It divides the two sums of the group.",
            ),
            (
                "people",
                "Who takes part",
                "21 organizations of Hotels of the coast",
                "The administrator of the group proposed the study. Each organization decides for itself.",
            ),
            (
                "leaves",
                "Leaves this computer",
                "At most 48 numbers in 2 parts leave, each one hidden in a sum",
                "The server gets each number only as a part of a sum. It cannot take one organization out of it.",
            ),
        ];
        let folds = rows
            .into_iter()
            .enumerate()
            .map(|(at, (id, label, answer, detail))| {
                let detail =
                    (self.folds.is_open(&at)).then(|| div().max_w(u(PROSE)).child(said(detail)));
                Fold::new(id, label)
                    .answer(answer)
                    .detail(detail)
                    .of(&self.folds)
                    .on_press(cx.listener(move |page, event, _, cx| {
                        page.folds.press(at, event, cx);
                        cx.notify();
                    }))
            });
        let folds: Vec<_> = folds.collect();
        let is_wide = Layout::in_window(window) != Layout::Narrow;
        let smooth = switch(
            "smooth",
            "Smooth scrolling",
            self.is_smooth,
            cx.listener(|page, _, _, cx| {
                page.is_smooth = !page.is_smooth;
                cx.notify();
            }),
            window,
            cx,
        );
        let name = line(XS).child("Multiply by").child(help(
            "multiply-help",
            "Use it when the file has thousands and the study asks for units. The app multiplies each value of the column.",
        ));
        let go = cx.listener(|page, step: &usize, _, cx| {
            page.step = *step;
            cx.notify();
        });
        stack(XL)
            .max_w(u(MAIN_COLUMN))
            .child(Steps::new("process", process, 1))
            .child(
                Steps::new("places", places, self.step).on_go(move |step, window, cx| {
                    go(&step, window, cx);
                }),
            )
            .child(line(L).flex_wrap().children(markers))
            .child(name)
            .child(setting(
                "Smooth scrolling",
                "The wheel moves the page little by little.",
                smooth,
                is_wide,
                cx,
            ))
            .child(stack(XS).children(folds))
            .child(notice(
                "This computer has the only key of your organization.",
                Self::button("copy", Button::new("copy", "Make a copy"), cx),
                cx,
            ))
            .child(empty(
                "No studies yet.",
                Some(Self::button(
                    "propose",
                    Button::new("propose", "Propose a study"),
                    cx,
                )),
                cx,
            ))
    }
}

impl Render for Controls {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx);
        scroll_with(&self.scroll, cx);
        let parts = div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(u(32.0))
            .child(self.fields(cx))
            .child(self.choices(cx))
            .child(self.buttons(cx));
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
            .child(div().max_w(u(760.0)).child(table()))
            .child(self.parts(window, cx));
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
