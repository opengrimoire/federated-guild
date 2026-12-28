//! The focus of the keyboard: a control that gets it becomes visible, and what opens over the window gives it back.

use gpui::{
    App, Bounds, ElementId, FocusHandle, Global, IntoElement, WeakFocusHandle, Window, canvas,
    prelude::*,
};

/// The next control that has the focus and is drawn has to become visible.
#[derive(Default)]
struct Reveal(bool);

impl Global for Reveal {}

/// The focus of a control that no view keeps. It lives as long as the control.
pub fn own_focus(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state((id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
        .tab_index(0)
        .tab_stop(true)
}

/// Makes the control with the focus visible, if the areas around it scroll.
pub fn reveal(cx: &mut App) {
    cx.default_global::<Reveal>().0 = true;
    cx.refresh_windows();
}

/// Tells the areas that scroll where a control is, when it just got the focus. It is a child of the control.
pub fn place_of(focus: &FocusHandle) -> impl IntoElement + use<> {
    let focus = focus.clone();
    canvas(
        move |place: Bounds<gpui::Pixels>, window, cx| {
            #[cfg(test)]
            if focus.is_focused(window) {
                cx.set_global(Place(place));
            }
            if focus.is_focused(window) && std::mem::take(&mut cx.default_global::<Reveal>().0) {
                window.request_autoscroll(place);
            }
        },
        |_, (), _, _| (),
    )
    .absolute()
    .inset_0()
}

/// Where the control with the focus is.
#[cfg(test)]
struct Place(Bounds<gpui::Pixels>);

#[cfg(test)]
impl Global for Place {}

/// Where the control with the focus was in the frames since the last call.
#[cfg(test)]
pub fn focused_place(cx: &mut App) -> Option<Bounds<gpui::Pixels>> {
    cx.has_global::<Place>()
        .then(|| cx.remove_global::<Place>().0)
}

/// Moves the focus to the next control.
pub fn focus_next(window: &mut Window, cx: &mut App) {
    window.focus_next(cx);
    reveal(cx);
}

/// Moves the focus to the control before.
pub fn focus_previous(window: &mut Window, cx: &mut App) {
    window.focus_prev(cx);
    reveal(cx);
}

/// Moves the focus to the next control inside an element, and starts again after the last one.
pub fn focus_next_inside(area: &FocusHandle, window: &mut Window, cx: &mut App) {
    if area.contains_focused(window, cx) {
        window.focus_next(cx);
    }
    if !area.contains_focused(window, cx) {
        window.focus(area, cx);
        window.focus_next(cx);
    }
    // Nothing inside takes the focus.
    if !area.contains_focused(window, cx) {
        window.focus(area, cx);
    }
    reveal(cx);
}

/// Moves the focus to the control before inside an element, and starts again from the last one.
pub fn focus_previous_inside(area: &FocusHandle, window: &mut Window, cx: &mut App) {
    if !area.is_focused(window) && area.contains_focused(window, cx) {
        window.focus_prev(cx);
        if area.contains_focused(window, cx) && !area.is_focused(window) {
            return reveal(cx);
        }
    }
    // The last control is the one from which the next one is outside.
    window.focus(area, cx);
    let mut last = area.clone();
    let mut first = None;
    loop {
        window.focus_next(cx);
        let next = window.focused(cx).filter(|next| {
            // Without a control outside, the first one comes after the last one.
            *next != last
                && next != area
                && first.as_ref() != Some(next)
                && area.contains(next, window)
        });
        let Some(next) = next else {
            break;
        };
        first.get_or_insert_with(|| next.clone());
        last = next;
    }
    window.focus(&last, cx);
    reveal(cx);
}

/// The focus of something that opens over the window, such as a dialog or a menu.
pub struct Borrowed {
    focus: FocusHandle,
    before: Option<WeakFocusHandle>,
}

impl Borrowed {
    /// Takes the focus and remembers who had it.
    pub fn take(window: &mut Window, cx: &mut App) -> Self {
        let before = window.focused(cx).map(|before| before.downgrade());
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self { focus, before }
    }

    /// The focus of what opened.
    pub fn handle(&self) -> &FocusHandle {
        &self.focus
    }

    /// Gives the focus back. A press can have put it on something else already, and then it stays there.
    pub fn give_back(self, window: &mut Window, cx: &mut App) {
        let is_elsewhere = window.focused(cx).is_some() && !self.focus.contains_focused(window, cx);
        if is_elsewhere {
            return;
        }
        if let Some(before) = self.before.and_then(|before| before.upgrade()) {
            window.focus(&before, cx);
        }
    }
}
