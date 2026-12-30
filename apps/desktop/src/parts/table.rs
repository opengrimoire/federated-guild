//! A table of numbers that line up, or of the texts of a file. The arrows go from cell to cell, and each cell can be copied. A table draws only the columns that the window shows, so a file with hundreds of columns is not slow.

use std::ops::Range;

use gpui::{
    App, ClipboardItem, Div, ElementId, Entity, FontWeight, IntoElement, KeyBinding, MouseButton,
    Pixels, RenderOnce, Role, ScrollHandle, SharedString, Window, actions, canvas, div, prelude::*,
    px,
};

use crate::app::keys::{ScrollBy, Step};
use crate::parts::focus::{own_focus, place_of};
use crate::parts::news::news;
use crate::parts::recent::Recent;
use crate::parts::scroll::Scrollbar;
use crate::parts::style::{BODY, NOTE, TextStyles, same_width_digits, shape};
use crate::parts::tooltip::{TOOLTIP_DELAY, tooltip};
use crate::texts::{common, language};
use crate::theme::{t, theme, u};

actions!(table, [CopyCell]);

/// The table that has the keyboard.
const CONTEXT: &str = "table";
/// Space at each side of a cell.
const SIDE: f32 = 16.0;
/// Space above and below the text of a cell.
const LINE: f32 = 4.0;
/// Space below the last row, for the scrollbar.
const BAR: f32 = 10.0;
/// Largest width of a text of a file. A longer one is cut, and its tooltip has all of it.
const TEXT: f32 = 224.0;
/// Height of the part that the window shows when the table gets the focus.
const TOP: f32 = 32.0;

/// Gives the tables their keys.
pub fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-c", CopyCell, Some(CONTEXT)),
        KeyBinding::new("ctrl-insert", CopyCell, Some(CONTEXT)),
    ]);
}

/// What a cell shows.
#[derive(Clone, Default)]
pub struct Cell {
    text: SharedString,
    is_own: bool,
    is_note: bool,
}

impl Cell {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// A number of the own organization.
    pub fn own(mut self) -> Self {
        self.is_own = true;
        self
    }

    /// What it says.
    #[cfg(test)]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// A text in place of the numbers. The last cell of a short row takes the rest of the width.
    pub fn note(mut self) -> Self {
        self.is_note = true;
        self
    }
}

/// What the columns after the first one have.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Kind {
    /// Numbers, at the right of their column.
    #[default]
    Numbers,
    /// Texts that somebody else wrote, at the left of their column. The first column counts the rows.
    Texts,
}

/// The cell that the person chose, and the place of the table.
#[derive(Default)]
struct State {
    cell: Option<(usize, usize)>,
    copied: Recent,
    /// The next frame has to show the cell.
    reveals: bool,
    scroll: ScrollHandle,
    /// The columns that stood out when the table moved to show them.
    marked: Vec<usize>,
}

impl State {
    /// The chosen cell, if the table still has it. A short row has fewer cells.
    fn cell(&self, lengths: &[usize]) -> Option<(usize, usize)> {
        let (row, column) = self.cell?;
        let last = lengths.get(row)?.checked_sub(1)?;
        Some((row, column.min(last)))
    }

    /// Goes to another cell. An arrow stops at the edge.
    fn go(&mut self, step: Step, lengths: &[usize]) {
        let Some(last_row) = lengths.len().checked_sub(1) else {
            return;
        };
        let to = match (self.cell(lengths), self.cell, step) {
            (Some((row, _)), Some((_, column)), Step::Up) => (row.saturating_sub(1), column),
            (Some((row, _)), Some((_, column)), Step::Down) => (last_row.min(row + 1), column),
            (Some((row, column)), _, Step::Left) => (row, column.saturating_sub(1)),
            (Some((row, column)), _, Step::Right) => {
                (row, (column + 1).min(lengths[row].saturating_sub(1)))
            }
            (Some((_, _)), Some((_, column)), Step::Top | Step::PageUp) => (0, column),
            (Some((_, _)), Some((_, column)), Step::Bottom | Step::PageDown) => (last_row, column),
            _ => (0, 0),
        };
        self.choose(to);
        self.reveals = true;
    }

