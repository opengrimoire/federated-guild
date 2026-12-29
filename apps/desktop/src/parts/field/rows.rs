//! Where each letter of a field is on the screen. All points count from the start of the text.

use std::ops::Range;

use gpui::{
    App, Bounds, Hsla, Pixels, Point, SharedString, Size, TextAlign, TextRun, TextStyle,
    UnderlineStyle, Window, WrappedLine, point, px, size,
};

/// Width of the cursor.
pub const CURSOR: Pixels = px(1.5);
/// Width of a selected line break.
const BREAK: Pixels = px(4.0);

/// A text with its letters in their places.
#[derive(Default)]
pub struct Rows {
    lines: Vec<WrappedLine>,
    rows: Vec<Row>,
    height: Pixels,
}

struct Row {
    /// Its part of the text, without a line break.
    part: Range<usize>,
    /// The last position where the cursor can be in this row.
    end: usize,
    /// Its line, and where that line starts in the text.
    line: usize,
    start: usize,
    /// How much of its line is in the rows above.
    left: Pixels,
}

impl Rows {
    /// Gives each letter its place. With a width, long lines continue in the next row.
    pub fn new(
        text: &str,
        unfinished: Option<&Range<usize>>,
        color: Hsla,
        width: Option<Pixels>,
        style: &TextStyle,
        window: &Window,
    ) -> Self {
        let run = |len: usize, is_unfinished: bool| TextRun {
            len,
            font: style.font(),
            color,
            background_color: None,
            underline: is_unfinished.then(|| UnderlineStyle {
                thickness: px(1.0),
                color: Some(color),
                wavy: false,
            }),
            strikethrough: None,
        };
        let marked = unfinished.cloned().unwrap_or_default();
        let mut runs = vec![
            run(marked.start, false),
            run(marked.len(), true),
            run(text.len() - marked.end, false),
        ];
        runs.retain(|run| run.len > 0);
        let font_size = style.font_size.to_pixels(window.rem_size());
        // A font that cannot be used gives no lines, and the text stays in the field.
        let lines = window
            .text_system()
            .shape_text(SharedString::new(text), font_size, &runs, width, None)
            .map(|lines| lines.into_vec())
            .unwrap_or_default();
        let mut rows = Vec::with_capacity(lines.len());
        let mut start = 0;
        for (number, line) in lines.iter().enumerate() {
            let whole = &line.unwrapped_layout;
            let breaks = line.wrap_boundaries.iter().map(|place| {
                let letter = &whole.runs[place.run_ix].glyphs[place.glyph_ix];
                (start + letter.index, letter.position.x)
            });
            let end = start + line.len();
            for (part, end, left) in parts(text, start..end, breaks) {
                rows.push(Row {
                    part,
                    end,
                    line: number,
                    start,
                    left,
                });
            }
            start = end + 1;
        }
        Self {
            lines,
            rows,
            height: style.line_height_in_pixels(window.rem_size()),
        }
    }

    pub fn size(&self) -> Size<Pixels> {
        let widths = self.lines.iter().map(|line| line.width());
        size(
            widths.fold(Pixels::ZERO, Pixels::max) + CURSOR,
            self.height * self.rows.len().max(1) as f32,
        )
    }

    pub fn height(&self) -> Pixels {
        self.height
    }

    /// The row of a position.
    pub fn row(&self, position: usize) -> usize {
        let after = self.rows.partition_point(|row| row.part.start <= position);
        after.saturating_sub(1)
    }

    /// The upper end of the cursor at a position.
    pub fn place(&self, position: usize) -> Point<Pixels> {
        let number = self.row(position);
        let x = self
            .rows
            .get(number)
            .map_or(Pixels::ZERO, |row| self.x_in(row, position));
        point(x, self.height * number as f32)
    }

    /// The position that is nearest to a point.
    pub fn position(&self, place: Point<Pixels>) -> usize {
        let number = (place.y / self.height).max(0.0) as usize;
        let Some(row) = self.rows.get(number.min(self.rows.len().saturating_sub(1))) else {
            return 0;
        };
        let line = &self.lines[row.line].unwrapped_layout;
        let nearest = row.start + line.closest_index_for_x(row.left + place.x.max(Pixels::ZERO));
        nearest.clamp(row.part.start, row.end)
    }

    /// The first and the last position of the row of a position.
    pub fn ends(&self, position: usize) -> Range<usize> {
        let row = self.rows.get(self.row(position));
        row.map_or(0..0, |row| row.part.start..row.end)
    }

