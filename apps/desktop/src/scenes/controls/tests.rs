//! Each control with only the keyboard, and the lists with the pointer too.

use gpui::{Bounds, Focusable, Modifiers, MouseButton, Pixels, TestAppContext, VisualTestContext};

use guild_app::Percent;

use super::*;
use crate::app::keys;
use crate::parts::focus::focused_place;
use crate::testing::{dress, frames, keys as press};

/// The page with all controls, in a window that shows all of it.
fn page(cx: &mut TestAppContext) -> (Entity<Controls>, &mut VisualTestContext) {
    cx.update(|cx| {
        dress(cx);
        keys::bind(cx);
        crate::parts::bind(cx);
    });
    let (page, cx) = cx.add_window_view(Controls::new);
    cx.simulate_resize(gpui::size(gpui::px(1280.0), gpui::px(1600.0)));
    cx.run_until_parked();
    (page, cx)
}

/// Gives the keyboard to the control after a field, as a tab does.
fn go_after(field: &Entity<Field>, tabs: usize, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let focus = field.focus_handle(cx);
        window.focus(&focus, cx);
    });
    for _ in 0..tabs {
        press("tab", cx);
    }
}

/// The tabs from the sentence until each control.
const ROW: usize = 3;
const PERIOD: usize = 4;
const DECIMALS: usize = 5;
const COMBINE: usize = 6;
const MORE: usize = 7;

fn go(page: &Entity<Controls>, tabs: usize, cx: &mut VisualTestContext) {
    let sentence = page.read_with(cx, |page, _| page.sentence.clone());
    go_after(&sentence, tabs, cx);
}

fn list(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    cx.run_until_parked();
    cx.debug_bounds("list")
}

fn read<T>(
    page: &Entity<Controls>,
    cx: &mut VisualTestContext,
    read: impl FnOnce(&Controls) -> T,
) -> T {
    page.read_with(cx, |page, _| read(page))
}

fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.read_from_clipboard().and_then(|item| item.text())
}

#[gpui::test]
fn a_select_works_with_the_keyboard(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    go(&page, ROW, cx);
    assert!(list(cx).is_none());
    press("enter", cx);
    assert!(
        list(cx).is_some(),
        "enter opens the list and chooses nothing"
    );
    assert_eq!(read(&page, cx, |page| page.row), None);
    press("down enter", cx);
    assert!(list(cx).is_none());
    assert_eq!(read(&page, cx, |page| page.row), Some(1));
    // The control has the keyboard again. The list starts at the value and goes around.
    press("down down down down enter", cx);
    assert_eq!(read(&page, cx, |page| page.row), Some(0));
    press("space end space", cx);
    assert_eq!(read(&page, cx, |page| page.row), Some(3));
}

#[gpui::test]
fn a_select_closes_without_a_choice(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    go(&page, ROW, cx);
    for key in ["up escape", "up tab", "up shift-tab"] {
        press(key, cx);
        assert!(list(cx).is_none(), "{key}");
    }
    press("up enter", cx);
    assert_eq!(
        read(&page, cx, |page| page.row),
        Some(0),
        "the focus came back"
    );
}

#[gpui::test]
fn nobody_can_choose_what_is_not_possible(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    go(&page, ROW, cx);
    press("down down down enter", cx);
    assert!(
        list(cx).is_some(),
        "the list stays open and shows the reason"
    );
    assert_eq!(read(&page, cx, |page| page.row), None);
    press("escape", cx);
    assert!(list(cx).is_none());
}

#[gpui::test]
fn letters_find_a_choice(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    go(&page, ROW, cx);
    press("down", cx);
    cx.simulate_input("one n");
    press("enter", cx);
    assert_eq!(read(&page, cx, |page| page.row), Some(1));
}

#[gpui::test]
fn a_long_list_has_a_search(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    go(&page, PERIOD, cx);
    press("down", cx);
    let before = list(cx).unwrap();
    cx.simulate_input("march 2021");
    let after = list(cx).unwrap();
    assert!(after.size.height < before.size.height);
    press("enter", cx);
    let period = read(&page, cx, |page| page.period);
    assert_eq!(period.to_string(), "2021-03");
    // It opens on the value, and nothing found chooses nothing.
    press("down down enter", cx);
    let period = read(&page, cx, |page| page.period);
    assert_eq!(period.to_string(), "2021-02");
    press("down", cx);
    cx.simulate_input("xyz");
    press("enter", cx);
    assert!(list(cx).is_some());
    press("escape", cx);
    assert!(list(cx).is_none());
    assert_eq!(read(&page, cx, |page| page.period).to_string(), "2021-02");
}