    fn choose(&mut self, cell: (usize, usize)) {
        self.cell = Some(cell);
        self.copied.ends();
    }

    /// Moves the table sideways until it shows a place, so the next frame draws the cell that is there.
    fn show(&self, place: &Range<Pixels>) {
        let width = self.scroll.bounds().size.width;
        let mut offset = self.scroll.offset();
        if place.end + offset.x > width {
            offset.x = width - place.end;
        }
        if place.start + offset.x < px(0.0) {
            offset.x = -place.start;
        }
        self.scroll.set_offset(offset);
    }
}

/// Where each column begins, with the end of the last one.
struct Columns(Vec<Pixels>);

impl Columns {
    fn new(widths: &[Pixels]) -> Self {
        let mut at = px(0.0);
        let starts = widths.iter().map(|width| {
            let start = at;
            at += *width;
            start
        });
        let mut starts: Vec<_> = starts.collect();
        starts.push(at);
        Self(starts)
    }

    fn count(&self) -> usize {
        self.0.len() - 1
    }

    fn whole(&self) -> Pixels {
        self.0[self.count()]
    }

    /// The place of a cell in a row with so many cells. The last cell of a short row goes to the end of the table.
    fn place(&self, column: usize, length: usize) -> Range<Pixels> {
        let end = if column + 1 == length {
            self.count()
        } else {
            column + 1
        };
        self.0[column]..self.0[end]
    }

    /// The part of the table that the window can show now, with as much again at each side for the next frames.
    fn seen(&self, scroll: &ScrollHandle, window: &Window) -> Range<Pixels> {
        let area = scroll.bounds().size.width;
        // Before the first frame nobody knows the width of the table. It is never wider than the window.
        let width = if area > px(0.0) {
            area
        } else {
            window.viewport_size().width
        };
        let left = -scroll.offset().x;
        (left - width)..(left + width + width)
    }
}

/// A table with its name above. The first column names the rows, and the others have numbers.
#[derive(IntoElement)]
pub struct Table {
    id: ElementId,
    name: SharedString,
    unit: Option<SharedString>,
    heads: Vec<SharedString>,
    rows: Vec<Vec<Cell>>,
    kind: Kind,
    strong: Option<usize>,
    marked: Vec<usize>,
    has_name: bool,
}

