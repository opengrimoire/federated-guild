//! A field where a person writes text, with one line or several lines.
//!
//! GPUI gives the letters of the keyboard and of an input method. This control owns the text, the selection, the history, the keys and the description for a screen reader.

mod keys;
mod letters;
mod rows;
mod spoken;
#[cfg(test)]
mod tests;
mod text_field;
mod writing;

use std::cell::RefCell;
use std::ops::{Range, RangeInclusive};
use std::rc::Rc;
use std::time::Duration;

use gpui::accesskit::{Action as Request, ActionData, Invalid};
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, EntityInputHandler, EventEmitter,
    FocusHandle, Focusable, IntoElement, KeyContext, MouseButton, MouseDownEvent, Pixels, Point,
    Render, Role, ScrollEvent, SharedString, Subscription, Task, UTF16Selection, Window, div,
    point, prelude::*,
};

pub use keys::bind;
pub use text_field::TextField;
pub use writing::Lines;

use keys::{
    BreakLine, CONTEXT, Copy, Cut, Move, Paste, Redo, Remove, SEVERAL, Select, SelectAll, To, Undo,
};
use letters::{Colors, Letters, Shown};
use spoken::Spoken;
use text_field::Face;
use writing::{Writing, from_utf16, to_utf16};

use crate::parts::focus::place_of;
use crate::parts::style::{CONTROL, TextStyles};
use crate::theme::{theme, u};

/// How long the cursor stays visible or hidden.
const BLINK: Duration = Duration::from_millis(530);
/// After this many changes without a key, about 10 seconds, the cursor stays visible. A quiet window draws nothing.
const BLINKS: u32 = 20;
/// Rows of a field with several lines, before the text scrolls inside.
const ROWS: RangeInclusive<u16> = 3..=8;

/// What happened in a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldEvent {
    /// A person changed the text.
    Changed,
    /// A person copied the whole text.
    Copied,
}

/// How much text one step of the mouse selects.
#[derive(Clone, Copy)]
enum Grain {
    Letter,
    Word,
    Line,
}

/// A selection that the mouse is making.
struct Drag {
    grain: Grain,
    /// The part of the first click. It always stays selected.
    first: Range<usize>,
}

/// A field where a person writes.
pub struct Field {
    writing: Writing,
    /// What the page says around the text. It changes with the language.
    face: Face,
    is_read_only: bool,
    visible_rows: RangeInclusive<u16>,
    focus: FocusHandle,
    shown: Rc<RefCell<Shown>>,
    spoken: Rc<RefCell<Spoken>>,
    /// Whether the next frame has to show the cursor.
    reveals: bool,
    /// The horizontal place that the cursor keeps while it goes up and down.
    column: Option<Pixels>,
    drag: Option<Drag>,
    is_cursor_visible: bool,
    blink: Option<Task<()>>,
    /// The focus went away because the person used another window.
    is_window_away: bool,
    _focus_changes: [Subscription; 2],
}

impl EventEmitter<FieldEvent> for Field {}

impl Focusable for Field {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Field {
    /// An empty field. `longest` is the largest number of characters.
    pub fn new(
        lines: Lines,
        longest: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::with(Writing::new(lines, longest), window, cx)
    }

    /// An empty field for a secret of at most `longest` characters. It has no history, other programs do not get the selected part, and a screen reader does not say the text. GPUI keeps the letters that it draws, so only the memory of this field is erased.
    pub fn secret(
        lines: Lines,
        longest: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::with(Writing::secret(lines, longest), window, cx)
    }

    fn with(writing: Writing, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        let changes = [
            cx.on_focus(&focus, window, Self::on_focus),
            cx.on_blur(&focus, window, Self::on_blur),
        ];
        Self {
            writing,
            face: Face::default(),
            is_read_only: false,
            visible_rows: ROWS,
            focus,
            shown: Rc::default(),
            spoken: Rc::default(),
            reveals: false,
            column: None,
            drag: None,
            is_cursor_visible: true,
            blink: None,
            is_window_away: false,
            _focus_changes: changes,
        }
    }

    /// A person can select and copy the text, but not change it.
    pub fn read_only(mut self) -> Self {
        self.is_read_only = true;
        self
    }

