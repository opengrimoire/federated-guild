//! The list that a control opens, with its keys. The select and the menu use it.

use std::rc::Rc;

use gpui::{
    App, Context, Div, ElementId, Entity, Focusable, FontWeight, KeyDownEvent, ParentElement, Role,
    ScrollHandle, SharedString, Stateful, Styled, Subscription, Window, div, prelude::*,
};

use crate::app::keys::{Back, NextControl, PreviousControl, ScrollBy, Step};
use crate::assets::Icon;
use crate::parts::cut::cut;
use crate::parts::disabled::says_disabled;
use crate::parts::field::{self, Field, FieldEvent, TextField};
use crate::parts::focus::Borrowed;
use crate::parts::icon::icon;
use crate::parts::news::silent_news;
use crate::parts::options::{FirstLetters, after, contains};
use crate::parts::popup::{EDGE, Side, popup};
use crate::parts::scroll::{Scroll, stop_scrolling};
use crate::parts::style::{SMALL_CONTROL, TextStyles};
use crate::texts::{common, language};
use crate::theme::{theme, u};

/// Largest width of a note below a name.
const NOTE_WIDTH: f32 = 288.0;
/// Height of the place to search.
const SEARCH: f32 = 36.0;

/// What a list is for a screen reader.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It chooses one of several values.
    Choice,
    /// It does something.
    Actions,
}

/// One line of the list.
#[derive(Clone)]
pub struct Line {
    pub label: SharedString,
    pub note: Option<SharedString>,
    /// Why it does nothing now.
    pub unavailable: Option<SharedString>,
    /// It is the current value.
    pub is_chosen: bool,
}

/// What a list needs while it is open.
struct Open {
    borrowed: Borrowed,
    /// The line that the next key chooses, counted between the visible ones.
    active: Option<usize>,
    letters: FirstLetters,
    search: Option<(Entity<Field>, Subscription)>,
    scroll: ScrollHandle,
}

/// The list of a control. It is closed most of the time.
#[derive(Default)]
pub struct List {
    open: Option<Open>,
}

/// What happens with a line.
pub type Choose = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The lines of a list, and what a person can do with them.
#[derive(Clone, Copy)]
pub struct Lines<'a> {
    pub all: &'a [Line],
    pub choose: &'a Choose,
}

impl List {
    /// The list of a control that no view keeps.
    pub fn of(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<Self> {
        window.use_keyed_state((id.clone(), "list"), cx, |_, _| Self::default())
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Opens the list on a line and gives it the keyboard.
    pub fn open(
        &mut self,
        active: Option<usize>,
        searches: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_open() {
            return;
        }
        stop_scrolling(cx);
        let borrowed = Borrowed::take(window, cx);
        let scroll = ScrollHandle::new();
        if let Some(active) = active {
            scroll.scroll_to_item(active);
        }
        let search = searches.then(|| {
            let field = cx.new(|cx| Field::new(field::Lines::One, None, window, cx));
            window.focus(&field.focus_handle(cx), cx);
            let changes = cx.subscribe(&field, |list, _, event, cx| {
                if let (FieldEvent::Changed, Some(open)) = (event, &mut list.open) {
                    open.active = Some(0);
                    open.scroll.scroll_to_item(0);
                    cx.notify();
                }
            });
            (field, changes)
        });
        self.open = Some(Open {
            borrowed,
            active,
            letters: FirstLetters::default(),
            search,
            scroll,
        });
        cx.notify();
    }

    /// Closes the list and gives the keyboard back.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.open.take() {
            open.borrowed.give_back(window, cx);
            cx.notify();
        }
    }

    /// The positions of the lines that the search leaves.
    fn visible(&self, lines: &[Line], cx: &App) -> Vec<usize> {
        let search = self.open.as_ref().and_then(|open| open.search.as_ref());
        let written = search.map_or("", |(field, _)| field.read(cx).text());
        (0..lines.len())
            .filter(|&line| contains(&lines[line].label, written))
            .collect()
    }

    fn go(&mut self, to: Option<usize>, cx: &mut Context<Self>) {
        if let (Some(open), Some(to)) = (&mut self.open, to) {
            open.active = Some(to);
            open.scroll.scroll_to_item(to);
            cx.notify();
        }
    }

