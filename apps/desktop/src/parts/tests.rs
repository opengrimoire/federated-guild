//! The parts together, as a screen uses them: with the pointer, with the keyboard, and with the focus in the right place.

use gpui::{
    Context, FocusHandle, IntoElement, Modifiers, MouseButton, Render, ScrollHandle, SharedString,
    TestAppContext, VisualTestContext, Window, div, point, prelude::*, px,
};

use crate::app::keys;
use crate::parts::button::{Button, Status};
use crate::parts::checkbox::checkbox;
use crate::parts::cut::cut;
use crate::parts::dialog::{Question, modal, question};
use crate::parts::focus::{Borrowed, focus_next, focus_previous, focused_place};
use crate::parts::help::help;
use crate::parts::late::{Late, PATIENCE};
use crate::parts::scroll::{Scroll, smooth_wheel};
use crate::parts::tooltip::{TOOLTIP_DELAY, tooltip_text};
use crate::testing::{dress, frames, keys as press};

/// Buttons in the long area, more than what is visible.
const MANY: usize = 40;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Over {
    Dialog,
    Question,
}

struct Sample {
    focus: FocusHandle,
    opener: FocusHandle,
    scroll: ScrollHandle,
    over: Option<(Over, Borrowed)>,
    is_disabled: bool,
    is_busy: bool,
    is_checked: bool,
    pressed: Vec<SharedString>,
}

impl Sample {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            focus,
            opener: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            over: None,
            is_disabled: false,
            is_busy: false,
            is_checked: false,
            pressed: Vec::new(),
        }
    }

    fn open(&mut self, over: Over, window: &mut Window, cx: &mut Context<Self>) {
        self.over = Some((over, Borrowed::take(window, cx)));
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, borrowed)) = self.over.take() {
            borrowed.give_back(window, cx);
        }
        cx.notify();
    }

    fn press(&mut self, name: impl Into<SharedString>) {
        self.pressed.push(name.into());
    }

    fn button(name: impl Into<SharedString>, cx: &mut Context<Self>) -> Button {
        let name = name.into();
        let pressed = name.clone();
        Button::new(name.clone(), name)
            .on_press(cx.listener(move |sample, _, _, _| sample.press(pressed.clone())))
    }
}

impl Render for Sample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sample = cx.weak_entity();
        let close = move |window: &mut Window, cx: &mut gpui::App| {
            let _ = sample.update(cx, |sample, cx| sample.close(window, cx));
        };
        let sample = cx.weak_entity();
        let accept = move |window: &mut Window, cx: &mut gpui::App| {
            let _ = sample.update(cx, |sample, cx| {
                sample.press("accepted");
                sample.close(window, cx);
            });
        };
        let over = match &self.over {
            Some((Over::Dialog, borrowed)) => {
                let handle = borrowed.handle().clone();
                let panel = div()
                    .id("panel")
                    .debug_selector(|| "panel".into())
                    .size(px(300.0))
                    .child(Self::button("one", cx))
                    .child(Self::button("two", cx));
                Some(modal("A dialog", &handle, panel, close, window, cx))
            }
            Some((Over::Question, borrowed)) => {
                let asked = Question {
                    title: "Stop?".into(),
                    why: None,
                    no: "No".into(),
                    yes: "Yes".into(),
                };
                Some(question(
                    asked,
                    borrowed.handle(),
                    close,
                    accept,
                    window,
                    cx,
                ))
            }
            None => None,
        };
        let rows = (0..MANY).map(|row| {
            div()
                .debug_selector(move || format!("row-{row}"))
                .child(Self::button(format!("row {row}"), cx))
        });
        let area = div().id("area").children(rows);
        div()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_action(|_: &keys::NextControl, window, cx| focus_next(window, cx))
            .on_action(|_: &keys::PreviousControl, window, cx| focus_previous(window, cx))
            .on_action(cx.listener(|sample, _: &keys::GoBack, _, _| sample.press("back")))
            .on_action(cx.listener(|sample, _: &keys::GoForward, _, _| sample.press("forward")))
            .on_action(cx.listener(|sample, _: &keys::NextArea, _, _| sample.press("next")))
            .on_action(cx.listener(|sample, _: &keys::PreviousArea, _, _| sample.press("previous")))
            .on_action(cx.listener(|sample, _: &keys::GoToArea, _, _| sample.press("area")))
            .child(smooth_wheel())
            .child(
                div().debug_selector(|| "opener".into()).child(
                    Button::new("open", "Open")
                        .focus(&self.opener)
                        .on_press(cx.listener(|sample, _, window, cx| {
                            sample.press("open");
                            sample.open(Over::Dialog, window, cx);
                        })),
                ),
            )
            .child(
                div().debug_selector(|| "state".into()).child(
                    Self::button("a longer text", cx)
                        .disabled(self.is_disabled)
                        .status(self.is_busy.then(|| Status::Busy("busy".into()))),
                ),
            )
            .child(checkbox(
                "check",
                "Check",
                self.is_checked,
                cx.listener(|sample, _, _, cx| {
                    sample.is_checked = !sample.is_checked;
                    cx.notify();
                }),
                window,
                cx,
            ))
            .child(Scroll::new("scroll", area).track(&self.scroll).h(px(200.0)))
            .children(over)
    }
}