    /// Changes how many rows are visible before the text scrolls inside.
    pub fn rows(mut self, rows: RangeInclusive<u16>) -> Self {
        self.visible_rows = rows;
        self
    }

    pub fn text(&self) -> &str {
        self.writing.text()
    }

    /// Shows another text and forgets the history. It is not a change by a person.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.writing.replace_all(text);
        self.reveals = true;
        cx.notify();
    }

    fn on_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let came_back = std::mem::take(&mut self.is_window_away);
        if !came_back && window.last_input_was_keyboard() && self.writing.lines() == Lines::One {
            self.writing.select_all();
        }
        self.start_blink(cx);
        cx.notify();
    }

    fn on_blur(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_window_away = !window.is_window_active();
        self.finish(window, cx);
        self.drag = None;
        self.blink = None;
        cx.notify();
    }

    fn start_blink(&mut self, cx: &mut Context<Self>) {
        self.is_cursor_visible = true;
        self.blink = Some(cx.spawn(async move |field, cx| {
            for blink in 1..=BLINKS {
                cx.background_executor().timer(BLINK).await;
                let update = field.update(cx, |field, cx| {
                    field.is_cursor_visible = blink == BLINKS || !field.is_cursor_visible;
                    cx.notify();
                });
                if update.is_err() {
                    return;
                }
            }
        }));
    }

    /// Takes the letters of a new frame.
    fn show(&mut self, rows: rows::Rows, bounds: Bounds<Pixels>, scale: f32) {
        let mut shown = self.shown.borrow_mut();
        // Another width gives other rows, so the cursor could be in a hidden one.
        let is_resized = shown.bounds.size != bounds.size;
        shown.rows = rows;
        shown.bounds = bounds;
        shown.scale = scale;
        if std::mem::take(&mut self.reveals) || is_resized {
            shown.reveal(self.writing.head());
        }
        shown.limit();
    }

    /// Shows the cursor after a key or a click.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reveals = true;
        self.start_blink(cx);
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.column = None;
        window.notify_text_input_changed(&self.focus);
        self.settle(window, cx);
        cx.emit(FieldEvent::Changed);
    }

    /// Ends the text of an input method. The part that does not fit goes away, and that is a change.
    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.writing.finish() {
            self.changed(window, cx);
        }
    }

    /// The position in the text of a point in the window. The letters on the screen can be older than the text.
    fn position_at(&self, place: Point<Pixels>) -> usize {
        self.writing.letter_at(self.shown.borrow().position(place))
    }

    /// The position of a place, counted from the cursor.
    fn position(&self, to: To) -> usize {
        let head = self.writing.head();
        let shown = self.shown.borrow();
        let position = match to {
            To::PreviousLetter => self.writing.previous_letter(head),
            To::NextLetter => self.writing.next_letter(head),
            To::PreviousWord => self.writing.previous_word(head),
            To::NextWord => self.writing.next_word(head),
            To::RowStart => shown.rows.ends(head).start,
            To::RowEnd => shown.rows.ends(head).end,
            To::Above if shown.rows.row(head) == 0 => 0,
            To::Below if shown.rows.row(head) + 1 >= shown.rows.count() => self.text().len(),
            To::Above | To::Below => {
                let place = shown.rows.place(head);
                let height = shown.rows.height();
                // The middle of the row avoids a rounding problem.
                let down = if to == To::Above { -0.5 } else { 1.5 };
                let column = self.column.unwrap_or(place.x);
                shown.rows.position(point(column, place.y + height * down))
            }
            To::Start => 0,
            To::End => self.text().len(),
        };
        self.writing.letter_at(position)
    }

    fn go(&mut self, to: To, selects: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.finish(window, cx);
        let selection = self.writing.selection();
        let column = matches!(to, To::Above | To::Below).then(|| {
            let shown = self.shown.borrow();
            let here = shown.rows.place(self.writing.head()).x;
            self.column.unwrap_or(here)
        });
        // An arrow first leaves the selection, at the side of the arrow.
        let position = match to {
            To::PreviousLetter if !selects && !selection.is_empty() => selection.start,
            To::NextLetter if !selects && !selection.is_empty() => selection.end,
            _ => self.position(to),
        };
        self.writing.move_to(position, selects);
        // At the first and the last position no column is left to keep.
        let is_edge = position == 0 || position == self.text().len();
        self.column = column.filter(|_| !is_edge);
        self.settle(window, cx);
        if selects {
            self.offer_selection(cx);
        }
    }

    fn on_move(&mut self, action: &Move, window: &mut Window, cx: &mut Context<Self>) {
        self.go(action.0, false, window, cx);
    }

    fn on_select(&mut self, action: &Select, window: &mut Window, cx: &mut Context<Self>) {
        self.go(action.0, true, window, cx);
    }

    fn on_select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.finish(window, cx);
        self.writing.select_all();
        self.settle(window, cx);
        self.offer_selection(cx);
    }

    fn on_remove(&mut self, action: &Remove, window: &mut Window, cx: &mut Context<Self>) {
        let position = self.position(action.0);
        self.change(window, cx, |writing| writing.remove_to(position));
    }

    fn on_break_line(&mut self, _: &BreakLine, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, |writing| writing.write(None, "\n"));
    }

    fn on_undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, Writing::undo);
    }

    fn on_redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        self.change(window, cx, Writing::redo);
    }

    fn on_copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        let selected = self.writing.selected();
        if !selected.is_empty() {
            let is_whole = selected.len() == self.text().len();
            cx.write_to_clipboard(ClipboardItem::new_string(selected.to_owned()));
            if is_whole {
                cx.emit(FieldEvent::Copied);
            }
        }
    }

    fn on_cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        self.on_copy(&Copy, window, cx);
        self.change(window, cx, |writing| writing.write(None, ""));
    }

    fn on_paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        let item = cx.read_from_clipboard();
        if let Some(text) = item.and_then(|item| item.text()) {
            self.change(window, cx, |writing| writing.write(None, &text));
        }
    }

    fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Writing) -> bool,
    ) {
        if !self.is_read_only && change(&mut self.writing) {
            self.changed(window, cx);
        }
    }

    fn on_press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        window.request_virtual_keyboard();
        cx.stop_propagation();
        self.finish(window, cx);
        let position = self.position_at(event.position);
        let (grain, first) = match event.click_count {
            0 | 1 => (Grain::Letter, position..position),
            2 => (Grain::Word, self.writing.word_around(position)),
            _ => (Grain::Line, self.writing.line_around(position)),
        };
        if event.modifiers.shift {
            self.writing.move_to(position, true);
            let anchor = self.anchor();
            self.drag = Some(Drag {
                grain: Grain::Letter,
                first: anchor..anchor,
            });
        } else {
            self.writing.select(first.start, first.end);
            self.drag = Some(Drag { grain, first });
        }
        self.column = None;
        self.settle(window, cx);
    }

    /// The end of the selection that does not move.
    fn anchor(&self) -> usize {
        let selection = self.writing.selection();
        if self.writing.is_reversed() {
            selection.end
        } else {
            selection.start
        }
    }

    fn drag_to(&mut self, place: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else {
            return;
        };
        let position = self.position_at(place);
        let part = match drag.grain {
            Grain::Letter => position..position,
            Grain::Word => self.writing.word_around(position),
            Grain::Line => self.writing.line_around(position),
        };
        let (anchor, head) = if part.start < drag.first.start {
            (drag.first.end, part.start)
        } else {
            (drag.first.start, part.end.max(drag.first.end))
        };
        self.writing.select(anchor, head);
        self.settle(window, cx);
    }

    fn end_drag(&mut self, cx: &mut Context<Self>) {
        self.drag = None;
        self.offer_selection(cx);
        cx.notify();
    }

    fn on_scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let mut shown = self.shown.borrow_mut();
        let before = shown.scroll;
        shown.scroll = before - event.delta.pixel_delta(window.line_height());
        shown.limit();
        // At the end of the text, the wheel moves the page.
        if shown.scroll != before {
            cx.stop_propagation();
            cx.notify();
        }
    }

    /// On Linux, the middle button writes the last selected text.
    #[cfg(target_os = "linux")]
    fn on_middle_press(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        cx.stop_propagation();
        if self.is_read_only {
            return;
        }
        self.finish(window, cx);
        let position = self.position_at(event.position);
        self.writing.move_to(position, false);
        let item = cx.read_from_primary();
        if let Some(text) = item.and_then(|item| item.text()) {
            self.change(window, cx, |writing| writing.write(None, &text));
        }
        self.settle(window, cx);
    }

    /// On Linux, other programs can take the selected text.
    #[cfg_attr(not(target_os = "linux"), expect(clippy::unused_self))]
    fn offer_selection(&self, cx: &mut Context<Self>) {
        #[cfg(target_os = "linux")]
        if !self.writing.is_secret() && !self.writing.selection().is_empty() {
            let selected = self.writing.selected().to_owned();
            cx.write_to_primary(ClipboardItem::new_string(selected));
        }
        #[cfg(not(target_os = "linux"))]
        let _ = cx;
    }

    /// Does what a screen reader or a voice program asks.
    fn on_request(
        &mut self,
        request: Request,
        data: Option<&ActionData>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (request, data) {
            (Request::SetTextSelection, Some(ActionData::SetTextSelection(selection))) => {
                let positions = self.spoken.borrow().positions(selection);
                if let Some((anchor, head)) = positions {
                    self.finish(window, cx);
                    self.writing.select(anchor, head);
                    self.settle(window, cx);
                }
            }
            (Request::SetValue, Some(ActionData::Value(value))) => {
                self.finish(window, cx);
                self.change(window, cx, |writing| {
                    writing.select_all();
                    writing.write(None, value)
                });
            }
            (Request::ReplaceSelectedText, Some(ActionData::Value(value))) => {
                self.change(window, cx, |writing| writing.write(None, value));
            }
            _ => {}
        }
    }

    /// The part of the text that the system means.
    fn part(&self, range: &Range<usize>) -> Range<usize> {
        let text = self.writing.text();
        from_utf16(text, range.start)..from_utf16(text, range.end)
    }

    /// The count of the system for a part of the text.
    fn count(&self, part: &Range<usize>) -> Range<usize> {
        let text = self.writing.text();
        to_utf16(&text[..part.start])..to_utf16(&text[..part.end])
    }
}