#[gpui::test]
fn the_pointer_chooses_and_closes(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    go(&page, DECIMALS, cx);
    press("down", cx);
    let line = cx.debug_bounds("line-4").unwrap();
    cx.simulate_click(line.center(), Modifiers::default());
    assert!(list(cx).is_none());
    assert_eq!(read(&page, cx, |page| page.decimals), 4);
    press("down", cx);
    let menu = list(cx).unwrap();
    let outside = menu.bottom_right() + gpui::point(gpui::px(20.0), gpui::px(20.0));
    cx.simulate_mouse_down(outside, MouseButton::Left, Modifiers::default());
    assert!(list(cx).is_none());
    // The focus came back, and the list opens on the value.
    press("down down enter", cx);
    assert_eq!(read(&page, cx, |page| page.decimals), 5);
}

#[gpui::test]
fn a_list_stays_in_a_small_window(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    for (width, height) in [(480.0, 400.0), (800.0, 560.0), (1280.0, 300.0)] {
        cx.simulate_resize(gpui::size(gpui::px(width), gpui::px(height)));
        for control in [ROW, PERIOD, DECIMALS, MORE] {
            go(&page, control, cx);
            frames(cx);
            press("down", cx);
            let menu = list(cx).unwrap();
            assert!(
                menu.left() >= gpui::px(0.0) && menu.top() >= gpui::px(0.0),
                "{menu:?}"
            );
            assert!(menu.right() <= gpui::px(width), "{menu:?} in {width}");
            assert!(menu.bottom() <= gpui::px(height), "{menu:?} in {height}");
            press("escape", cx);
        }
    }
}

#[gpui::test]
fn a_menu_works_with_the_keyboard(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    go(&page, MORE, cx);
    press("down down enter", cx);
    assert!(list(cx).is_none());
    assert_eq!(read(&page, cx, |page| page.done.clone()), "Save a copy");
    press("enter enter", cx);
    assert_eq!(read(&page, cx, |page| page.done.clone()), "Withdraw");
    press("space up enter", cx);
    assert!(list(cx).is_some(), "the reason stays visible");
}

#[gpui::test]
fn the_arrows_choose_in_a_segmented_choice(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    go(&page, COMBINE, cx);
    let mut after = |key| {
        press(key, cx);
        read(&page, cx, |page| page.combine)
    };
    assert_eq!(after("right"), 1);
    assert_eq!(after("down"), 2);
    assert_eq!(after("right"), 0);
    assert_eq!(after("left"), 2);
    let value = cx.debug_bounds("value-1").unwrap();
    cx.simulate_click(value.center(), Modifiers::default());
    assert_eq!(read(&page, cx, |page| page.combine), 1);
}

#[gpui::test]
fn a_text_to_copy_goes_to_the_clipboard(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    go(&page, 2, cx);
    press("enter", cx);
    let copied = clipboard(cx).unwrap();
    assert!(copied.starts_with("guild1q7x4"));
    assert_eq!(copied.len(), 246);
    let is_copied = |cx: &mut VisualTestContext| {
        cx.simulate_accessibility_activation();
        cx.run_until_parked();
        let tree = cx.update(|window, _| window.debug_a11y_tree_json());
        tree.unwrap().contains("Copied")
    };
    assert!(is_copied(cx), "a screen reader says it");
}

#[gpui::test]
fn a_table_gives_its_cells(cx: &mut TestAppContext) {
    let (_, cx) = page(cx);
    let cell = cx.debug_bounds("cell-1-2").unwrap();
    cx.simulate_click(cell.center(), Modifiers::default());
    press("ctrl-c", cx);
    assert_eq!(clipboard(cx).as_deref(), Some("1,011.3"));
    press("down ctrl-c", cx);
    let note = clipboard(cx).unwrap();
    assert_eq!(note, "Too few organizations sent numbers.");
    press("down right ctrl-c", cx);
    assert_eq!(clipboard(cx).as_deref(), Some("+168.3"), "the column stays");
}

