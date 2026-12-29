use gpui::{ClipboardItem, Modifiers, TestAppContext, VisualTestContext, point, px, size};
use guild_app::Fault;

use super::*;
use crate::scenes::{Example, Start};
use crate::testing::{Folder, frames, keys as press_keys};
use crate::work::{Engine, Work};

mod cases;
mod closing;
mod copies;
mod entering;
mod existing;
mod file;
mod findings;
mod groups;
mod history;
mod joins;
mod manage;
mod news;
mod path;
mod propose;
mod result;
mod settings;
mod sources;
mod studies;
mod study;

/// The window with a real core.
fn open<'a>(
    folder: &Folder,
    cx: &'a mut TestAppContext,
) -> (Engine, Entity<Shell>, &'a mut VisualTestContext) {
    let engine = folder.engine();
    let (shell, cx) = window(&engine, cx);
    (engine, shell, cx)
}

/// The window of a core that runs.
fn window<'a>(
    engine: &Engine,
    cx: &'a mut TestAppContext,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    // The core works on its own threads.
    cx.executor().allow_parking();
    cx.update(|cx| {
        cx.set_global(engine.work());
        choices::start(cx);
        keys::bind(cx);
        crate::parts::bind(cx);
    });
    cx.add_window_view(Shell::new)
}

fn saved(folder: &Folder) -> guild_app::Preferences {
    let engine = folder.engine();
    let saved = engine.work().preferences();
    engine.close();
    saved
}

#[gpui::test]
fn the_window_keeps_its_place_when_it_is_still(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (engine, _, cx) = open(&folder, cx);
    cx.simulate_resize(size(px(1000.0), px(700.0)));
    cx.simulate_resize(size(px(1100.0), px(720.0)));
    cx.executor().advance_clock(STILL / 2);
    cx.update(|_, cx| assert_eq!(choices::choices(cx).window, None));
    cx.executor().advance_clock(STILL);
    cx.run_until_parked();
    engine.close();
    let place = saved(&folder).window.unwrap();
    assert_eq!((place.width, place.height), (1100, 720));
}

#[gpui::test]
fn the_window_keeps_its_place_when_it_closes(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (engine, _, cx) = open(&folder, cx);
    cx.simulate_resize(size(px(900.0), px(600.0)));
    cx.simulate_keystrokes("ctrl-w");
    engine.close();
    let place = saved(&folder).window.unwrap();
    assert_eq!((place.width, place.height), (900, 600));
}

#[gpui::test]
fn the_keys_change_the_zoom_and_the_theme(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let (engine, _, cx) = open(&folder, cx);
    let now = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| (choices::choices(cx).zoom, choices::choices(cx).theme))
    };
    cx.simulate_keystrokes("ctrl-= ctrl-= ctrl--");
    assert_eq!(now(cx).0, Percent(110));
    cx.simulate_keystrokes("ctrl-0 ctrl-shift-l");
    assert_eq!(now(cx), (Percent(100), Theme::Dark));
    cx.simulate_keystrokes("ctrl-shift-l");
    assert_eq!(now(cx).1, Theme::Light);
    engine.close();
}

/// The window with an example.
fn example(start: Start, cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    let example = Example::new(start, guild_app::Preferences::default());
    with_core(example, cx)
}

/// The window with this example core.
fn with_core(example: Example, cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    cx.update(|cx| {
        cx.set_global(Work::example(example).unwrap());
        choices::start(cx);
        keys::bind(cx);
        crate::parts::bind(cx);
    });
    let (shell, cx) = cx.add_window_view(Shell::new);
    cx.simulate_resize(size(px(1280.0), px(800.0)));
    (shell, cx)
}

/// Puts a text in the control with the focus, as a person does with a message.
fn paste(text: &str, cx: &mut VisualTestContext) {
    cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
    press_keys("ctrl-v", cx);
}

fn press(button: &'static str, cx: &mut VisualTestContext) {
    let place = cx.debug_bounds(button);
    let place = place.unwrap_or_else(|| panic!("no button {button}"));
    cx.simulate_click(place.center(), Modifiers::default());
}

/// Everything that a screen reader gets now, and with it all texts of the controls.
fn spoken(cx: &mut VisualTestContext) -> String {
    cx.simulate_accessibility_activation();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    cx.update(|window, _| window.debug_a11y_tree_json())
        .unwrap()
}

