//! The question before the window closes.

use guild_app::Situation;

use super::*;

fn asks(cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds("yes").is_some()
}

fn is_closed(cx: &VisualTestContext) -> bool {
    cx.windows().is_empty()
}

#[gpui::test]
fn the_window_closes_at_once_when_no_study_needs_this_computer(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Empty, cx);
    assert!(cx.simulate_close());
    cx.simulate_keystrokes("ctrl-w");
    assert!(is_closed(cx));
}

#[gpui::test]
fn the_window_closes_at_once_while_the_data_is_not_open(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Loading, cx);
    assert!(cx.simulate_close());
    cx.simulate_keystrokes("ctrl-q");
    assert!(is_closed(cx));
}

#[gpui::test]
fn the_window_asks_while_a_study_needs_this_computer(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    go_to("Groups", cx);
    let before = cx.update(|window, cx| window.focused(cx));
    // The system asks, for example after a press on the button of its own title bar.
    assert!(!cx.simulate_close());
    frames(cx);
    assert!(asks(cx));
    let said = spoken(cx);
    assert!(said.contains("A study needs this computer"));
    assert!(said.contains("your numbers can stay out of the result"));
    // A second try changes nothing, and the keys of the app do not work below the question.
    assert!(!cx.simulate_close());
    press_keys("ctrl-w alt-3", cx);
    assert!(asks(cx) && !is_closed(cx));
    // To go back is no answer.
    press_keys("escape", cx);
    assert!(!asks(cx) && !is_closed(cx));
    assert_eq!(cx.update(|window, cx| window.focused(cx)), before);
    // The main answer keeps the app, with Enter or with a press.
    press_keys("ctrl-w", cx);
    assert!(asks(cx));
    press_keys("enter", cx);
    assert!(!asks(cx) && !is_closed(cx));
    press_keys("ctrl-q", cx);
    press("yes", cx);
    assert!(!asks(cx) && !is_closed(cx));
    // The other answer closes the window.
    press_keys("ctrl-w", cx);
    press("no", cx);
    assert!(is_closed(cx));
}

#[gpui::test]
fn the_question_ends_with_the_studies_that_need_this_computer(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    assert!(!cx.simulate_close());
    press_keys("escape", cx);
    change(cx, |overview| {
        for study in &mut overview.studies {
            if matches!(study.situation, Situation::Approved | Situation::Running) {
                study.situation = Situation::Done;
            }
        }
    });
    assert!(cx.simulate_close());
}
