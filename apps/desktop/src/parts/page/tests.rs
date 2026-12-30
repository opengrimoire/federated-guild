//! The frame in a window: where its parts are at each width, what stays in sight, and the order for a keyboard and a screen reader.

use gpui::{
    Bounds, Context, FocusHandle, IntoElement, Pixels, Render, ScrollHandle, TestAppContext,
    VisualTestContext, Window, div, point, px, size,
};
use guild_app::Percent;

use super::*;
use crate::app::keys;
use crate::parts::focus::{focus_next, focus_previous};
use crate::parts::said::said;
use crate::testing::{dress, frames, keys as press};
use crate::theme::root;

/// Height of one line of the main column of the sample.
const LINE: f32 = 40.0;

/// What makes the name of a button long. One button still fits in the smallest window, and two do not.
const LONG: &str = "it now";
/// A line that is wider than the side panel.
const LONG_LINE: &str =
    "You have until the second of January at half past three to decide (in three days)";

/// A page with every part of the frame.
struct Sample {
    focus: FocusHandle,
    scroll: ScrollHandle,
    /// How many lines the main column has.
    lines: usize,
    /// Whether the page has its own bar.
    has_bar: bool,
    zoom: Percent,
    /// Whether the buttons and the line are long, as in another language.
    has_long_names: bool,
    pressed: Vec<&'static str>,
}

impl Sample {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            focus,
            scroll: ScrollHandle::new(),
            lines: 3,
            has_bar: false,
            zoom: Percent(100),
            has_long_names: false,
            pressed: Vec::new(),
        }
    }

    /// The text of a button.
    fn text(&self, name: &'static str) -> String {
        if self.has_long_names {
            format!("{name} {LONG}")
        } else {
            name.into()
        }
    }

    fn button(&self, name: &'static str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let button = Button::new(name, self.text(name))
            .on_press(cx.listener(move |sample, _, _, _| sample.pressed.push(name)));
        div().debug_selector(move || name.into()).child(button)
    }

    fn actions(&self, cx: &mut Context<Self>) -> Actions {
        let line = if self.has_long_names {
            LONG_LINE
        } else {
            "Two answers are missing."
        };
        Actions::new()
            .line(line)
            .main(self.button("approve", cx))
            .quiet(self.button("decline", cx))
    }
}

impl Render for Sample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(root(self.zoom)));
        scroll_with(&self.scroll, cx);
        let lines = (0..self.lines).map(|line| div().h(px(LINE)).child(format!("line {line}")));
        let main = div().children(lines).child(self.button("inside", cx));
        let side = Side::new().name("Your decision").child(
            div()
                .debug_selector(|| "rest".into())
                .child(said("The file in use")),
        );
        let page = Page::new(main)
            .back()
            .title("The name of the page")
            .action(self.button("more", cx));
        let page = if self.has_bar {
            page.side(side).bar(self.actions(cx))
        } else {
            page.side(side.actions(self.actions(cx)))
        };
        div()
            .size_full()
            .track_focus(&self.focus)
            .on_action(|_: &keys::NextControl, window, cx| focus_next(window, cx))
            .on_action(|_: &keys::PreviousControl, window, cx| focus_previous(window, cx))
            .on_action(cx.listener(|sample, _: &keys::Back, _, _| sample.pressed.push("back")))
            .child(page)
    }
}

fn show(
    width: f32,
    height: f32,
    cx: &mut TestAppContext,
) -> (gpui::Entity<Sample>, &mut VisualTestContext) {
    cx.update(|cx| {
        dress(cx);
        keys::bind(cx);
        cx.set_reduce_motion(true);
    });
    let (sample, cx) = cx.add_window_view(Sample::new);
    cx.simulate_resize(size(px(width), px(height)));
    cx.run_until_parked();
    (sample, cx)
}

fn change(
    sample: &gpui::Entity<Sample>,
    cx: &mut VisualTestContext,
    change: impl FnOnce(&mut Sample),
) {
    sample.update(cx, |sample, cx| {
        change(sample);
        cx.notify();
    });
    cx.run_until_parked();
}