/// Goes to a control with the keyboard, by the name that a screen reader says.
fn go_to(name: &str, cx: &mut VisualTestContext) {
    for _ in 0..40 {
        press_keys("tab", cx);
        let tree: serde_json::Value = serde_json::from_str(&spoken(cx)).unwrap();
        let focus = tree["gpui_focus"].as_str().unwrap_or_default();
        if tree["nodes"][focus]["aria"]["label"] == name {
            return;
        }
    }
    panic!("no way to {name}: {}", spoken(cx));
}

fn view_of(shell: &Entity<Shell>, cx: &VisualTestContext) -> View {
    shell.read_with(cx, |shell, _| shell.route.view())
}

/// Changes what the example knows, as news from a server do.
fn change(cx: &mut VisualTestContext, change: impl FnOnce(&mut guild_app::Overview)) {
    cx.update(|_, cx| cx.global::<Work>().change(change));
    cx.run_until_parked();
}

#[gpui::test]
fn the_keys_and_the_mouse_go_to_each_place(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    let mut after = |names: &'static str, view: View| {
        cx.simulate_keystrokes(names);
        assert_eq!(view_of(&shell, cx), view, "after {names}");
    };
    after("alt-3", View::History);
    after("ctrl-tab", View::Studies);
    after("ctrl-shift-tab", View::History);
    after("ctrl-pageup", View::Groups);
    after("alt-left", View::History);
    after("alt-left alt-left", View::History);
    after("alt-right", View::Studies);
    after("alt-1", View::Studies);
    let button = |direction| MouseButton::Navigate(direction);
    let middle = point(px(600.0), px(400.0));
    let mut press = |direction, view: View| {
        cx.simulate_mouse_down(middle, button(direction), Modifiers::default());
        cx.simulate_mouse_up(middle, button(direction), Modifiers::default());
        assert_eq!(view_of(&shell, cx), view);
    };
    press(NavigationDirection::Back, View::History);
    press(NavigationDirection::Forward, View::Studies);
}

#[gpui::test]
fn a_press_on_a_tab_opens_its_area(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    let groups = cx.debug_bounds("area-1").unwrap();
    cx.simulate_click(groups.center(), Modifiers::default());
    assert_eq!(view_of(&shell, cx), View::Groups);
    // The keyboard goes on from there.
    press_keys("tab enter", cx);
    assert_eq!(view_of(&shell, cx), View::History);
}

#[gpui::test]
fn only_a_server_with_a_problem_has_a_line(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    assert!(cx.debug_bounds("trouble-0").is_none());
    let mut cx = cx.new_app();
    let (_, cx) = example(Start::Offline, &mut cx);
    assert!(cx.debug_bounds("trouble-0").is_some());
    assert!(cx.debug_bounds("trouble-1").is_none());
}

#[gpui::test]
fn the_data_opens_after_another_try(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::FaultOnce(Fault::Keyring), cx);
    let is_ready = |cx: &VisualTestContext| {
        shell.read_with(cx, |shell, cx| {
            shell.desk.read(cx).overview().ready().is_some()
        })
    };
    assert!(!is_ready(cx));
    let again = cx.debug_bounds("try-again").unwrap();
    cx.simulate_click(again.center(), Modifiers::default());
    assert!(is_ready(cx));
    // The button is gone, and the keys still work.
    cx.simulate_keystrokes("alt-2");
    assert_eq!(view_of(&shell, cx), View::Groups);
}

#[gpui::test]
fn a_long_wait_says_what_it_can_be(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Loading, cx);
    let is_slow =
        |cx: &VisualTestContext| shell.read_with(cx, |shell, cx| shell.desk.read(cx).is_slow());
    cx.executor().advance_clock(Duration::from_secs(1));
    assert!(cx.debug_bounds("late").is_some());
    assert!(!is_slow(cx));
    cx.executor().advance_clock(Duration::from_secs(4));
    assert!(is_slow(cx));
}

#[gpui::test]
fn escape_leaves_a_step_but_not_an_area(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    cx.simulate_keystrokes("alt-2");
    shell.update(cx, |shell, cx| shell.open(View::Create, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    assert_eq!(view_of(&shell, cx), View::Groups);
    cx.simulate_keystrokes("escape");
    assert_eq!(view_of(&shell, cx), View::Groups);
}
