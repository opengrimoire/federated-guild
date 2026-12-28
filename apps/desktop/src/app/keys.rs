//! The keys that work in the whole window.

use gpui::{App, KeyBinding, actions};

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
    ]
);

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
    ]);
}