fn place(selector: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("the page has no {selector}"))
}

/// Left edge and width of a part.
fn across(selector: &'static str, cx: &mut VisualTestContext) -> (f32, f32) {
    let place = place(selector, cx);
    (place.left().into(), place.size.width.into())
}

/// Presses every control from the first one, and gives the names in the order of the keyboard.
fn order_of_the_keyboard(
    sample: &gpui::Entity<Sample>,
    cx: &mut VisualTestContext,
) -> Vec<&'static str> {
    for _ in 0..8 {
        press("tab enter", cx);
    }
    let pressed = sample.read_with(cx, |sample, _| sample.pressed.clone());
    let mut order: Vec<&'static str> = Vec::new();
    for name in pressed {
        if !order.contains(&name) {
            order.push(name);
        }
    }
    order
}

/// The names that a screen reader finds, in the order of reading.
fn order_of_the_reader(cx: &mut VisualTestContext) -> Vec<String> {
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let text = cx.update(|window, _| window.debug_a11y_tree_json());
    let tree: serde_json::Value = serde_json::from_str(&text.unwrap()).unwrap();
    let mut names = Vec::new();
    let mut next = vec![tree["root"].as_str().unwrap().to_owned()];
    while let Some(id) = next.pop() {
        let node = &tree["nodes"][&id];
        // A control has a label, and a text has a value.
        let aria = &node["aria"];
        if let Some(name) = aria["label"].as_str().or(aria["value"].as_str()) {
            names.push(name.to_owned());
        }
        let children = node["children"].as_array().into_iter().flatten().rev();
        next.extend(children.map(|child| child.as_str().unwrap().to_owned()));
    }
    names
}

/// Where each name is in a list, which fails when one is not there.
fn positions(order: &[String], names: [&str; 6]) -> Vec<usize> {
    let position = |name: &str| {
        let found = order.iter().position(|other| other == name);
        found.unwrap_or_else(|| panic!("nobody says {name}: {order:?}"))
    };
    names.into_iter().map(position).collect()
}

#[test]
fn the_layout_changes_at_600_and_at_1000_pixels() {
    assert_eq!(Layout::of(320.0), Layout::Narrow);
    assert_eq!(Layout::of(599.9), Layout::Narrow);
    assert_eq!(Layout::of(600.0), Layout::Middle);
    assert_eq!(Layout::of(999.9), Layout::Middle);
    assert_eq!(Layout::of(1000.0), Layout::Wide);
    assert_eq!(
        [Layout::Narrow, Layout::Middle, Layout::Wide].map(|layout| layout.margin().pixels()),
        [16.0, 24.0, 32.0]
    );
}

#[gpui::test]
fn the_content_is_centered_in_a_wide_window(cx: &mut TestAppContext) {
    let (_, cx) = show(1280.0, 800.0, cx);
    assert_eq!(across("page-head", cx), (104.0, 720.0));
    assert_eq!(across("page-main", cx), (104.0, 720.0));
    assert_eq!(across("page-side", cx), (856.0, 320.0));
    // The panel starts beside the name of the page.
    assert_eq!(place("page-side", cx).top(), place("page-head", cx).top());
    assert_eq!(cx.debug_bounds("page-bar"), None);
    let (side, approve) = (place("page-side", cx), place("approve", cx));
    assert!(side.contains(&approve.center()));
}

#[gpui::test]
fn a_wide_page_without_a_panel_has_its_column_in_the_middle(cx: &mut TestAppContext) {
    cx.update(dress);
    let (_, cx) = cx.add_window_view(|_, _| Alone);
    cx.simulate_resize(size(px(1280.0), px(800.0)));
    cx.run_until_parked();
    assert_eq!(across("page-main", cx), (280.0, 720.0));
    assert_eq!(place("page-main", cx).top(), px(24.0));
}

