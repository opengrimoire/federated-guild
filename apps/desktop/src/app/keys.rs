//! The keys that work in the whole window.

use gpui::{Action, App, KeyBinding, actions};

actions!(
    guild,
    [
        NextControl,
        PreviousControl,
        ToggleTheme,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        CloseApp,
        Back,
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

/// Connects the keys with their actions.
pub fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", NextControl, None),
        KeyBinding::new("shift-tab", PreviousControl, None),
        KeyBinding::new("ctrl-shift-l", ToggleTheme, None),
        KeyBinding::new("ctrl-=", ZoomIn, None),
        KeyBinding::new("ctrl-+", ZoomIn, None),
        KeyBinding::new("ctrl-shift-=", ZoomIn, None),
        KeyBinding::new("ctrl--", ZoomOut, None),
        KeyBinding::new("ctrl-0", ZoomReset, None),
        KeyBinding::new("ctrl-w", CloseApp, None),
        KeyBinding::new("ctrl-q", CloseApp, None),
        KeyBinding::new("escape", Back, None),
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