impl Table {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        heads: Vec<SharedString>,
        mut rows: Vec<Vec<Cell>>,
    ) -> Self {
        for row in &mut rows {
            debug_assert!(row.len() <= heads.len(), "a cell without a head");
            row.truncate(heads.len());
        }
        Self {
            id: id.into(),
            name: name.into(),
            unit: None,
            heads,
            rows,
            kind: Kind::Numbers,
            strong: None,
            marked: Vec::new(),
            has_name: true,
        }
    }

    /// What the numbers count, at the end of the line of the name.
    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// The table has the lines of a file: small texts at the left of their columns, after the number of the line.
    pub fn texts(mut self) -> Self {
        self.kind = Kind::Texts;
        self
    }

    /// One row stands out, such as the line with the names of the columns.
    pub fn strong(mut self, row: Option<usize>) -> Self {
        self.strong = row;
        self
    }

    /// Some columns stand out, such as the ones that the row with the focus uses. The table moves sideways to show the first of them when they change.
    pub fn marked(mut self, columns: Vec<usize>) -> Self {
        self.marked = columns;
        self
    }

    /// The name is not above the table, because a heading right above it says the same. A screen reader still says it.
    pub fn below_its_name(mut self) -> Self {
        self.has_name = false;
        self
    }

    /// How many cells have a number of the own organization.
    #[cfg(test)]
    pub fn own_cells(&self) -> usize {
        let cells = self.rows.iter().flatten();
        cells.filter(|cell| cell.is_own).count()
    }

    /// The size of the text of the cells.
    fn size(&self) -> f32 {
        match self.kind {
            Kind::Numbers => BODY,
            Kind::Texts => NOTE,
        }
    }

    /// The width that each text needs. Every row uses the widest of its column, so the columns line up.
    fn text_widths(&self, window: &Window) -> Vec<Vec<Pixels>> {
        let mut style = window.text_style();
        style.font_features = same_width_digits();
        let mut width = |text: &SharedString, size: f32, weight: FontWeight| {
            style.font_size = t(size).into();
            style.font_weight = weight;
            // A width with a part of a pixel can break the text.
            shape(text, &style, window).width.ceil()
        };
        let heads = self.heads.iter();
        let heads = heads
            .map(|head| width(head, NOTE, FontWeight::NORMAL))
            .collect();
        let rows = self.rows.iter().enumerate().map(|(row, cells)| {
            let weight = if self.strong == Some(row) {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            };
            let cells = cells.iter().map(|cell| {
                if cell.is_note {
                    px(0.0)
                } else {
                    width(&cell.text, self.size(), weight)
                }
            });
            cells.collect()
        });
        std::iter::once(heads).chain(rows).collect()
    }

    /// The width of each column: its widest text, but never more than the limit for a text of a file.
    fn widths(&self, texts: &[Vec<Pixels>], window: &Window) -> Vec<Pixels> {
        let rem = window.rem_size();
        let sides = u(SIDE * 2.0).to_pixels(rem);
        let limit = match self.kind {
            Kind::Numbers => Pixels::MAX,
            Kind::Texts => u(TEXT).to_pixels(rem),
        };
        let count = self.heads.len();
        let mut widths: Vec<_> = (0..count)
            .map(|column| {
                // A short line of a file, such as a title above the table, does not make a column wide. Its last text has the rest of the table.
                let counts = |row: &&Vec<Pixels>| {
                    self.kind == Kind::Numbers || row.len() == count || column + 1 < row.len()
                };
                let rows = texts.iter().filter(counts);
                let widths = rows.filter_map(|row| row.get(column));
                let widest = widths.fold(px(0.0), |widest, width| widest.max(*width));
                widest.min(limit) + sides
            })
            .collect();
        for (column, note) in self.notes(window) {
            fit(&mut widths, column, note + sides);
        }
        widths
    }

    /// The column where each text in place of the numbers begins, and the width that it needs.
    fn notes(&self, window: &Window) -> Vec<(usize, Pixels)> {
        let mut style = window.text_style();
        style.font_size = t(NOTE).into();
        let rows = self.rows.iter().map(|row| row.iter().enumerate());
        let notes = rows.flatten().filter(|(_, cell)| cell.is_note);
        notes
            .map(|(column, cell)| (column, shape(&cell.text, &style, window).width.ceil()))
            .collect()
    }
}

/// Makes the last column wider when a text from this column to the end of the table has too little room.
fn fit(widths: &mut [Pixels], column: usize, needed: Pixels) {
    let room = widths.iter().skip(column).copied();
    let room = room.fold(px(0.0), |sum, width| sum + width);
    if let Some(last) = widths.last_mut() {
        *last += (needed - room).max(px(0.0));
    }
}

