//! A table of numbers that line up. The arrows go from cell to cell, and each cell can be copied.

use gpui::{
    App, ClipboardItem, Div, ElementId, Entity, FontWeight, IntoElement, KeyBinding, MouseButton,
    Pixels, RenderOnce, Role, ScrollHandle, SharedString, TextRun, Window, actions, canvas, div,
    prelude::*, px,
};

use crate::app::keys::{ScrollBy, Step};
use crate::parts::focus::{own_focus, place_of};
use crate::parts::news::news;
use crate::parts::recent::Recent;
use crate::parts::scroll::Scrollbar;
use crate::parts::style::{BODY, NOTE, TextStyles, same_width_digits};
use crate::texts::{common, language};
use crate::theme::{t, theme, u};

actions!(table, [CopyCell]);

/// The table that has the keyboard.
const CONTEXT: &str = "Table";
/// Space at each side of a cell.
const SIDE: f32 = 16.0;
/// Space above and below the text of a cell.
const LINE: f32 = 4.0;
/// Space below the last row, for the scrollbar.
const BAR: f32 = 10.0;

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

    /// A text in place of the numbers. The last cell of a short row takes the rest of the width.
    pub fn note(mut self) -> Self {
        self.is_note = true;
        self
    }
}

/// The cell that the person chose, and the place of the table.
#[derive(Default)]
struct State {
    cell: Option<(usize, usize)>,
    copied: Recent,
    /// The next frame has to show the cell.
    reveals: bool,
    scroll: ScrollHandle,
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
}

/// A table with its name above. The first column names the rows, and the others have numbers.
#[derive(IntoElement)]
pub struct Table {
    id: ElementId,
    name: SharedString,
    unit: Option<SharedString>,
    heads: Vec<SharedString>,
    rows: Vec<Vec<Cell>>,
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
        }
    }

    /// What the numbers count, at the end of the line of the name.
    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// The width that each column needs for its longest text. Every row uses the same, so the columns line up.
    fn widths(&self, window: &Window) -> Vec<Pixels> {
        let mut style = window.text_style();
        style.font_features = same_width_digits();
        let rem = window.rem_size();
        let width = |text: &SharedString, size: f32| {
            let run = TextRun {
                len: text.len(),
                font: style.font(),
                color: style.color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let size = t(size).to_pixels(rem);
            let line = window
                .text_system()
                .shape_line(text.clone(), size, &[run], None);
            line.width
        };
        let sides = u(SIDE * 2.0).to_pixels(rem);
        (self.heads.iter().enumerate())
            .map(|(column, head)| {
                let texts = self.rows.iter().filter_map(|row| row.get(column));
                let widest = texts
                    .filter(|cell| !cell.is_note)
                    .map(|cell| width(&cell.text, BODY))
                    .fold(width(head, NOTE), Pixels::max);
                // A width with a part of a pixel can break the text.
                widest.ceil() + sides
            })
            .collect()
    }
}

impl RenderOnce for Table {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx);
        let state = window.use_keyed_state((self.id.clone(), "state"), cx, |_, _| State::default());
        let focus = own_focus(&self.id, window, cx);
        let widths = self.widths(window);
        let whole = widths.iter().fold(px(0.0), |sum, width| sum + *width);
        let lengths: Vec<usize> = self.rows.iter().map(Vec::len).collect();
        let columns = self.heads.len();
        let (chosen, is_copied, scroll) = {
            let state = state.read(cx);
            (
                state.cell(&lengths),
                state.copied.is_shown(),
                state.scroll.clone(),
            )
        };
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
        let heads = self.heads.iter().enumerate().map(|(column, head)| {
            place(column, widths[column])
                .id(("head", column))
                .role(Role::ColumnHeader)
                .aria_label(head.clone())
                .aria_row_index(0_usize)
                .aria_column_index(column)
                .note()
                .text_color(colors.text_2)
                .child(head.clone())
        });
        let heads = line(0)
            .items_end()
            .border_b_1()
            .border_color(colors.rule_strong)
            .children(heads);
        let rows = self.rows.iter().enumerate().map(|(row, cells)| {
            let cells = cells.iter().enumerate().map(|(column, cell)| {
                let is_last = column + 1 == cells.len();
                let covers = if is_last { columns - column } else { 1 };
                let width = widths[column..column + covers]
                    .iter()
                    .fold(px(0.0), |sum, width| sum + *width);
                // The free width goes to all columns in the same way.
                let share = f32::from(u16::try_from(covers).unwrap_or(u16::MAX));
                let area = place(column, width).flex_grow(share);
                let is_chosen = chosen == Some((row, column));
                text_of(area, cell, cx)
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
                    .when(is_chosen, |area| {
                        area.aria_active_descendant()
                            .bg(colors.selection)
                            .child(reveal(&state))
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
                    })
            });
            line(row + 1)
                .border_b_1()
                .border_color(colors.rule)
                .children(cells)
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
            .aria_column_count(columns)
            .key_context(CONTEXT)
            .track_focus(&focus)
            .child(place_of(&focus))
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
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(u(12.0))
                    .px(u(SIDE))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.name),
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

/// The place of a cell. The names of the rows are at the left, and the numbers at the right.
fn place(column: usize, width: Pixels) -> Div {
    div()
        .flex()
        .flex_grow(1.0)
        .flex_shrink_0()
        .flex_basis(width)
        .min_w_0()
        .px(u(SIDE))
        .py(u(LINE))
        .when(column > 0, |cell| cell.justify_end().text_right())
}

/// The text of a cell.
fn text_of(area: Div, cell: &Cell, cx: &App) -> Div {
    let colors = theme(cx);
    area.relative()
        .map(|area| {
            if cell.is_note {
                // On the same line as the name of its row.
                area.text_size(t(NOTE)).text_color(colors.text_2)
            } else {
                area.numbers().whitespace_nowrap()
            }
        })
        .when(cell.is_own, |area| area.text_color(colors.own))
        .child(cell.text.clone())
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