    /// The areas of a part of the text, one for each row.
    pub fn areas(&self, part: &Range<usize>) -> Vec<Bounds<Pixels>> {
        let numbered = self.rows.iter().enumerate();
        numbered
            .filter(|(_, row)| part.start <= row.part.end && part.end > row.part.start)
            .map(|(number, row)| {
                let left = self.x_in(row, part.start.max(row.part.start));
                let mut right = self.x_in(row, part.end.min(row.part.end));
                let is_last = self
                    .rows
                    .get(number + 1)
                    .is_none_or(|next| next.line != row.line);
                if is_last && part.end > row.part.end {
                    right += BREAK;
                }
                let top = self.height * number as f32;
                Bounds::new(point(left, top), size(right - left, self.height))
            })
            .collect()
    }

    /// The number of rows.
    pub fn count(&self) -> usize {
        self.rows.len()
    }

    /// The part of the text in a row, with the line break at its end.
    pub fn part_with_break(&self, number: usize) -> Range<usize> {
        let part = self.rows[number].part.clone();
        let next = self.rows.get(number + 1);
        part.start..next.map_or(part.end, |next| next.part.start)
    }

    /// How far a position is from the left of its row.
    pub fn x(&self, number: usize, position: usize) -> Pixels {
        let row = &self.rows[number];
        self.x_in(row, position.min(row.part.end))
    }

    pub fn paint(&self, origin: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let mut top = origin.y;
        for line in &self.lines {
            let place = point(origin.x, top);
            // A letter that cannot be drawn does not stop the others.
            let _ = line.paint(place, self.height, TextAlign::Left, None, window, cx);
            top += self.height * (line.wrap_boundaries.len() + 1) as f32;
        }
    }

    fn x_in(&self, row: &Row, position: usize) -> Pixels {
        let line = &self.lines[row.line].unwrapped_layout;
        line.x_for_index(position - row.start) - row.left
    }
}

/// Divides a line into rows. Gives the part of each row, the last position of the cursor in it, and what is before it.
///
/// The letters of Arabic and Hebrew come from right to left, so a row can start before the row above. Such a row has no part of its own: the cursor is then not at its letter, but no letter is lost.
fn parts(
    text: &str,
    line: Range<usize>,
    breaks: impl Iterator<Item = (usize, Pixels)>,
) -> Vec<(Range<usize>, usize, Pixels)> {
    let mut rows = Vec::new();
    let mut from = (line.start, Pixels::ZERO);
    for (next, left) in breaks {
        let next = text.floor_char_boundary(next).clamp(from.0, line.end);
        let last = text[from.0..next].char_indices().next_back();
        // The position after the last letter belongs to the next row.
        let end = from.0 + last.map_or(0, |(place, _)| place);
        rows.push((from.0..next, end, from.1));
        from = (next, left);
    }
    rows.push((from.0..line.end, line.end, from.1));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str, breaks: &[(usize, f32)]) -> Vec<(Range<usize>, usize)> {
        let breaks = breaks.iter().map(|&(place, left)| (place, px(left)));
        let rows = parts(text, 0..text.len(), breaks).into_iter();
        rows.map(|(part, end, _)| (part, end)).collect()
    }

    #[test]
    fn the_cursor_stays_before_the_last_space_of_a_row() {
        let rows = rows("el año pasado", &[(3, 20.0), (8, 60.0)]);
        assert_eq!(rows, [(0..3, 2), (3..8, 7), (8..14, 14)]);
    }

    #[test]
    fn letters_from_right_to_left_do_not_stop_the_app() {
        // "Annual sales" in Arabic. The first row on the screen has the end of the text.
        let text = "المبيعات السنوية";
        for breaks in [&[(17, 40.0), (5, 80.0)][..], &[(99, 40.0), (0, 80.0)]] {
            let rows = rows(text, breaks);
            assert_eq!(
                rows.len(),
                breaks.len() + 1,
                "one for each row on the screen"
            );
            assert_eq!((rows[0].0.start, rows[2].0.end), (0, text.len()));
            for pair in rows.windows(2) {
                assert_eq!(pair[0].0.end, pair[1].0.start);
            }
            for (part, end) in rows {
                assert!(part.start <= end && end <= part.end);
                assert!(text.is_char_boundary(end) && text.is_char_boundary(part.start));
            }
        }
    }
}
