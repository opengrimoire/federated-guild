//! The keys that work in the whole window.

use gpui::{Action, App, KeyBinding, actions};

actions!(
    guild,
    [
        NextControl,
        PreviousControl,
        ToggleTheme,
        OpenSettings,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        CloseApp,
        Back,
        GoBack,
        GoForward,
        NextArea,
        PreviousArea,
    ]
);

/// How far a key scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Top,
    Bottom,
}

/// Scrolls the area that has the focus.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = guild, no_json)]
pub struct ScrollBy(pub Step);

/// Goes to the area of a tab, counted from zero.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = guild, no_json)]
pub struct GoToArea(pub usize);

/// Connects the keys with their actions.
pub fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", NextControl, None),
        KeyBinding::new("shift-tab", PreviousControl, None),
        KeyBinding::new("ctrl-shift-l", ToggleTheme, None),
        KeyBinding::new("ctrl-,", OpenSettings, None),
        KeyBinding::new("ctrl-=", ZoomIn, None),
        KeyBinding::new("ctrl-+", ZoomIn, None),
        KeyBinding::new("ctrl-shift-=", ZoomIn, None),
        KeyBinding::new("ctrl--", ZoomOut, None),
        KeyBinding::new("ctrl-0", ZoomReset, None),
        KeyBinding::new("ctrl-w", CloseApp, None),
        KeyBinding::new("ctrl-q", CloseApp, None),
        KeyBinding::new("escape", Back, None),
        KeyBinding::new("alt-left", GoBack, None),
        KeyBinding::new("alt-right", GoForward, None),
        KeyBinding::new("ctrl-tab", NextArea, None),
        KeyBinding::new("ctrl-pagedown", NextArea, None),
        KeyBinding::new("ctrl-shift-tab", PreviousArea, None),
        KeyBinding::new("ctrl-pageup", PreviousArea, None),
        KeyBinding::new("alt-1", GoToArea(0), None),
        KeyBinding::new("alt-2", GoToArea(1), None),
        KeyBinding::new("alt-3", GoToArea(2), None),
        KeyBinding::new("up", ScrollBy(Step::Up), None),
        KeyBinding::new("down", ScrollBy(Step::Down), None),
        KeyBinding::new("left", ScrollBy(Step::Left), None),
        KeyBinding::new("right", ScrollBy(Step::Right), None),
        KeyBinding::new("pageup", ScrollBy(Step::PageUp), None),
        KeyBinding::new("pagedown", ScrollBy(Step::PageDown), None),
        KeyBinding::new("home", ScrollBy(Step::Top), None),
        KeyBinding::new("end", ScrollBy(Step::Bottom), None),
    ]);
}
