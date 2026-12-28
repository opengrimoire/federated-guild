//! The window and what is always in it.

mod bar;
pub mod choices;
pub mod keys;
pub mod place;

use std::time::Duration;

use gpui::{
    App, Context, Entity, FocusHandle, IntoElement, Render, Role, Subscription, Task, Window, div,
    prelude::*,
};
use guild_app::{Percent, Setting, Theme, WindowPlace};

use crate::APP_NAME;
use crate::assets::FONT;
use crate::parts::focus::{focus_next, focus_previous};
use crate::parts::frame::frame;
use crate::parts::scroll::smooth_wheel;
use crate::parts::style::TextStyles;
use crate::theme::{ZOOMS, is_dark, larger, nearest, smaller, theme};
use crate::work::{Desk, Loaded};

/// How long the window stays still before the app keeps its place.
const STILL: Duration = Duration::from_millis(500);

/// The content of the window.
pub struct Shell {
    desk: Entity<Desk>,
    focus: FocusHandle,
    /// Where the window is, or was before it filled the screen.
    place: WindowPlace,
    keeping: Option<Task<()>>,
    _changes: [Subscription; 3],
}

impl Shell {
    /// Opens the data and shows it when it is here.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        choices::follow_system(window);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let desk = cx.new(Desk::new);
        let changes = [
            cx.observe(&desk, |_, _, cx| cx.notify()),
            cx.observe_window_bounds(window, Self::keep_place_later),
            // The part with the focus can disappear, but the keys of the app still work.
            cx.on_focus_lost(window, |shell, window, cx| {
                let near = window.focus_lost_restore_target(cx);
                window.focus(near.as_ref().unwrap_or(&shell.focus), cx);
            }),
        ];
        let shell = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            // Without a shell there is no place to keep, and the window still closes.
            let _ = shell.update(cx, |shell, cx| shell.keep_place(window, cx));
            true
        });
        let saved = choices::choices(cx).window;
        Self {
            desk,
            focus,
            place: saved.unwrap_or_else(|| place::now(window.window_bounds(), None)),
            keeping: None,
            _changes: changes,
        }
    }

    /// Waits until the window is still. While it moves, X11 can say a size before it says that the window fills the screen.
    fn keep_place_later(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keeping = Some(cx.spawn_in(window, async move |shell, cx| {
            cx.background_executor().timer(STILL).await;
            // The window can be closed already.
            let _ = shell.update_in(cx, |shell, window, cx| shell.keep_place(window, cx));
        }));
    }

    /// Saves the place of the window, if it is another one.
    fn keep_place(&mut self, window: &Window, cx: &mut App) {
        self.place = place::now(window.window_bounds(), Some(self.place));
        if choices::choices(cx).window != Some(self.place) {
            choices::choose(Setting::Window(self.place), window.appearance(), cx);
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_place(window, cx);
        window.remove_window();
    }
}

/// Changes the zoom to another level.
fn zoom(next: fn(Percent, &[Percent]) -> Percent, window: &Window, cx: &mut App) {
    let now = nearest(choices::choices(cx).zoom, ZOOMS);
    let zoom = Setting::Zoom(next(now, ZOOMS));
    choices::choose(zoom, window.appearance(), cx);
}

/// Changes to the theme that is not visible now.
fn toggle_theme(window: &Window, cx: &mut App) {
    let next = if is_dark(choices::choices(cx).theme, window.appearance()) {
        Theme::Light
    } else {
        Theme::Dark
    };
    choices::choose(Setting::Theme(next), window.appearance(), cx);
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        choices::set_sizes(window, cx);
        let overview = self.desk.read(cx).overview();
        let groups = overview.ready().map(|overview| {
            let groups = overview.groups.iter();
            div().children(groups.map(|group| div().child(group.name.clone())))
        });
        let fault = match overview {
            Loaded::Fault(fault) => Some(format!("{fault:?}")),
            Loaded::Waiting | Loaded::Ready(_) => None,
        };
        let content = div()
            .id("main")
            .role(Role::Main)
            .children(groups)
            .children(fault.map(|fault| {
                div()
                    .id("fault")
                    .child(fault)
                    .on_click(cx.listener(|shell, _, _, cx| {
                        shell.desk.update(cx, Desk::try_again);
                    }))
            }));
        let inside = div()
            .id("app")
            .role(Role::Window)
            .aria_label(APP_NAME)
            .track_focus(&self.focus)
            .on_action(cx.listener(|shell, _: &keys::CloseApp, window, cx| {
                shell.close(window, cx);
            }))
            .on_action(|_: &keys::NextControl, window, cx| focus_next(window, cx))
            .on_action(|_: &keys::PreviousControl, window, cx| focus_previous(window, cx))
            .on_action(|_: &keys::ToggleTheme, window, cx| toggle_theme(window, cx))
            .on_action(|_: &keys::ZoomIn, window, cx| zoom(larger, window, cx))
            .on_action(|_: &keys::ZoomOut, window, cx| zoom(smaller, window, cx))
            .on_action(|_: &keys::ZoomReset, window, cx| {
                zoom(|_, _| Percent::default(), window, cx);
            })
            .size_full()
            .flex()
            .flex_col()
            .font_family(FONT)
            .body()
            .text_color(theme(cx).text)
            .child(smooth_wheel())
            .child(bar::bar(window, cx))
            .child(bar::page(content, window, cx));
        frame(inside, window, cx)
    }
}

#[cfg(test)]
mod tests;
