//! Describes the text of a field to a screen reader, row by row.

use gpui::accesskit::{
    Action, Node, NodeId, Rect, Role, TextDirection, TextPosition, TextSelection,
};
use gpui::{A11ySubtreeBuilder, Bounds, Pixels, point, size};
use unicode_segmentation::UnicodeSegmentation;

use super::letters::Shown;

/// Letters in one node. The interface counts the words of a node with 8 bits.
const LETTERS: usize = 250;

/// A part of a row, with its place in the text.
struct Piece {
    node: NodeId,
    row: usize,
    start: usize,
    /// Bytes of each letter. The interface has 8 bits for each one.
    letters: Vec<u8>,
}

impl Piece {
    fn end(&self) -> usize {
        self.start
            + self
                .letters
                .iter()
                .map(|&length| usize::from(length))
                .sum::<usize>()
    }

    fn position(&self, letter: usize) -> usize {
        let before = self.letters.iter().take(letter);
        self.start + before.map(|&length| usize::from(length)).sum::<usize>()
    }

    /// The number of the letter at a position.
    fn letter(&self, position: usize) -> usize {
        let mut end = self.start;
        let before = self.letters.iter().take_while(|&&length| {
            end += usize::from(length);
            end <= position
        });
        before.count()
    }
}

/// The nodes of the last frame. A screen reader names them when it moves the selection.
#[derive(Default)]
pub struct Spoken {
    pieces: Vec<Piece>,
}

impl Spoken {
    /// Adds the text to the node of the field.
    pub fn describe(
        shown: &Shown,
        text: &str,
        (anchor, head): (usize, usize),
        builder: &mut A11ySubtreeBuilder,
    ) -> Self {
        let mut pieces = Vec::new();
        for row in 0..shown.rows.count() {
            let part = shown.rows.part_with_break(row);
            if part.is_empty() && row + 1 < shown.rows.count() {
                continue;
            }
            let letters = lengths(&text[part.clone()]);
            let mut start = part.start;
            // An empty text also has one node, where the cursor is.
            for letters in letters
                .chunks(LETTERS)
                .chain(letters.is_empty().then_some(&[][..]))
            {
                let piece = Piece {
                    node: builder.synthetic_node_id(start),
                    row,
                    start,
                    letters: letters.to_vec(),
                };
                start = piece.end();
                pieces.push(piece);
            }
        }
        for (number, piece) in pieces.iter().enumerate() {
            let mut node = node(piece, shown, text);
            let beside = |other: Option<usize>| {
                let other = pieces.get(other?)?;
                (other.row == piece.row).then_some(other.node)
            };
            if let Some(previous) = beside(number.checked_sub(1)) {
                node.set_previous_on_line(previous);
            }
            if let Some(next) = beside(Some(number + 1)) {
                node.set_next_on_line(next);
            }
            builder.push_child(piece.node, node);
        }
        let spoken = Self { pieces };
        if let (Some(anchor), Some(focus)) = (spoken.place(anchor), spoken.place(head)) {
            let parent = builder.parent_node();
            parent.set_text_selection(TextSelection { anchor, focus });
            parent.add_action(Action::SetTextSelection);
        }
        spoken
    }

    /// The positions of a selection that a screen reader made.
    pub fn positions(&self, selection: &TextSelection) -> Option<(usize, usize)> {
        let position = |place: &TextPosition| {
            let piece = self.pieces.iter().find(|piece| piece.node == place.node)?;
            Some(piece.position(place.character_index))
        };
        Some((position(&selection.anchor)?, position(&selection.focus)?))
    }

    pub fn place(&self, position: usize) -> Option<TextPosition> {
        let after = self.pieces.partition_point(|piece| piece.start <= position);
        let piece = self.pieces.get(after.saturating_sub(1))?;
        Some(TextPosition {
            node: piece.node,
            character_index: piece.letter(position),
        })
    }

    /// What a screen reader learns about the row at a position.
    #[cfg(test)]
    pub fn node_at(&self, position: usize, shown: &Shown, text: &str) -> Option<Node> {
        let id = self.place(position)?.node;
        let piece = self.pieces.iter().find(|piece| piece.node == id)?;
        Some(node(piece, shown, text))
    }
}

/// The bytes of each letter. A letter that is too long for the interface goes sign by sign.
fn lengths(text: &str) -> Vec<u8> {
    let letters = text.graphemes(true).flat_map(|letter| {
        let whole = u8::try_from(letter.len()).ok();
        let signs = whole.is_none().then(|| letter.chars());
        let signs = signs
            .into_iter()
            .flatten()
            .map(|sign| sign.len_utf8() as u8);
        whole.into_iter().chain(signs)
    });
    letters.collect()
}

fn node(piece: &Piece, shown: &Shown, text: &str) -> Node {
    let value = &text[piece.start..piece.end()];
    let mut places = vec![piece.start];
    for &length in &piece.letters {
        places.push(places[places.len() - 1] + usize::from(length));
    }
    let left = shown.rows.x(piece.row, piece.start);
    let across: Vec<Pixels> = places
        .iter()
        .map(|&place| shown.rows.x(piece.row, place) - left)
        .collect();
    let words = value.split_word_bound_indices().filter(|(_, word)| {
        let first = word.chars().next();
        !first.is_some_and(char::is_whitespace)
    });
    let starts = words.filter_map(|(start, _)| {
        let letter = places.binary_search(&(piece.start + start)).ok()?;
        u8::try_from(letter).ok()
    });
    let area = Bounds::new(
        shown.origin() + point(left, shown.rows.height() * piece.row as f32),
        size(across[across.len() - 1], shown.rows.height()),
    );
    let scaled = |length: Pixels| f64::from(f32::from(length) * shown.scale);
    let mut node = Node::new(Role::TextRun);
    node.set_value(value);
    node.set_word_starts(starts.collect::<Vec<u8>>());
    node.set_character_positions(
        across[..piece.letters.len()]
            .iter()
            .map(|&place| f32::from(place) * shown.scale)
            .collect::<Vec<f32>>(),
    );
    node.set_character_widths(
        across
            .windows(2)
            .map(|pair| f32::from(pair[1] - pair[0]) * shown.scale)
            .collect::<Vec<f32>>(),
    );
    node.set_character_lengths(piece.letters.clone());
    // Without a direction, a screen reader does not learn where the letters are.
    node.set_text_direction(TextDirection::LeftToRight);
    node.set_bounds(Rect {
        x0: scaled(area.left()),
        y0: scaled(area.top()),
        x1: scaled(area.right()),
        y1: scaled(area.bottom()),
    });
    node
}
