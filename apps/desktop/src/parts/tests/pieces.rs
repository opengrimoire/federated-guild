//! The parts that a page is made of: what a keyboard does with them, what a screen reader gets, and their narrow form.

use gpui::{
    Bounds, Context, FocusHandle, IntoElement, Modifiers, Pixels, Render, ScrollHandle,
    SharedString, TestAppContext, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use serde_json::Value;

use crate::app::keys;
use crate::parts::button::Button;
use crate::parts::empty::empty;
use crate::parts::focus::{focus_next, focus_previous};
use crate::parts::fold::{Fold, Folds};
use crate::parts::help::help;
use crate::parts::marker::{Kind, marker};
use crate::parts::notice::notice;
use crate::parts::page::{Layout, scroll_with};
use crate::parts::scroll::Scroll;
use crate::parts::setting::setting;
use crate::parts::steps::Steps;
use crate::parts::switch::switch;
use crate::testing::{dress, frames, keys as press};

/// Height of the detail of each row.
const DETAIL: f32 = 300.0;
/// Height of what is after the rows, so that the page can scroll.
const REST: f32 = 1200.0;
/// What the help says.
const HELP: &str = "Use it when the file has thousands and the study asks for units.";
/// An answer that needs more than one line in a narrow window.
const LONG: &str = "At most 48 numbers in 2 parts leave, each one hidden in a sum";
/// The widths of a wide and of a narrow window.
const WIDE: f32 = 900.0;
const NARROW: f32 = 340.0;
/// The height of the window.
const HEIGHT: f32 = 1000.0;
/// The height of a window that has no room for a long text.
const LOW: f32 = 320.0;

/// A page with each part.
struct Pieces {
    focus: FocusHandle,
    scroll: ScrollHandle,
    folds: Folds<usize>,
    help: SharedString,
    is_on: bool,
    pressed: Vec<String>,
}

impl Pieces {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            focus,
            scroll: ScrollHandle::new(),
            folds: Folds::new(Some(0)),
            help: HELP.into(),
            is_on: false,
            pressed: Vec::new(),
        }
    }

    fn button(name: &'static str, cx: &mut Context<Self>) -> Button {
        Button::new(name, name)
            .on_press(cx.listener(move |page, _, _, _| page.pressed.push(name.into())))
    }

    fn folds(&self, cx: &mut Context<Self>) -> Vec<Fold> {
        let rows = [
            ("first", "First", "One"),
            ("second", "Second", "Two"),
            ("third", "Third", LONG),
        ];
        let rows = rows.into_iter().enumerate();
        rows.map(|(at, (id, label, answer))| {
            let detail = self.folds.is_open(&at).then(|| div().h(px(DETAIL)));
            Fold::new(id, label)
                .answer(answer)
                .detail(detail)
                .of(&self.folds)
                .on_press(cx.listener(move |page, event, _, cx| {
                    page.folds.press(at, event, cx);
                    cx.notify();
                }))
        })
        .collect()
    }
}

impl Render for Pieces {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        scroll_with(&self.scroll, cx);
        let is_wide = Layout::in_window(window) != Layout::Narrow;
        let toggle = switch(
            "switch",
            "Smooth scrolling",
            self.is_on,
            cx.listener(|page, _, _, cx| {
                page.is_on = !page.is_on;
                cx.notify();
            }),
            window,
            cx,
        );
        let go = cx.listener(|page, step: &usize, _, _| page.pressed.push(format!("step {step}")));
        let take = cx.listener(|page, way: &usize, _, _| page.pressed.push(format!("way {way}")));
        let process = ["Decide", "Wait for the others", "Calculate", "Result"];
        let area = div()
            .id("area")
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .child(help("help", self.help.clone()))
            .children(self.folds(cx))
            .child(Steps::new("process", process, 1))
            .child(
                Steps::new("places", ["File", "Columns", "Rows"], 0)
                    .on_go(move |step, window, cx| go(&step, window, cx)),
            )
            .child(
                Steps::new("ways", ["By hand", "From a file"], 1)
                    .on_go(move |way, window, cx| take(&way, window, cx)),
            )
            .child(marker(Kind::NeedsYou, "Needs your decision", cx))
            .child(setting(
                "Smooth scrolling",
                "The wheel moves the page little by little.",
                toggle,
                is_wide,
                cx,
            ))
            .child(notice(
                "This computer has the only key of your organization.",
                Self::button("copy", cx),
                cx,
            ))
            .child(empty(
                "No studies yet.",
                Some(Self::button("propose", cx)),
                cx,
            ))
            .child(div().flex_none().h(px(REST)));
        div()
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_action(|_: &keys::NextControl, window, cx| focus_next(window, cx))
            .on_action(|_: &keys::PreviousControl, window, cx| focus_previous(window, cx))
            .on_action(cx.listener(|page, _: &keys::Back, _, _| page.pressed.push("back".into())))
            .child(Scroll::new("page", area).track(&self.scroll))
    }
}