impl RenderOnce for Table {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx);
        let state = window.use_keyed_state((self.id.clone(), "state"), cx, |_, _| State::default());
        let focus = own_focus(&self.id, window, cx);
        // Only the control with the focus says where it is, because a page can have many of them.
        let is_focused = focus.is_focused(window);
        let text_widths = self.text_widths(window);
        let widths = self.widths(&text_widths, window);
        let columns = Columns::new(&widths);
        let whole = columns.whole();
        let limit = u(TEXT).to_pixels(window.rem_size());
        let sides = u(SIDE * 2.0).to_pixels(window.rem_size());
        let lengths: Vec<usize> = self.rows.iter().map(Vec::len).collect();
        let count = self.heads.len();
        let (chosen, is_copied, scroll) = {
            let state = state.read(cx);
            (
                state.cell(&lengths),
                state.copied.is_shown(),
                state.scroll.clone(),
            )
        };
        let first_marked = self.marked.first().filter(|column| **column < count);
        if state.read(cx).marked != self.marked {
            let place = first_marked.map(|column| columns.place(*column, count));
            let marked = self.marked.clone();
            state.update(cx, |state, cx| {
                if state.scroll.bounds().size.width > px(0.0) {
                    if let Some(place) = &place {
                        state.show(place);
                    }
                    state.marked = marked;
                } else if place.is_none() {
                    state.marked = marked;
                } else {
                    // Before the first frame nobody knows the width of the table, so the next frame shows the column.
                    cx.notify();
                }
            });
        }
        let seen = columns.seen(&scroll, window);
        let is_seen = |place: &Range<Pixels>| place.end > seen.start && place.start < seen.end;
        // An empty place stands for the columns that the window does not show.
        let rest = |width: Pixels| (width > px(0.0)).then(|| div().flex_none().w(width));
        let copied = chosen.map(|(row, column)| self.rows[row][column].text.clone());
        let line = |row: usize| {
            div()
                .id(("row", row))
                .role(Role::Row)
                .aria_row_index(row)
                .flex()
                .min_w(whole)
                .w_full()
        };
        let kind = self.kind;
        let mut before = whole;
        let mut after = whole;
        let heads: Vec<_> = (self.heads.iter().enumerate())
            .filter_map(|(column, head)| {
                let at = columns.place(column, count + 1);
                is_seen(&at).then(|| {
                    before = before.min(at.start);
                    after = whole - at.end;
                    place(column, widths[column], kind)
                        .id(("head", column))
                        .role(Role::ColumnHeader)
                        .aria_label(head.clone())
                        .aria_row_index(0_usize)
                        .aria_column_index(column)
                        .note()
                        .text_color(colors.text_2)
                        .when(self.marked.contains(&column), |head| {
                            head.text_color(colors.text)
                                .bg(colors.selection)
                                .debug_selector(move || format!("marked-{column}"))
                        })
                        .child(head.clone())
                })
            })
            .collect();
        let heads = line(0)
            .items_end()
            .border_b_1()
            .border_color(colors.rule_strong)
            .children(rest(before))
            .children(heads)
            .children(rest(after.min(whole - before)));
        let rows = self.rows.iter().enumerate().map(|(row, cells)| {
            let is_strong = self.strong == Some(row);
            let mut before = whole;
            let mut after = whole;
            let cells: Vec<_> = (cells.iter().enumerate())
                .filter_map(|(column, cell)| {
                    let at = columns.place(column, cells.len());
                    if !is_seen(&at) {
                        return None;
                    }
                    before = before.min(at.start);
                    after = whole - at.end;
                    let covers = if column + 1 == cells.len() {
                        count - column
                    } else {
                        1
                    };
                    // The free width goes to all columns in the same way.
                    let share = f32::from(u16::try_from(covers).unwrap_or(u16::MAX));
                    let is_note = kind == Kind::Numbers && cell.is_note;
                    let area = place(column, at.end - at.start, kind)
                        .flex_grow(share)
                        // It has the rest of the line, whose end can be out of sight.
                        .when(is_note, |area| area.justify_start().text_left());
                    let is_chosen = chosen == Some((row, column));
                    // A short line of a file, such as a title, is in no column.
                    let is_marked = covers == 1 && self.marked.contains(&column);
                    let area = area.when(is_marked, |area| area.bg(colors.selection));
                    let room = (at.end - at.start - sides).min(limit);
                    let is_cut = kind == Kind::Texts && text_widths[row + 1][column] > room;
                    let cell = text_of(area, cell, kind, column, cx)
                        .id(("cell", column))
                        .debug_selector(move || format!("cell-{row}-{column}"))
                        .role(if column == 0 {
                            Role::RowHeader
                        } else {
                            Role::Cell
                        })
                        .aria_label(cell.text.clone())
                        .aria_row_index(row + 1)
                        .aria_column_index(column)
                        .when(is_cut, |area| {
                            let text = cell.text.clone();
                            area.tooltip(move |_, cx| tooltip(text.clone(), cx))
                                .tooltip_show_delay(TOOLTIP_DELAY)
                        })
                        .when(is_chosen && is_focused, |area| {
                            area.aria_active_descendant()
                        })
                        .when(is_chosen, |area| {
                            area.bg(colors.selection).child(reveal(&state))
                        })
                        .on_mouse_down(MouseButton::Left, {
                            let (state, focus) = (state.clone(), focus.clone());
                            move |_, window, cx| {
                                window.focus(&focus, cx);
                                state.update(cx, |state, cx| {
                                    state.choose((row, column));
                                    cx.notify();
                                });
                            }
                        });
                    Some(cell)
                })
                .collect();
            line(row + 1)
                .border_b_1()
                .border_color(colors.rule)
                .when(is_strong, |line| {
                    line.font_weight(FontWeight::SEMIBOLD).bg(colors.hover)
                })
                .children(rest(before))
                .children(cells)
                .children(rest(after.min(whole - before)))
        });
        let area = div()
            .id("area")
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&scroll)
            .w_full()
            .pb(u(BAR))
            .flex()
            .flex_col()
            .child(heads)
            .children(rows);
        let table = div()
            .id(self.id.clone())
            .role(Role::Table)
            .aria_label(self.name.clone())
            .aria_row_count(self.rows.len() + 1)
            .aria_column_count(count)
            .key_context(CONTEXT)
            .track_focus(&focus)
            // A table can be higher than the window, so its place for the focus is its top. A chosen cell shows itself.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(u(TOP))
                    .child(place_of(&focus)),
            )
            .relative()
            .rounded(u(6.0))
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(move |style| style.border_color(colors.select))
            .on_action({
                let state = state.clone();
                move |action: &ScrollBy, _, cx| {
                    state.update(cx, |state, cx| {
                        state.go(action.0, &lengths);
                        if let Some((row, column)) = state.cell(&lengths) {
                            state.show(&columns.place(column, lengths[row]));
                        }
                        cx.notify();
                    });
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &CopyCell, _, cx| {
                    if let Some(text) = &copied {
                        cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
                        state.update(cx, |state, cx| {
                            state.copied.starts(|state| &mut state.copied, cx);
                        });
                    }
                }
            })
            .child(area)
            .child(Scrollbar::new("bar", &scroll).horizontal());
        let copied_news = is_copied.then(|| common::copied(language(cx)).into());
        div()
            .flex()
            .flex_col()
            .gap(u(4.0))
            .w_full()
            .min_w_0()
            .body()
            // Without the name, the line is below the table, so the news of a copy do not move the table.
            .when(!self.has_name, |table| table.flex_col_reverse())
            .child(
                div()
                    .flex()
                    .items_baseline()
                    // The name starts where the lines of the table and the texts of the page start.
                    .gap(u(12.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .children(self.has_name.then_some(self.name)),
                    )
                    .child(
                        news((self.id.clone(), "copied"), copied_news)
                            .flex_none()
                            .note()
                            .text_color(colors.text_2),
                    )
                    .children(self.unit.map(|unit| {
                        div()
                            .flex_none()
                            .note()
                            .text_color(colors.text_2)
                            .child(unit)
                    })),
            )
            .child(table)
    }
}