    fn on_step(&mut self, step: Step, count: usize, cx: &mut Context<Self>) {
        let active = self.open.as_ref().and_then(|open| open.active);
        self.go(after(step, active, count), cx);
    }

    /// Finds a line by its first letters. It answers whether the key was a letter of a name.
    fn on_letter(&mut self, letter: &str, labels: &[SharedString], cx: &mut Context<Self>) -> bool {
        let now = cx.background_executor().now();
        let Some(open) = &mut self.open else {
            return false;
        };
        if open.search.is_some() || !open.letters.accepts(letter, now) {
            return false;
        }
        let labels = labels.iter().map(SharedString::as_str);
        let found = open.letters.find(letter, labels, open.active, now);
        self.go(found, cx);
        true
    }
}

/// The open list below its control. The control needs a relative position.
pub fn show(
    list: &Entity<List>,
    kind: Kind,
    label: SharedString,
    Lines { all: lines, choose }: Lines<'_>,
    side: Side,
    window: &Window,
    cx: &App,
) -> Option<Div> {
    let state = list.read(cx);
    let open = state.open.as_ref()?;
    let visible = state.visible(lines, cx);
    let active = open.active.filter(|&active| active < visible.len());
    let choose = chooser(list, lines, choose);
    let rows = visible.iter().enumerate().map(|(row, &line)| {
        let choose = choose.clone();
        let hovered = list.downgrade();
        let is_active = active == Some(row);
        let is_unavailable = lines[line].unavailable.is_some();
        let row_view = line_view(kind, &lines[line], is_active, cx)
            .id(("line", line))
            .debug_selector(move || format!("line-{line}"))
            .role(match kind {
                Kind::Choice => Role::ListBoxOption,
                Kind::Actions => Role::MenuItem,
            })
            .aria_position_in_set(row + 1)
            .aria_size_of_set(visible.len())
            .when(is_active, |row| row.aria_active_descendant())
            .on_mouse_move(move |_, _, cx| {
                // The list can close before the pointer moves.
                let _ = hovered.update(cx, |list, cx| {
                    if let Some(open) = &mut list.open
                        && open.active != Some(row)
                    {
                        open.active = Some(row);
                        cx.notify();
                    }
                });
            })
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                choose(line, window, cx);
            });
        says_disabled(row_view, is_unavailable)
    });
    let area = div().id("lines").flex().flex_col().children(rows);
    let scroll = Scroll::new("scroll", area)
        .track(&open.scroll)
        .inset(0.0)
        .outside(EDGE)
        .floating()
        .without_focus();
    let count = visible.len();
    let role = match kind {
        Kind::Choice => Role::ListBox,
        Kind::Actions => Role::Menu,
    };
    let colors = theme(cx);
    let menu = div()
        .id("list")
        .debug_selector(|| "list".into())
        .aria_label(label.clone())
        .track_focus(open.borrowed.handle())
        // A press between the lines leaves the focus where the letters go.
        .on_any_mouse_down(|_, window, _| window.prevent_default())
        .note()
        .map(|menu| keys(menu, list, lines, &visible, active, choose));
    let menu = match &open.search {
        None => menu.role(role).child(scroll),
        // The field has the keyboard, so a screen reader hears the active line as news.
        Some((field, _)) => menu
            .role(Role::Dialog)
            .child(search_view(field, cx))
            .child(
                div()
                    .id("found")
                    .role(role)
                    .aria_label(label)
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .child(scroll),
            )
            .when(count == 0, |menu| {
                menu.child(
                    div()
                        .px(u(8.0))
                        .py(u(6.0))
                        .text_color(colors.text_2)
                        .child(common::nothing_found(language(cx))),
                )
            })
            .child(silent_news(
                "active",
                active.map_or_else(
                    || common::nothing_found(language(cx)).into(),
                    |row| lines[visible[row]].label.clone(),
                ),
            )),
    };
    let closed = list.downgrade();
    let close = move |window: &mut Window, cx: &mut App| {
        let _ = closed.update(cx, |list, cx| list.close(window, cx));
    };
    Some(popup(menu, side, close, window, cx))
}

/// Closes the list and does what a line says, if it is possible now.
fn chooser(list: &Entity<List>, lines: &[Line], choose: &Choose) -> Choose {
    let list = list.downgrade();
    let choose = choose.clone();
    let is_possible: Vec<bool> = lines
        .iter()
        .map(|line| line.unavailable.is_none())
        .collect();
    Rc::new(move |line, window, cx| {
        if is_possible.get(line) != Some(&true) {
            return;
        }
        let _ = list.update(cx, |list, cx| list.close(window, cx));
        choose(line, window, cx);
    })
}