#[gpui::test]
fn the_columns_of_a_table_line_up(cx: &mut TestAppContext) {
    let (_, cx) = page(cx);
    let mut bounds = |name| cx.debug_bounds(name).unwrap();
    for (one, other) in [("cell-0-1", "cell-1-1"), ("cell-0-6", "cell-3-6")] {
        let (one, other) = (bounds(one), bounds(other));
        assert_eq!(one.left(), other.left());
        assert_eq!(one.right(), other.right());
    }
    let (note, whole) = (bounds("cell-2-1"), bounds("cell-0-6"));
    assert_eq!(
        note.right(),
        whole.right(),
        "a short row uses the whole width"
    );
}

#[gpui::test]
fn a_narrow_table_shows_the_chosen_cell(cx: &mut TestAppContext) {
    let (_, cx) = page(cx);
    cx.simulate_resize(gpui::size(gpui::px(480.0), gpui::px(1600.0)));
    let cell = cx.debug_bounds("cell-0-0").unwrap();
    cx.simulate_click(cell.center(), Modifiers::default());
    press("right right right right right right", cx);
    frames(cx);
    let last = cx.debug_bounds("cell-0-6").unwrap();
    assert!(last.right() <= gpui::px(480.0), "{last:?}");
    press("left left left left left left", cx);
    frames(cx);
    let first = cx.debug_bounds("cell-0-0").unwrap();
    assert!(first.left() >= gpui::px(0.0), "{first:?}");
}

#[gpui::test]
fn a_field_a_list_and_a_button_have_the_same_height(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    for size in [100, 130] {
        cx.update(|window, _| {
            crate::theme::set_text_size(Percent(size));
            window.refresh();
        });
        let (nights, sentence) =
            page.read_with(cx, |page, _| (page.nights.clone(), page.sentence.clone()));
        let heights = [(&nights, 0), (&sentence, ROW), (&sentence, MORE)].map(|(field, tabs)| {
            go_after(field, tabs, cx);
            frames(cx);
            cx.update(|_, cx| focused_place(cx)).unwrap().size.height
        });
        assert_eq!(heights[0], heights[1], "field and list at {size}");
        assert_eq!(heights[1], heights[2], "list and button at {size}");
    }
}

#[gpui::test]
fn the_wheel_over_a_narrow_table_moves_the_page_and_not_the_columns(cx: &mut TestAppContext) {
    let (_, cx) = page(cx);
    cx.simulate_resize(gpui::size(gpui::px(480.0), gpui::px(1600.0)));
    frames(cx);
    let left = |cx: &mut VisualTestContext| cx.debug_bounds("cell-0-0").unwrap().left();
    let before = left(cx);
    let position = cx.debug_bounds("cell-0-0").unwrap().center();
    for _ in 0..3 {
        cx.simulate_event(gpui::ScrollEvent {
            position,
            delta: gpui::ScrollDelta::Lines(gpui::point(0.0, -3.0)),
            ..Default::default()
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        frames(cx);
    }
    assert_eq!(left(cx), before);
}

#[gpui::test]
fn a_press_in_a_list_leaves_the_letters_in_its_search(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    go(&page, PERIOD, cx);
    press("down", cx);
    let menu = list(cx).unwrap();
    // The edge of the list is not a line.
    let edge = gpui::point(menu.center().x, menu.bottom() - gpui::px(3.0));
    cx.simulate_mouse_down(edge, MouseButton::Left, Modifiers::default());
    assert!(list(cx).is_some());
    cx.simulate_input("march 2021");
    press("enter", cx);
    let period = read(&page, cx, |page| page.period);
    assert_eq!(period.to_string(), "2021-03");
}

#[gpui::test]
fn a_second_copy_is_news_again(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    go(&page, 2, cx);
    let is_said = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        let tree = cx.update(|window, _| window.debug_a11y_tree_json());
        tree.unwrap().contains("Copied")
    };
    cx.simulate_accessibility_activation();
    for _ in 0..2 {
        assert!(!is_said(cx));
        press("enter", cx);
        assert!(is_said(cx));
        cx.executor().advance_clock(crate::parts::recent::WHILE);
    }
    assert!(!is_said(cx));
}