fn show(width: f32, cx: &mut TestAppContext) -> (gpui::Entity<Pieces>, &mut VisualTestContext) {
    cx.update(|cx| {
        dress(cx);
        keys::bind(cx);
        cx.set_reduce_motion(true);
    });
    let (page, cx) = cx.add_window_view(Pieces::new);
    cx.simulate_resize(size(px(width), px(HEIGHT)));
    cx.run_until_parked();
    (page, cx)
}

fn place(selector: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("the page has no {selector}"))
}

fn is_shown(selector: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.run_until_parked();
    cx.debug_bounds(selector).is_some()
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let middle = place(selector, cx).center();
    cx.simulate_click(middle, Modifiers::none());
    cx.run_until_parked();
}

/// What the buttons and the steps of the page did, in their order.
fn pressed(page: &gpui::Entity<Pieces>, cx: &mut VisualTestContext) -> Vec<String> {
    page.read_with(cx, |page, _| page.pressed.clone())
}

/// What a screen reader gets about the part with a name.
fn heard(name: &str, cx: &mut VisualTestContext) -> Vec<Value> {
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let text = cx.update(|window, _| window.debug_a11y_tree_json());
    let tree: Value = serde_json::from_str(&text.unwrap()).unwrap();
    let nodes = tree["nodes"].as_object().unwrap().values();
    let named = nodes.filter(|node| {
        let aria = &node["aria"];
        aria["label"].as_str().or(aria["value"].as_str()) == Some(name)
    });
    named.map(|node| node["aria"].clone()).collect()
}

/// The only part with a name and a role.
fn heard_as(name: &str, role: &str, cx: &mut VisualTestContext) -> Value {
    let mut found = heard(name, cx);
    found.retain(|aria| aria["role"] == role);
    assert_eq!(found.len(), 1, "one {role} says {name}: {found:?}");
    found.remove(0)
}

#[gpui::test]
fn a_help_opens_with_a_press_and_with_two_keys(cx: &mut TestAppContext) {
    let (page, cx) = show(WIDE, cx);
    assert!(!is_shown("help-text", cx));
    click("help", cx);
    assert!(is_shown("help-text", cx), "a press opens the text");
    press("escape", cx);
    assert!(!is_shown("help-text", cx), "escape closes it");
    assert!(pressed(&page, cx).is_empty(), "and the page stays");
    press("escape", cx);
    assert_eq!(pressed(&page, cx), ["back"], "a closed help keeps no key");
    press("enter", cx);
    assert!(is_shown("help-text", cx), "the mark has the keyboard");
    press("enter", cx);
    assert!(!is_shown("help-text", cx));
    press("space", cx);
    assert!(is_shown("help-text", cx));
    press("tab", cx);
    assert!(
        !is_shown("help-text", cx),
        "the text leaves with the keyboard"
    );
    press("shift-tab", cx);
    assert!(!is_shown("help-text", cx), "and does not come back alone");
}

#[gpui::test]
fn a_help_text_higher_than_the_window_scrolls_with_the_keys(cx: &mut TestAppContext) {
    let (page, cx) = show(NARROW, cx);
    page.update(cx, |page, cx| {
        page.help = HELP.repeat(30).into();
        cx.notify();
    });
    cx.simulate_resize(size(px(NARROW), px(LOW)));
    cx.run_until_parked();
    click("help", cx);
    let (text, lines) = (place("help-text", cx), place("help-lines", cx));
    assert!(
        text.top() >= px(0.0) && text.bottom() <= px(LOW),
        "{text:?}"
    );
    assert!(text.left() >= px(0.0) && text.right() <= px(NARROW));
    assert!(lines.size.height > text.size.height, "the text needs more");
    press("end", cx);
    frames(cx);
    let end = place("help-lines", cx);
    assert!(end.bottom() <= text.bottom(), "the last line is in sight");
    assert_eq!(
        page.read_with(cx, |page, _| page.scroll.offset().y),
        px(0.0)
    );
    press("home", cx);
    frames(cx);
    assert_eq!(place("help-lines", cx).top(), lines.top());
    assert!(is_shown("help-text", cx), "the keys leave it open");
}