fn show(cx: &mut TestAppContext) -> (gpui::Entity<Sample>, &mut VisualTestContext) {
    cx.update(|cx| {
        dress(cx);
        keys::bind(cx);
        // A movement takes real time, which a test does not have.
        cx.set_reduce_motion(true);
    });
    cx.add_window_view(Sample::new)
}

fn middle(selector: &'static str, cx: &mut VisualTestContext) -> gpui::Point<gpui::Pixels> {
    cx.debug_bounds(selector).unwrap().center()
}

#[gpui::test]
fn a_button_works_with_the_pointer_and_with_two_keys(cx: &mut TestAppContext) {
    let (sample, cx) = show(cx);
    let place = cx.debug_bounds("state").unwrap().origin + point(px(10.0), px(10.0));
    cx.simulate_click(place, Modifiers::none());
    press("shift-tab tab enter space", cx);
    let name = SharedString::from("a longer text");
    sample.read_with(cx, |sample, _| {
        assert_eq!(sample.pressed, [name.clone(), name.clone(), name]);
    });
}

#[gpui::test]
fn a_button_that_works_or_is_off_cannot_be_pressed(cx: &mut TestAppContext) {
    let (sample, cx) = show(cx);
    let place = cx.debug_bounds("state").unwrap().origin + point(px(10.0), px(10.0));
    let width = cx.debug_bounds("state").unwrap().size.width;
    sample.update(cx, |sample, cx| {
        sample.is_busy = true;
        cx.notify();
    });
    cx.simulate_click(place, Modifiers::none());
    assert_eq!(cx.debug_bounds("state").unwrap().size.width, width);
    sample.update(cx, |sample, cx| {
        (sample.is_busy, sample.is_disabled) = (false, true);
        cx.notify();
    });
    cx.simulate_click(place, Modifiers::none());
    cx.update(|window, cx| {
        let start = sample.read(cx).focus.clone();
        window.focus(&start, cx);
    });
    // The keyboard goes from the first button to the box, without the one that is off.
    press("tab tab space", cx);
    sample.read_with(cx, |sample, _| {
        assert!(sample.pressed.is_empty());
        assert!(sample.is_checked);
    });
}

#[gpui::test]
fn a_dialog_keeps_the_focus_inside_and_gives_it_back(cx: &mut TestAppContext) {
    let (sample, cx) = show(cx);
    press("tab enter", cx);
    press(
        "tab enter tab enter tab enter shift-tab enter shift-tab enter",
        cx,
    );
    let pressed = sample.read_with(cx, |sample, _| sample.pressed.join(" "));
    assert_eq!(pressed, "open one two one two one");
    press("escape", cx);
    cx.update(|window, cx| {
        let sample = sample.read(cx);
        assert!(sample.over.is_none());
        assert!(sample.opener.is_focused(window));
    });
}

#[gpui::test]
fn a_press_outside_closes_a_dialog_and_a_press_inside_does_not(cx: &mut TestAppContext) {
    let (sample, cx) = show(cx);
    press("tab enter", cx);
    let corner = cx.debug_bounds("panel").unwrap().bottom_right() - point(px(9.0), px(9.0));
    cx.simulate_click(corner, Modifiers::none());
    assert!(sample.read_with(cx, |sample, _| sample.over.is_some()));
    // A button is there, but the press does not reach it.
    let place = middle("row-1", cx);
    cx.simulate_click(point(px(10.0), place.y), Modifiers::none());
    sample.read_with(cx, |sample, _| {
        assert!(sample.over.is_none());
        assert_eq!(sample.pressed, ["open"]);
    });
}

