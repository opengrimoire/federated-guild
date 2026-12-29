//! One invented page in the frame, with a side panel and a bar.

use gpui::{
    Context, Div, FocusHandle, FontWeight, IntoElement, Render, Role, ScrollHandle, SharedString,
    Stateful, Window, div, prelude::*,
};

use crate::app::keys::{NextControl, PreviousControl};
use crate::assets::FONT;
use crate::parts::button::{Button, Look};
use crate::parts::facts::facts;
use crate::parts::focus::{focus_next, focus_previous};
use crate::parts::heading::section;
use crate::parts::marker::{Kind as State, marker};
use crate::parts::page::{Actions, Page, Side, scroll_with};
use crate::parts::said::said;
use crate::parts::scroll::{keys_scroll, smooth_wheel};
use crate::parts::space::{S, XL, stack};
use crate::parts::style::{PROSE, TextStyles};
use crate::theme::{theme, u};

/// Which page the scene shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The actions are in the side panel. In one column they become the bar.
    Decision,
    /// The page has a bar at every width, and the side panel only shows something.
    Steps,
}

/// The state of the page.
pub struct Frame {
    kind: Kind,
    focus: FocusHandle,
    scroll: ScrollHandle,
    /// What the person did last.
    pub done: SharedString,
}

impl Frame {
    pub fn new(kind: Kind, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            kind,
            focus,
            scroll: ScrollHandle::new(),
            done: match kind {
                Kind::Decision => "You can decide until 14 January.".into(),
                Kind::Steps => "Two answers are missing.".into(),
            },
        }
    }

    /// A button that only says that somebody pressed it.
    fn button(name: &'static str, button: Button, cx: &mut Context<Self>) -> Button {
        button.on_press(cx.listener(move |page, _, _, cx| {
            page.done = format!("You pressed \"{name}\".").into();
            cx.notify();
        }))
    }

    fn actions(&self, main: &'static str, quiet: &'static str, cx: &mut Context<Self>) -> Actions {
        Actions::new()
            .marker(marker(State::NeedsYou, "Needs your decision", cx))
            .line(self.done.clone())
            .main(Self::button(
                main,
                Button::new("main", main).look(Look::Main),
                cx,
            ))
            .quiet(Self::button(quiet, Button::new("quiet", quiet), cx))
    }

    fn page(&self, cx: &mut Context<Self>) -> Page {
        let main = stack(XL)
            .child(part(
                "What leaves this device",
                "Only protected numbers leave this device. The server adds them to the numbers of the other organizations.",
                cx,
            ))
            .child(part(
                "Who takes part",
                "Twelve hotels of the group can take part. The result needs at least five of them.",
                cx,
            ))
            .child(part(
                "What you get",
                "One table with your number beside the number of the group, for each month.",
                cx,
            ))
            .child(part(
                "When it ends",
                "The organizations decide until 14 January. The result comes after the last one sends its numbers.",
                cx,
            ));
        let page = Page::new(main).back();
        match self.kind {
            Kind::Decision => page
                .title("How many nights did each hotel sell by month?")
                .marker(marker(State::Waits, "Waits for 3 more", cx))
                .action(Self::button("Record", Button::new("record", "Record"), cx))
                .side(
                    Side::new()
                        .name("Your decision")
                        .actions(self.actions("Approve", "Decline", cx))
                        .child(lines(["File: bookings-2025.xlsx", "1,204 rows"], cx)),
                ),
            Kind::Steps => page
                .title("Connect a file")
                .side(Side::new().name("First lines of the file").child(lines(
                    ["date;room;nights", "2025-01-03;12;2", "2025-01-03;14;1"],
                    cx,
                )))
                .bar(self.actions("Next", "Back", cx)),
        }
    }
}

/// A part of the main column with invented facts.
fn part(name: &'static str, text: &'static str, cx: &Context<Frame>) -> Stateful<Div> {
    let list = [
        ("Field", "Nights"),
        ("Period", "January 2025 to December 2025"),
        ("Each row is", "One booking"),
        ("Largest value", "30 nights"),
    ];
    let list = list.map(|(name, value)| (name, SharedString::from(value)));
    div()
        .id(name)
        .child(section(name, cx))
        .child(div().max_w(u(PROSE)).child(said(text)))
        .child(div().mt(S).child(facts(list, &theme(cx))))
}

/// Quiet lines of a side panel.
fn lines<const COUNT: usize>(texts: [&'static str; COUNT], cx: &Context<Frame>) -> Div {
    div()
        .note()
        .text_color(theme(cx).text_2)
        .children(texts.map(said))
}

impl Render for Frame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx);
        scroll_with(&self.scroll, cx);
        let main = div()
            .id("frame")
            .role(Role::Main)
            .aria_label("Frame")
            .size_full()
            .child(self.page(cx));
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
            .child(main)
    }
}
