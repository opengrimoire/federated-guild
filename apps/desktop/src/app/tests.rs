use gpui::{TestAppContext, VisualTestContext, px, size};

use super::*;
use crate::testing::Folder;
use crate::work::Engine;

/// The window with a real core.
fn open<'a>(
    folder: &Folder,
    cx: &'a mut TestAppContext,
) -> (Engine, Entity<Shell>, &'a mut VisualTestContext) {
    let engine = folder.engine();
    // The core works on its own threads.
    cx.executor().allow_parking();
    cx.update(|cx| {
        cx.set_global(engine.work());
        choices::start(cx);
        keys::bind(cx);
    });
    let (shell, cx) = cx.add_window_view(Shell::new);
    (engine, shell, cx)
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