#[gpui::test]
fn enter_accepts_a_question_only_until_the_focus_is_on_an_answer(cx: &mut TestAppContext) {
    let (sample, cx) = show(cx);
    let ask = |cx: &mut VisualTestContext| {
        sample.update_in(cx, |sample, window, cx| {
            sample.pressed.clear();
            sample.open(Over::Question, window, cx);
        });
        cx.run_until_parked();
    };
    let is_accepted = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        sample.read_with(cx, |sample, _| {
            (sample.over.is_none(), !sample.pressed.is_empty())
        })
    };
    ask(cx);
    press("enter", cx);
    assert_eq!(is_accepted(cx), (true, true));
    ask(cx);
    press("tab enter", cx);
    assert_eq!(is_accepted(cx), (true, false), "the first answer is no");
    ask(cx);
    press("tab tab enter", cx);
    assert_eq!(is_accepted(cx), (true, true));
    ask(cx);
    press("escape", cx);
    assert_eq!(is_accepted(cx), (true, false));
    ask(cx);
    // The key that opened the question is still down.
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    assert_eq!(is_accepted(cx), (false, false));
}

#[gpui::test]
fn a_control_that_gets_the_focus_becomes_visible(cx: &mut TestAppContext) {
    let (sample, cx) = show(cx);
    let is_visible = |row: &'static str, cx: &mut VisualTestContext| {
        frames(cx);
        let area = sample.read_with(cx, |sample, _| sample.scroll.bounds());
        let row = cx.debug_bounds(row).unwrap();
        row.top() >= area.top() && row.bottom() <= area.bottom()
    };
    assert!(!is_visible("row-39", cx));
    // The last control of the window is the last row.
    press("tab shift-tab", cx);
    assert!(is_visible("row-39", cx));
    press("tab tab tab tab", cx);
    assert!(is_visible("row-0", cx));
}

#[gpui::test]
fn the_keys_scroll_the_area_with_the_focus(cx: &mut TestAppContext) {
    let (sample, cx) = show(cx);
    let scrolled = |cx: &mut VisualTestContext| {
        frames(cx);
        sample.read_with(cx, |sample, _| -f32::from(sample.scroll.offset().y))
    };
    press("end", cx);
    assert_eq!(scrolled(cx), 0.0, "the focus is not in the area");
    let area = sample.read_with(cx, |sample, _| sample.scroll.bounds());
    let beside = point(area.right() - px(30.0), area.center().y);
    cx.simulate_mouse_down(beside, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(beside, MouseButton::Left, Modifiers::none());
    press("pagedown", cx);
    assert_eq!(scrolled(cx), 180.0);
    press("down", cx);
    assert_eq!(scrolled(cx), 228.0);
    press("end", cx);
    let end = sample.read_with(cx, |sample, _| f32::from(sample.scroll.max_offset().y));
    assert_eq!(scrolled(cx), end);
    press("home", cx);
    assert_eq!(scrolled(cx), 0.0);
}

struct Waiting;

impl Render for Waiting {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(help("why", "Because"))
            .child(Late::new("late-1", "Loading"))
    }
}

#[gpui::test]
fn a_page_says_that_it_waits_only_after_a_while(cx: &mut TestAppContext) {
    cx.update(|cx| {
        dress(cx);
        keys::bind(cx);
    });
    let (_, cx) = cx.add_window_view(|_, _| Waiting);
    assert!(cx.debug_bounds("late").is_none());
    cx.executor().advance_clock(PATIENCE);
    cx.run_until_parked();
    assert!(cx.debug_bounds("late").is_some());
}

#[gpui::test]
fn an_explanation_opens_with_the_keyboard(cx: &mut TestAppContext) {
    cx.update(|cx| {
        dress(cx);
        keys::bind(cx);
    });
    let (_, cx) = cx.add_window_view(|_, _| Waiting);
    assert!(cx.debug_bounds("explanation").is_none());
    // Any key makes the keyboard the last thing that the person used.
    press("a", cx);
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("explanation").is_some());
    press("escape", cx);
    assert!(cx.debug_bounds("explanation").is_none());
}

/// A tooltip with one line and one that wraps.
struct Tooltips;

impl Render for Tooltips {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tooltip = |name: &'static str, text: String, cx: &gpui::App| {
            div().absolute().child(
                tooltip_text(Some("A title".into()), text.into(), cx)
                    .debug_selector(|| name.into()),
            )
        };
        div()
            .size_full()
            .child(tooltip("short", "word".to_owned(), cx))
            .child(tooltip("long", "word ".repeat(40), cx))
    }
}

#[gpui::test]
fn the_box_of_a_tooltip_holds_all_its_lines(cx: &mut TestAppContext) {
    cx.update(dress);
    let (_, cx) = cx.add_window_view(|_, _| Tooltips);
    let height =
        |name, cx: &mut VisualTestContext| f32::from(cx.debug_bounds(name).unwrap().size.height);
    let line = 16.0;
    let (short, long) = (height("short", cx), height("long", cx));
    // Two lines, the space inside and the edge.
    assert_eq!(short, 2.0 * line + 14.0);
    let more = (long - short) / line;
    assert!(more >= 4.0 && more.fract() == 0.0, "{more} lines more");
}