/// The keys of the open list.
fn keys(
    menu: Stateful<Div>,
    list: &Entity<List>,
    lines: &[Line],
    visible: &[usize],
    active: Option<usize>,
    choose: Choose,
) -> Stateful<Div> {
    let count = visible.len();
    let labels: Vec<SharedString> = visible
        .iter()
        .map(|&line| lines[line].label.clone())
        .collect();
    let chosen = active.map(|row| visible[row]);
    let [stepped, back, next, previous, lettered] = std::array::from_fn(|_| list.downgrade());
    menu.on_action(move |action: &ScrollBy, _, cx| {
        let _ = stepped.update(cx, |list, cx| list.on_step(action.0, count, cx));
    })
    .on_action(move |_: &Back, window, cx| {
        let _ = back.update(cx, |list, cx| list.close(window, cx));
    })
    .on_action(move |_: &NextControl, window, cx| {
        let _ = next.update(cx, |list, cx| list.close(window, cx));
    })
    .on_action(move |_: &PreviousControl, window, cx| {
        let _ = previous.update(cx, |list, cx| list.close(window, cx));
    })
    .on_key_down(move |event: &KeyDownEvent, window, cx| {
        let pressed = &event.keystroke;
        if pressed.modifiers.control || pressed.modifiers.alt || pressed.modifiers.platform {
            return;
        }
        let letter = pressed.key_char.as_deref().unwrap_or_default();
        let is_letter = lettered
            .update(cx, |list, cx| list.on_letter(letter, &labels, cx))
            .unwrap_or(false);
        if is_letter {
            return cx.stop_propagation();
        }
        // In the place to search, a space is a part of the text.
        let is_choice = match pressed.key.as_str() {
            "enter" => true,
            "space" => lettered
                .read_with(cx, |list, _| {
                    list.open.as_ref().is_some_and(|open| open.search.is_none())
                })
                .unwrap_or(false),
            _ => false,
        };
        // A key that was already down opened the list.
        if is_choice && !event.is_held {
            cx.stop_propagation();
            if let Some(line) = chosen {
                choose(line, window, cx);
            }
        }
    })
}

/// The place to search, on top of the list.
fn search_view(field: &Entity<Field>, cx: &App) -> Div {
    let colors = theme(cx);
    let label = common::search(language(cx));
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(8.0))
        .h(u(SEARCH))
        .mx(u(-EDGE))
        .mt(u(-EDGE))
        .mb(u(EDGE))
        .px(u(EDGE + 8.0))
        .border_b_1()
        .border_color(colors.rule)
        .child(icon(Icon::Search).size(u(13.0)).text_color(colors.text_2))
        .child(
            div()
                .flex_1()
                .min_w(u(120.0))
                .child(TextField::new(field, label).placeholder(label).plain()),
        )
}

/// A line of the list. The current value has a check at its end.
fn line_view(kind: Kind, line: &Line, is_active: bool, cx: &App) -> Stateful<Div> {
    let colors = theme(cx);
    let below = line.unavailable.clone().or_else(|| line.note.clone());
    div()
        .id("line")
        .aria_label(line.label.clone())
        .when_some(below.clone(), |row, below| row.aria_description(below))
        .when(kind == Kind::Choice, |row| {
            row.aria_selected(line.is_chosen)
        })
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(u(12.0))
        .min_h(u(SMALL_CONTROL))
        .px(u(8.0))
        .py(u(4.0))
        .rounded(u(6.0))
        .when(is_active, |row| row.bg(colors.hover))
        .child(
            div()
                .min_w_0()
                .child(
                    div()
                        .when(line.unavailable.is_some(), |name| {
                            name.text_color(colors.text_3)
                        })
                        .when(line.is_chosen, |name| name.font_weight(FontWeight::MEDIUM))
                        .child(cut("name", line.label.clone())),
                )
                .children(below.map(|below| {
                    div()
                        .max_w(u(NOTE_WIDTH))
                        .text_color(colors.text_3)
                        .child(below)
                })),
        )
        .children(line.is_chosen.then(|| icon(Icon::Check).size(u(12.0))))
}
