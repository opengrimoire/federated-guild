//! The scale of the space between things, and the two parts that put it there.
//!
//! A page takes a name of the scale and never writes a number. A name is a length for every method of padding, margin and gap, so `.gap(M)` works.

use gpui::{DefiniteLength, Div, Length, Rems, Styled, div};

use crate::theme::u;

/// One value of the scale, in pixels of the usual zoom.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Space(f32);

/// Between a label and its hint, between the lines of one item.
pub const XS: Space = Space(4.0);
/// Between an icon and its text, between two buttons.
pub const S: Space = Space(8.0);
/// Between the rows of a form, inside a row.
pub const M: Space = Space(12.0);
/// Inside a panel, between the items of a group.
pub const L: Space = Space(16.0);
/// Between the groups of a section.
pub const XL: Space = Space(24.0);
/// Between sections, and between the columns.
pub const XXL: Space = Space(32.0);

impl Space {
    /// The value in pixels of the usual zoom.
    pub const fn pixels(self) -> f32 {
        self.0
    }
}

impl From<Space> for Rems {
    fn from(space: Space) -> Self {
        u(space.0)
    }
}

impl From<Space> for DefiniteLength {
    fn from(space: Space) -> Self {
        Rems::from(space).into()
    }
}

impl From<Space> for Length {
    fn from(space: Space) -> Self {
        Rems::from(space).into()
    }
}

/// A column with the same space between its children.
pub fn stack(between: Space) -> Div {
    div().flex().flex_col().gap(between)
}

/// A row with the same space between its children, which are centered on its height.
pub fn line(between: Space) -> Div {
    div().flex().items_center().gap(between)
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, IntoElement, ParentElement, Render, TestAppContext, VisualTestContext, Window,
        prelude::*, px,
    };

    use super::*;
    use crate::theme::{ROOT, root};
    use guild_app::Percent;

    const SCALE: [(&str, Space, f32); 6] = [
        ("XS", XS, 4.0),
        ("S", S, 8.0),
        ("M", M, 12.0),
        ("L", L, 16.0),
        ("XL", XL, 24.0),
        ("XXL", XXL, 32.0),
    ];

    /// A stack and a line of two squares for each name of the scale.
    struct Sample;

    impl Render for Sample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let square = |name: String| div().debug_selector(move || name).size(px(10.0));
            let pairs = SCALE.iter().map(|(name, space, _)| {
                let pair = |part: Div, kind: &str| {
                    part.child(square(format!("{kind}-{name}-0")))
                        .child(square(format!("{kind}-{name}-1")))
                };
                div()
                    .flex()
                    .child(pair(stack(*space), "stack"))
                    .child(pair(line(*space), "line"))
            });
            div().size_full().children(pairs)
        }
    }

    /// The space between the two squares of each name, in a stack and in a line.
    fn between(cx: &mut VisualTestContext) -> Vec<(f32, f32)> {
        let mut place = |name: String| {
            let name: &'static str = name.leak();
            cx.debug_bounds(name).unwrap()
        };
        let spaces = SCALE.iter().map(|(name, ..)| {
            let (above, below) = (
                place(format!("stack-{name}-0")),
                place(format!("stack-{name}-1")),
            );
            let (left, right) = (
                place(format!("line-{name}-0")),
                place(format!("line-{name}-1")),
            );
            (
                f32::from(below.top() - above.bottom()),
                f32::from(right.left() - left.right()),
            )
        });
        spaces.collect()
    }

    #[test]
    fn the_scale_has_six_values_that_grow() {
        let values: Vec<f32> = SCALE.iter().map(|(_, space, _)| space.pixels()).collect();
        assert_eq!(values, [4.0, 8.0, 12.0, 16.0, 24.0, 32.0]);
    }

    #[gpui::test]
    fn each_name_has_its_value_and_follows_the_zoom(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Sample);
        for zoom in [Percent(100), Percent(200), Percent(50)] {
            let rem = root(zoom);
            cx.update(|window, _| {
                window.set_rem_size(px(rem));
                window.refresh();
            });
            cx.run_until_parked();
            for ((name, _, value), (in_stack, in_line)) in SCALE.iter().zip(between(cx)) {
                let expected = value * rem / ROOT;
                assert!(
                    (in_stack - expected).abs() < 0.01,
                    "{name} in a stack at {zoom:?}"
                );
                assert!(
                    (in_line - expected).abs() < 0.01,
                    "{name} in a line at {zoom:?}"
                );
            }
        }
    }
}