/// The place of a cell. The names of the rows are at the left, and the numbers at the right. The lines of a file have their number at the right, and their texts at the left.
fn place(column: usize, width: Pixels, kind: Kind) -> Div {
    let is_at_end = match kind {
        Kind::Numbers => column > 0,
        Kind::Texts => column == 0,
    };
    div()
        .flex()
        .flex_grow(1.0)
        .flex_shrink_0()
        .flex_basis(width)
        .min_w_0()
        .px(u(SIDE))
        .py(u(LINE))
        .when(is_at_end, |cell| cell.justify_end().text_right())
}

/// The text of a cell.
fn text_of(area: Div, cell: &Cell, kind: Kind, column: usize, cx: &App) -> Div {
    let colors = theme(cx);
    let area = area
        .relative()
        .when(cell.is_own, |area| area.text_color(colors.own));
    match kind {
        // On the same line as the name of its row.
        Kind::Numbers if cell.is_note => area
            .text_size(t(NOTE))
            .text_color(colors.text_2)
            .child(cell.text.clone()),
        Kind::Numbers => area.numbers().whitespace_nowrap().child(cell.text.clone()),
        Kind::Texts => area
            .numbers()
            .note()
            .when(column == 0, |area| area.text_color(colors.text_2))
            .child(
                div()
                    .min_w_0()
                    .max_w(u(TEXT))
                    .truncate()
                    .child(cell.text.clone()),
            ),
    }
}