/// A window with nothing but a question.
struct Alone(FocusHandle);

impl Render for Alone {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let asked = Question {
            title: "Stop?".into(),
            why: Some("The work is not ready. ".repeat(60).into()),
            no: "No, go on and wait until it is ready".into(),
            yes: "Yes".into(),
        };
        div().size_full().child(smooth_wheel()).child(question(
            asked,
            &self.0,
            |_, _| (),
            |_, _| (),
            window,
            cx,
        ))
    }
}

fn show_alone(cx: &mut TestAppContext) -> (gpui::Entity<Alone>, &mut VisualTestContext) {
    cx.update(|cx| {
        dress(cx);
        keys::bind(cx);
    });
    cx.add_window_view(|window, cx| {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Alone(focus)
    })
}

#[gpui::test]
fn the_keyboard_goes_around_when_a_dialog_has_all_controls(cx: &mut TestAppContext) {
    let (_, cx) = show_alone(cx);
    let mut places = Vec::new();
    for key in ["shift-tab", "shift-tab", "shift-tab", "tab", "tab"] {
        press(key, cx);
        frames(cx);
        places.push(cx.update(|_, cx| focused_place(cx)).unwrap().center());
    }
    let (yes, no) = (places[0], places[1]);
    assert_ne!(yes, no);
    assert_eq!(places, [yes, no, yes, no, yes]);
}

#[gpui::test]
fn the_answers_of_a_long_question_stay_visible(cx: &mut TestAppContext) {
    let (_, cx) = show_alone(cx);
    cx.simulate_resize(gpui::size(px(400.0), px(420.0)));
    frames(cx);
    for _ in 0..2 {
        press("tab", cx);
        frames(cx);
        let answer = cx.update(|_, cx| focused_place(cx)).unwrap();
        assert!(answer.left() >= px(0.0) && answer.right() <= px(400.0));
        assert!(
            answer.top() >= px(0.0) && answer.bottom() <= px(420.0),
            "{answer:?}"
        );
    }
}

#[gpui::test]
fn a_button_that_becomes_disabled_keeps_the_keyboard(cx: &mut TestAppContext) {
    let (sample, cx) = show(cx);
    press("tab tab", cx);
    sample.update(cx, |sample, cx| {
        sample.is_disabled = true;
        cx.notify();
    });
    cx.run_until_parked();
    press("enter", cx);
    press("shift-tab enter", cx);
    let pressed = sample.read_with(cx, |sample, _| sample.pressed.join(" "));
    assert_eq!(pressed, "open", "the tab goes on from the same place");
}

/// Two names in a narrow place.
struct Names;

impl Render for Names {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let name = |id: &'static str, text: String| {
            div()
                .debug_selector(move || id.into())
                .w(px(120.0))
                .child(cut(id, text))
        };
        div()
            .size_full()
            .child(name("short", "Aurora".into()))
            .child(name("long", "Hoteles de la costa ".repeat(4)))
    }
}

#[gpui::test]
fn only_a_name_that_is_cut_has_a_tooltip(cx: &mut TestAppContext) {
    cx.update(dress);
    let (_, cx) = cx.add_window_view(|_, _| Names);
    frames(cx);
    let mut has_tooltip = |name| {
        let place = middle(name, cx);
        cx.simulate_mouse_move(place, None, Modifiers::none());
        cx.executor().advance_clock(TOOLTIP_DELAY * 2);
        cx.run_until_parked();
        cx.debug_bounds("tooltip").is_some()
    };
    assert!(!has_tooltip("short"));
    assert!(has_tooltip("long"));
}

#[gpui::test]
fn the_page_below_a_dialog_stays_as_it_is(cx: &mut TestAppContext) {
    const KEYS: &str = "alt-left alt-right ctrl-tab ctrl-shift-tab alt-2";
    let (sample, cx) = show(cx);
    cx.simulate_keystrokes("tab");
    cx.simulate_keystrokes(KEYS);
    sample.update(cx, |sample, _| {
        assert_eq!(
            std::mem::take(&mut sample.pressed),
            ["back", "forward", "next", "previous", "area"]
        );
    });
    for over in [Over::Dialog, Over::Question] {
        sample.update_in(cx, |sample, window, cx| sample.open(over, window, cx));
        cx.run_until_parked();
        cx.simulate_keystrokes(KEYS);
        sample.update_in(cx, |sample, window, cx| {
            assert!(sample.pressed.is_empty());
            sample.close(window, cx);
        });
    }
}