impl EntityInputHandler for Field {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        if self.writing.is_secret() {
            return None;
        }
        let part = self.part(&range);
        *adjusted = Some(self.count(&part));
        self.writing.text().get(part).map(str::to_owned)
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.count(&self.writing.selection()),
            reversed: self.writing.is_reversed(),
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.writing.unfinished().map(|part| self.count(&part))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finish(window, cx);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Tab and enter belong to the form. Some systems also send them as text.
        if !text.is_empty() && text.chars().all(char::is_control) {
            return;
        }
        // An input method that ends without a text does not remove the selection.
        if text.is_empty() && range.is_none() && self.writing.unfinished().is_none() {
            return;
        }
        let range = range.map(|range| self.part(&range));
        self.change(window, cx, |writing| writing.write(range, text));
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.map(|range| self.part(&range));
        let selected = new_selected_range.map(|selected| {
            from_utf16(new_text, selected.start)..from_utf16(new_text, selected.end)
        });
        self.change(window, cx, |writing| {
            writing.write_unfinished(range, new_text, selected)
        });
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let part = self.part(&range);
        let shown = self.shown.borrow();
        let start = shown.rows.place(part.start);
        let end = shown.rows.place(part.end);
        // The lists of an input method go below the first row.
        let right = if end.y > start.y { start.x } else { end.x };
        let corner = point(right, start.y + shown.rows.height());
        let origin = shown.origin();
        Some(Bounds::from_corners(origin + start, origin + corner))
    }

    fn selection_bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        let part = self.part(&range);
        let shown = self.shown.borrow();
        let areas = shown.rows.areas(&part).into_iter();
        areas
            .map(|area| Bounds::new(shown.origin() + area.origin, area.size))
            .collect()
    }

    fn character_index_for_point(
        &mut self,
        place: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let position = self.position_at(place);
        Some(to_utf16(&self.writing.text()[..position]))
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let part = self.part(&range);
        self.writing.select(part.start, part.end);
        self.settle(window, cx);
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(to_utf16(self.writing.text()))
    }

    fn accepts_text_input(&self, _: &mut Window, _: &mut Context<Self>) -> bool {
        !self.is_read_only
    }
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut keys = KeyContext::default();
        keys.add(CONTEXT);
        let is_several = self.writing.lines() == Lines::Several;
        if is_several {
            keys.add(SEVERAL);
        }
        let theme = theme(cx);
        let face = self.face.clone();
        let colors = Colors {
            text: theme.text,
            placeholder: theme.text_3,
            selection: theme.selection,
            cursor: theme.text,
        };
        let role = if self.writing.is_secret() {
            Role::PasswordInput
        } else if is_several {
            Role::MultilineTextInput
        } else {
            Role::TextInput
        };
        let area = div()
            .id("field")
            .key_context(keys)
            .track_focus(&self.focus)
            .relative()
            .child(place_of(&self.focus))
            .role(role)
            .aria_label(face.label)
            .when(!face.placeholder.is_empty(), |area| {
                area.aria_placeholder(face.placeholder)
            })
            .when_some(face.description, |area, text| area.aria_description(text))
            .when(window.is_a11y_active(), |area| {
                let area = area.a11y_synthetic_children(self.describe());
                if self.writing.is_secret() {
                    area
                } else {
                    area.aria_value(SharedString::new(self.text()))
                }
            })
            .w_full()
            .flex()
            .items_center()
            .gap(u(8.0))
            .when(!face.is_plain, |area| {
                let edge = if face.is_wrong {
                    theme.problem
                } else {
                    theme.rule_strong
                };
                area.px(u(10.0))
                    .map(|area| {
                        if is_several {
                            area.py(u(5.0))
                        } else {
                            // As high as a list or a button, also with large text.
                            area.min_h(u(CONTROL)).py(u(2.0))
                        }
                    })
                    .rounded(u(6.0))
                    .border_1()
                    .border_color(edge)
            })
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::on_move))
            .on_action(cx.listener(Self::on_select))
            .on_action(cx.listener(Self::on_select_all))
            .on_action(cx.listener(Self::on_remove))
            .on_action(cx.listener(Self::on_break_line))
            .on_action(cx.listener(Self::on_undo))
            .on_action(cx.listener(Self::on_redo))
            .on_action(cx.listener(Self::on_copy))
            .on_action(cx.listener(Self::on_cut))
            .on_action(cx.listener(Self::on_paste))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_press))
            .on_scroll(cx.listener(Self::on_scroll))
            .child(div().flex_1().min_w_0().child(Letters {
                field: cx.entity(),
                colors,
            }))
            .children(face.unit.map(|unit| {
                div()
                    .flex_none()
                    .note()
                    .text_color(theme.text_2)
                    .child(unit)
            }));
        #[cfg(target_os = "linux")]
        let area = area.on_mouse_down(MouseButton::Middle, cx.listener(Self::on_middle_press));
        let requests = [
            Request::SetTextSelection,
            Request::SetValue,
            Request::ReplaceSelectedText,
        ];
        requests.into_iter().fold(area, |area, request| {
            let field = cx.weak_entity();
            area.on_a11y_action(request, move |data, window, cx| {
                // The field can close before the request comes.
                let _ = field.update(cx, |field, cx| field.on_request(request, data, window, cx));
            })
        })
    }
}

impl Field {
    /// Adds what a screen reader needs to read the text by letter, word and line.
    fn describe(&self) -> impl FnOnce(&mut gpui::A11ySubtreeBuilder) + 'static {
        let shown = self.shown.clone();
        let spoken = self.spoken.clone();
        let text = (!self.writing.is_secret()).then(|| self.writing.text().to_owned());
        let ends = (self.anchor(), self.writing.head());
        let is_read_only = self.is_read_only;
        let is_wrong = self.face.is_wrong;
        move |builder| {
            let node = builder.parent_node();
            if is_read_only {
                node.set_read_only();
            }
            if is_wrong {
                node.set_invalid(Invalid::True);
            }
            if let Some(text) = text {
                *spoken.borrow_mut() = Spoken::describe(&shown.borrow(), &text, ends, builder);
            }
        }
    }
}