#[gpui::test]
fn a_press_outside_closes_a_help(cx: &mut TestAppContext) {
    let (page, cx) = show(WIDE, cx);
    click("help", cx);
    assert!(is_shown("help-text", cx));
    click("copy", cx);
    assert!(!is_shown("help-text", cx));
    assert!(pressed(&page, cx).is_empty(), "the press only closes");
}

#[gpui::test]
fn a_screen_reader_gets_the_text_of_a_help(cx: &mut TestAppContext) {
    let (_, cx) = show(WIDE, cx);
    let mark = heard_as("Help", "Button", cx);
    assert_eq!(mark["description"], HELP);
    assert_eq!(mark["expanded"], false);
    click("help", cx);
    assert_eq!(heard_as("Help", "Button", cx)["expanded"], true);
}

#[gpui::test]
fn a_fold_opens_with_a_press_and_with_two_keys(cx: &mut TestAppContext) {
    let (_, cx) = show(WIDE, cx);
    assert!(is_shown("first-detail", cx));
    click("second", cx);
    assert!(is_shown("second-detail", cx));
    assert!(!is_shown("first-detail", cx), "one row is open at a time");
    press("enter", cx);
    assert!(!is_shown("second-detail", cx), "the row has the keyboard");
    press("space", cx);
    assert!(is_shown("second-detail", cx));
    press("tab enter", cx);
    assert!(is_shown("third-detail", cx));
    assert!(!is_shown("second-detail", cx));
}

#[gpui::test]
fn a_screen_reader_gets_a_fold_as_a_heading_with_a_button(cx: &mut TestAppContext) {
    let (_, cx) = show(WIDE, cx);
    assert_eq!(heard_as("Second", "Heading", cx)["level"], 3);
    assert_eq!(heard_as("Second, Two", "Button", cx)["expanded"], false);
    assert_eq!(heard_as("First, One", "Button", cx)["expanded"], true);
    click("second", cx);
    assert_eq!(heard_as("Second, Two", "Button", cx)["expanded"], true);
    assert_eq!(heard_as("First, One", "Button", cx)["expanded"], false);
}

#[gpui::test]
fn the_pressed_row_stays_when_a_row_above_closes(cx: &mut TestAppContext) {
    let (page, cx) = show(WIDE, cx);
    let scroll = page.read_with(cx, |page, _| page.scroll.clone());
    // The page is far enough down for the height of a detail.
    scroll.set_offset(point(px(0.0), px(-DETAIL - 60.0)));
    cx.update(|window, _| window.refresh());
    frames(cx);
    let before = place("second", cx);
    click("second", cx);
    frames(cx);
    assert!(!is_shown("first-detail", cx));
    assert_eq!(
        place("second", cx),
        before,
        "after a press with the pointer"
    );
    // The press moved the page up. A person scrolls down again.
    scroll.set_offset(point(px(0.0), px(-DETAIL - 60.0)));
    cx.update(|window, _| window.refresh());
    press("tab", cx);
    frames(cx);
    let before = place("third", cx);
    press("enter", cx);
    frames(cx);
    assert!(!is_shown("second-detail", cx));
    assert_eq!(place("third", cx), before, "after a press with a key");
    // A row that closes below the pressed one moves nothing.
    let offset = scroll.offset();
    press("shift-tab enter", cx);
    frames(cx);
    assert!(is_shown("second-detail", cx));
    assert_eq!(scroll.offset(), offset);
}

#[gpui::test]
fn the_answer_of_a_fold_goes_under_its_label_and_stays_whole(cx: &mut TestAppContext) {
    let (_, cx) = show(WIDE, cx);
    let (row, answer) = (place("third", cx), place("third-answer", cx));
    assert!(answer.left() > row.left() + px(160.0), "beside the label");
    let line = answer.size.height;
    cx.simulate_resize(size(px(NARROW), px(HEIGHT)));
    cx.run_until_parked();
    let (row, answer) = (place("third", cx), place("third-answer", cx));
    assert!(answer.left() < row.left() + px(40.0), "under the label");
    assert!(answer.right() <= px(NARROW), "inside the window");
    assert!(answer.size.height > line, "on more lines, not cut");
}

