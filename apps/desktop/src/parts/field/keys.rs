//! The keys of a field.

use gpui::{Action, App, KeyBinding, actions};

/// The name of a field for the keys.
pub const CONTEXT: &str = "field";
/// The name of a field with several lines for the keys. It also has the first one.
pub const SEVERAL: &str = "several_lines";

/// A place where the cursor can go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    PreviousLetter,
    NextLetter,
    PreviousWord,
    NextWord,
    RowStart,
    RowEnd,
    Above,
    Below,
    Start,
    End,
}

/// Moves the cursor.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = field, no_json)]
pub struct Move(pub To);

/// Moves the cursor and selects what is between.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = field, no_json)]
pub struct Select(pub To);

/// Removes the selection, or what is between the cursor and a place.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = field, no_json)]
pub struct Remove(pub To);

actions!(field, [SelectAll, Copy, Cut, Paste, Undo, Redo, BreakLine]);

/// Gives the fields their keys.
pub fn bind(cx: &mut App) {
    let everywhere = [
        ("left", "shift-left", To::PreviousLetter),
        ("right", "shift-right", To::NextLetter),
        ("ctrl-left", "shift-ctrl-left", To::PreviousWord),
        ("ctrl-right", "shift-ctrl-right", To::NextWord),
        ("home", "shift-home", To::RowStart),
        ("end", "shift-end", To::RowEnd),
        ("ctrl-home", "shift-ctrl-home", To::Start),
        ("ctrl-end", "shift-ctrl-end", To::End),
    ];
    let several = [
        ("up", "shift-up", To::Above),
        ("down", "shift-down", To::Below),
    ];
    let with_context = |keys: &[(&'static str, &'static str, To)], context| {
        let bindings = keys.iter().flat_map(move |&(key, with_shift, to)| {
            [
                KeyBinding::new(key, Move(to), Some(context)),
                KeyBinding::new(with_shift, Select(to), Some(context)),
            ]
        });
        bindings.collect::<Vec<_>>()
    };
    cx.bind_keys(with_context(&everywhere, CONTEXT));
    cx.bind_keys(with_context(&several, SEVERAL));
    let field = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Remove(To::PreviousLetter), field),
        KeyBinding::new("shift-backspace", Remove(To::PreviousLetter), field),
        KeyBinding::new("delete", Remove(To::NextLetter), field),
        KeyBinding::new("ctrl-backspace", Remove(To::PreviousWord), field),
        KeyBinding::new("ctrl-delete", Remove(To::NextWord), field),
        KeyBinding::new("ctrl-a", SelectAll, field),
        KeyBinding::new("ctrl-c", Copy, field),
        KeyBinding::new("ctrl-insert", Copy, field),
        KeyBinding::new("ctrl-x", Cut, field),
        KeyBinding::new("shift-delete", Cut, field),
        KeyBinding::new("ctrl-v", Paste, field),
        KeyBinding::new("shift-insert", Paste, field),
        KeyBinding::new("ctrl-z", Undo, field),
        KeyBinding::new("ctrl-shift-z", Redo, field),
        KeyBinding::new("ctrl-y", Redo, field),
        KeyBinding::new("enter", BreakLine, Some(SEVERAL)),
        KeyBinding::new("shift-enter", BreakLine, Some(SEVERAL)),
    ]);
}