#[gpui::test]
fn under_1000_pixels_the_panel_becomes_the_bar(cx: &mut TestAppContext) {
    let (_, cx) = show(999.0, 800.0, cx);
    assert_eq!(cx.debug_bounds("page-side"), None);
    let bar = place("page-bar", cx);
    assert_eq!((bar.left(), bar.size.width), (px(0.0), px(999.0)));
    assert_eq!(bar.bottom(), px(800.0));
    for name in ["approve", "decline"] {
        assert!(bar.contains(&place(name, cx).center()), "{name}");
    }
    assert!(place("decline", cx).right() <= place("approve", cx).left());
    // The other lines of the panel come right under the head.
    let (head, rest, main) = (
        place("page-head", cx),
        place("rest", cx),
        place("page-main", cx),
    );
    assert!(head.bottom() <= rest.top() && rest.bottom() <= main.top());
    assert_eq!(across("page-main", cx), (139.5, 720.0));
}

#[gpui::test]
fn the_margins_follow_the_width(cx: &mut TestAppContext) {
    let (_, cx) = show(1000.0, 800.0, cx);
    assert_eq!(across("page-main", cx).0, 32.0);
    assert_eq!(place("page-side", cx).right(), px(968.0));
    cx.simulate_resize(size(px(700.0), px(800.0)));
    cx.run_until_parked();
    assert_eq!(across("page-main", cx), (24.0, 652.0));
    cx.simulate_resize(size(px(599.0), px(800.0)));
    cx.run_until_parked();
    assert_eq!(across("page-main", cx), (16.0, 567.0));
}

#[gpui::test]
fn a_larger_zoom_gives_the_layout_of_a_smaller_window(cx: &mut TestAppContext) {
    let (sample, cx) = show(1280.0, 800.0, cx);
    change(&sample, cx, |sample| sample.zoom = Percent(200));
    assert_eq!(cx.debug_bounds("page-side"), None);
    assert_eq!(across("page-main", cx), (48.0, 1184.0));
    assert_eq!(place("page-bar", cx).bottom(), px(800.0));
}

#[gpui::test]
fn the_bar_is_in_sight_when_the_content_is_longer_than_the_window(cx: &mut TestAppContext) {
    let (sample, cx) = show(800.0, 560.0, cx);
    change(&sample, cx, |sample| sample.lines = 60);
    let bar = place("page-bar", cx);
    assert_eq!(bar.bottom(), px(560.0));
    assert!(place("page-main", cx).size.height > px(560.0));
    assert!(place("inside", cx).top() > bar.bottom());
    // The end of the page comes above the bar, and the bar does not move.
    let end = sample.read_with(cx, |sample, _| sample.scroll.max_offset().y);
    sample.read_with(cx, |sample, _| {
        sample.scroll.set_offset(point(px(0.0), -end));
    });
    cx.update(|window, _| window.refresh());
    frames(cx);
    assert_eq!(place("page-bar", cx), bar);
    assert_eq!(place("page-main", cx).bottom(), bar.top() - px(32.0));
}

#[gpui::test]
fn a_bar_with_little_room_has_its_buttons_under_the_line(cx: &mut TestAppContext) {
    let (_, cx) = show(800.0, 560.0, cx);
    let high = place("page-bar", cx).size.height;
    assert!(place("page-line", cx).right() <= place("decline", cx).left());
    cx.simulate_resize(size(px(320.0), px(560.0)));
    cx.run_until_parked();
    let (bar, text) = (place("page-bar", cx), place("page-line", cx));
    assert!(bar.size.height > high);
    assert_eq!(bar.bottom(), px(560.0));
    for name in ["approve", "decline"] {
        let button = place(name, cx);
        assert!(text.bottom() <= button.top(), "{name}");
        assert!(bar.contains(&button.origin) && bar.contains(&button.bottom_right()));
    }
}

#[gpui::test]
fn nothing_is_wider_than_a_small_window_with_a_large_zoom(cx: &mut TestAppContext) {
    let (sample, cx) = show(480.0, 900.0, cx);
    change(&sample, cx, |sample| sample.zoom = Percent(200));
    for name in ["page-name", "more", "page-main", "page-line", "approve"] {
        let (left, width) = across(name, cx);
        assert!(left >= 32.0 && left + width <= 448.0, "{name}");
    }
}