#[gpui::test]
fn a_screen_reader_hears_the_step_and_its_place(cx: &mut TestAppContext) {
    let (_, cx) = show(WIDE, cx);
    heard_as("Step 2 of 4: Wait for the others", "List", cx);
    let step = heard_as("Wait for the others", "ListItem", cx);
    assert_eq!(step["position_in_set"], 2);
    assert_eq!(step["size_of_set"], 4);
    heard_as("Step 1 of 3: File", "Group", cx);
    assert_eq!(heard_as("Rows", "Button", cx)["position_in_set"], 3);
}

#[gpui::test]
fn a_step_that_is_a_button_works_with_the_pointer_and_the_keyboard(cx: &mut TestAppContext) {
    let (page, cx) = show(WIDE, cx);
    click("places-2", cx);
    press("enter shift-tab space", cx);
    assert_eq!(pressed(&page, cx), ["step 2", "step 2", "step 1"]);
    // A step of a process that only shows where a person is takes no press and no key.
    click("process-2", cx);
    assert_eq!(pressed(&page, cx).len(), 3);
}

#[gpui::test]
fn two_groups_of_steps_in_one_place_keep_their_own_keyboard(cx: &mut TestAppContext) {
    let (page, cx) = show(WIDE, cx);
    click("places-0", cx);
    press("enter", cx);
    click("ways-0", cx);
    press("enter", cx);
    assert_eq!(pressed(&page, cx), ["step 0", "step 0", "way 0", "way 0"]);
}

#[gpui::test]
fn a_screen_reader_hears_which_step_that_is_a_button_is_the_one_of_now(cx: &mut TestAppContext) {
    let (_, cx) = show(WIDE, cx);
    assert_eq!(heard_as("File", "Button", cx)["selected"], true);
    assert_eq!(heard_as("Rows", "Button", cx)["selected"], false);
}

#[gpui::test]
fn steps_go_to_the_next_line_in_a_narrow_window(cx: &mut TestAppContext) {
    let (_, cx) = show(WIDE, cx);
    let (first, last) = (place("process-0", cx), place("process-3", cx));
    assert_eq!(first.top(), last.top(), "one line with enough room");
    cx.simulate_resize(size(px(NARROW), px(HEIGHT)));
    cx.run_until_parked();
    let (first, last) = (place("process-0", cx), place("process-3", cx));
    assert!(last.top() >= first.bottom());
    for step in ["process-0", "process-1", "process-2", "process-3"] {
        assert!(place(step, cx).right() <= px(NARROW), "{step} is inside");
    }
}

#[gpui::test]
fn a_marker_says_its_word(cx: &mut TestAppContext) {
    let (_, cx) = show(WIDE, cx);
    assert_eq!(heard("Needs your decision", cx).len(), 1);
}

#[gpui::test]
fn the_button_of_a_notice_goes_under_its_text(cx: &mut TestAppContext) {
    let (page, cx) = show(WIDE, cx);
    let text = "This computer has the only key of your organization.";
    assert_eq!(heard(text, cx).len(), 1);
    let wide = place("copy", cx);
    assert!(wide.right() > px(WIDE - 60.0), "at the right");
    cx.simulate_resize(size(px(NARROW), px(HEIGHT)));
    cx.run_until_parked();
    let narrow = place("copy", cx);
    assert!(narrow.top() > wide.top(), "under the text");
    assert!(narrow.right() <= px(NARROW));
    click("copy", cx);
    assert_eq!(pressed(&page, cx), ["copy"]);
}

#[gpui::test]
fn the_control_of_a_setting_goes_under_its_name(cx: &mut TestAppContext) {
    let (page, cx) = show(WIDE, cx);
    let wide = place("switch", cx);
    assert!(wide.right() > px(WIDE - 60.0), "at the right");
    cx.simulate_resize(size(px(NARROW), px(HEIGHT)));
    cx.run_until_parked();
    let narrow = place("switch", cx);
    assert!(narrow.left() < px(60.0), "at the left, under the name");
    click("switch", cx);
    assert!(page.read_with(cx, |page, _| page.is_on));
}

#[gpui::test]
fn an_empty_list_says_one_line_and_has_one_button(cx: &mut TestAppContext) {
    let (page, cx) = show(WIDE, cx);
    assert_eq!(heard("No studies yet.", cx).len(), 1);
    click("propose", cx);
    assert_eq!(pressed(&page, cx), ["propose"]);
}