/// Scrolls until the chosen cell is visible, after a key. It is a child of the cell.
fn reveal(state: &Entity<State>) -> impl IntoElement + use<> {
    let state = state.clone();
    canvas(
        move |cell, window, cx| {
            let scroll = state.update(cx, |state, _| {
                std::mem::take(&mut state.reveals).then(|| state.scroll.clone())
            });
            let Some(scroll) = scroll else {
                return;
            };
            // The page around the table shows the row.
            window.request_autoscroll(cell);
            let area = scroll.bounds();
            let mut offset = scroll.offset();
            let before = offset.x;
            if cell.right() > area.right() {
                offset.x -= cell.right() - area.right();
            }
            if cell.left() < area.left() {
                offset.x += area.left() - cell.left();
            }
            if offset.x != before {
                scroll.set_offset(offset);
                window.on_next_frame(move |_, cx| state.update(cx, |_, cx| cx.notify()));
            }
        },
        |_, (), _, _| (),
    )
    .absolute()
    .inset_0()
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrows_stop_at_the_edges() {
        let lengths = [3, 2, 3];
        let mut state = State::default();
        let mut go = |step| {
            state.go(step, &lengths);
            state.cell(&lengths)
        };
        assert_eq!(go(Step::Down), Some((0, 0)), "the first key chooses a cell");
        assert_eq!(go(Step::Left), Some((0, 0)));
        assert_eq!(go(Step::Up), Some((0, 0)));
        assert_eq!(go(Step::Bottom), Some((2, 0)));
        assert_eq!(go(Step::Down), Some((2, 0)));
        assert_eq!(go(Step::Right), Some((2, 1)));
        assert_eq!(go(Step::Right), Some((2, 2)));
        assert_eq!(go(Step::Right), Some((2, 2)));
    }

    #[test]
    fn a_text_in_place_of_the_numbers_has_room() {
        let mut widths = [80.0, 40.0, 50.0].map(px);
        fit(&mut widths, 1, px(70.0));
        assert_eq!(widths, [80.0, 40.0, 50.0].map(px), "it fits");
        fit(&mut widths, 1, px(120.0));
        assert_eq!(widths, [80.0, 40.0, 80.0].map(px));
    }

    #[test]
    fn a_short_row_does_not_lose_the_column() {
        let lengths = [3, 2, 3];
        let mut state = State::default();
        state.choose((0, 2));
        state.go(Step::Down, &lengths);
        assert_eq!(state.cell(&lengths), Some((1, 1)));
        state.go(Step::Down, &lengths);
        assert_eq!(state.cell(&lengths), Some((2, 2)));
    }

    #[test]
    fn a_table_can_lose_the_chosen_cell() {
        let mut state = State::default();
        state.choose((5, 1));
        assert_eq!(state.cell(&[2]), None);
        state.go(Step::Up, &[2]);
        assert_eq!(state.cell(&[2]), Some((0, 0)));
        state.go(Step::Up, &[]);
        assert_eq!(state.cell(&[]), None);
    }
}