#[gpui::test]
fn buttons_with_long_names_go_to_more_lines(cx: &mut TestAppContext) {
    let (sample, cx) = show(480.0, 900.0, cx);
    change(&sample, cx, |sample| {
        sample.zoom = Percent(200);
        sample.has_long_names = true;
    });
    for name in ["more", "decline", "approve"] {
        let (left, width) = across(name, cx);
        assert!(
            left >= 32.0 && left + width <= 448.0,
            "{name} from {left} is {width} wide"
        );
    }
    // The two buttons of the bar do not fit in one line, so the main one goes under the quiet one.
    assert!(place("decline", cx).bottom() <= place("approve", cx).top());
    assert!(place("page-name", cx).bottom() <= place("more", cx).top());
}

#[gpui::test]
fn a_long_line_stays_inside_the_side_panel(cx: &mut TestAppContext) {
    let (sample, cx) = show(1280.0, 800.0, cx);
    let short = place("page-line", cx).size.height;
    change(&sample, cx, |sample| sample.has_long_names = true);
    let (side, line) = (place("page-side", cx), place("page-line", cx));
    assert!(line.left() >= side.left() && line.right() <= side.right());
    assert!(line.size.height > short);
}

#[gpui::test]
fn the_side_panel_stays_in_sight_while_the_page_scrolls(cx: &mut TestAppContext) {
    let (sample, cx) = show(1280.0, 800.0, cx);
    change(&sample, cx, |sample| sample.lines = 60);
    let before = place("page-side", cx);
    sample.read_with(cx, |sample, _| {
        sample.scroll.set_offset(point(px(0.0), px(-900.0)));
    });
    cx.update(|window, _| window.refresh());
    frames(cx);
    let after = place("page-side", cx);
    assert_eq!(after.top(), px(24.0));
    assert_eq!((after.left(), after.size), (before.left(), before.size));
    assert!(place("page-head", cx).bottom() < px(0.0));
}

#[gpui::test]
fn the_keyboard_goes_from_the_head_to_the_main_column_the_panel_and_the_bar(
    cx: &mut TestAppContext,
) {
    let (sample, cx) = show(1280.0, 800.0, cx);
    assert_eq!(
        order_of_the_keyboard(&sample, cx),
        ["back", "more", "inside", "approve", "decline"]
    );
    let (sample, cx) = show(800.0, 560.0, cx);
    assert_eq!(
        order_of_the_keyboard(&sample, cx),
        ["back", "more", "inside", "decline", "approve"]
    );
    let (sample, cx) = show(1280.0, 800.0, cx);
    change(&sample, cx, |sample| sample.has_bar = true);
    assert_eq!(
        order_of_the_keyboard(&sample, cx),
        ["back", "more", "inside", "decline", "approve"]
    );
    assert!(place("page-side", cx).contains(&place("rest", cx).center()));
}

#[gpui::test]
fn a_screen_reader_reads_the_head_the_main_column_the_panel_and_the_bar(cx: &mut TestAppContext) {
    let (_, cx) = show(1280.0, 800.0, cx);
    let wide = [
        "The name of the page",
        "more",
        "inside",
        "Your decision",
        "Two answers are missing.",
        "approve",
    ];
    let order = positions(&order_of_the_reader(cx), wide);
    assert!(order.is_sorted(), "{order:?}");
    cx.simulate_resize(size(px(800.0), px(560.0)));
    cx.run_until_parked();
    let narrow = [
        "The name of the page",
        "more",
        "The file in use",
        "inside",
        "Two answers are missing.",
        "approve",
    ];
    let order = positions(&order_of_the_reader(cx), narrow);
    assert!(order.is_sorted(), "{order:?}");
}

/// A page with only a main column.
struct Alone;

impl Render for Alone {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(Page::new(div().h(px(LINE))))
    }
}
