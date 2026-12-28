//! The choices of the person: how the app looks, its language and what it may do. They have an effect at once, and the core keeps them.

use gpui::{App, Global, Window, WindowAppearance, px};
use guild_app::{Preferences, Setting};

use crate::texts;
use crate::theme;
use crate::work::Work;

/// What the person chose.
struct Choices {
    now: Preferences,
    /// The file did not take the last choice. It works until the app closes.
    is_unsaved: bool,
}

impl Global for Choices {}

/// Reads the choices and applies them, before there is a window.
pub fn start(cx: &mut App) {
    let now = cx.global::<Work>().preferences();
    let appearance = cx.window_appearance();
    cx.set_global(Choices {
        now,
        is_unsaved: false,
    });
    apply(appearance, cx);
}

/// What the person chose.
pub fn choices(cx: &App) -> &Preferences {
    &cx.global::<Choices>().now
}

/// Tells whether the file did not take the last choice.
pub fn is_unsaved(cx: &App) -> bool {
    cx.global::<Choices>().is_unsaved
}

/// Changes one choice, shows it and saves it.
pub fn choose(setting: Setting, appearance: WindowAppearance, cx: &mut App) {
    cx.global_mut::<Choices>().now.choose(setting);
    // The place of the window changes nothing that a person sees.
    if !matches!(setting, Setting::Window(_)) {
        apply(appearance, cx);
    }
    let saved = cx.global::<Work>().save(setting);
    cx.spawn(async move |cx| {
        let is_unsaved = saved.await.is_err();
        cx.update(|cx| {
            let choices = cx.global_mut::<Choices>();
            if choices.is_unsaved != is_unsaved {
                choices.is_unsaved = is_unsaved;
                cx.refresh_windows();
            }
        });
    })
    .detach();
}

fn apply(appearance: WindowAppearance, cx: &mut App) {
    theme::apply(choices(cx).theme, appearance, cx);
    texts::apply(choices(cx).language, cx);
    cx.set_reduce_motion(!choices(cx).motion);
}

/// Follows the theme of the system. Each window does it once.
pub fn follow_system(window: &Window) {
    window
        .observe_window_appearance(|window, cx| apply(window.appearance(), cx))
        .detach();
}

/// Sets the sizes of the next frame.
pub fn set_sizes(window: &mut Window, cx: &App) {
    let choices = choices(cx);
    theme::set_text_size(choices.text_size);
    window.set_rem_size(px(theme::root(choices.zoom) * cx.text_scale_factor()));
}

#[cfg(test)]
mod tests;
