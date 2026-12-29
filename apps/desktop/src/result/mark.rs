//! The color and the shape of each series, so nobody needs to tell colors apart.

use gpui::{
    App, Hsla, IntoElement, PathBuilder, Pixels, Point, Styled, Window, canvas, fill, point, px,
    size,
};

use crate::theme::{Theme, theme, u};

/// Half of the box of a mark beside a name.
const HALF: f32 = 6.0;
/// Half of the size of a mark.
const RADIUS: f32 = 4.0;
/// The sides of a diamond stand closer to its center than its points, so it is larger than a circle with the same weight.
const DIAMOND: f32 = 1.12;
/// Half of the height of the piece of band beside a name.
const BAND: f32 = 5.0;
/// Width of the ring that separates a mark from the lines behind it.
const RING: f32 = 2.0;

/// What a mark stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Series {
    /// The number of the person.
    Own,
    /// The number of the group.
    Group,
    /// The band of most organizations.
    Most,
}

impl Series {
    pub fn color(self, colors: &Theme) -> Hsla {
        match self {
            Self::Own => colors.own,
            Self::Group => colors.group,
            Self::Most => colors.group_soft,
        }
    }
}

/// Paints a shape around a place.
fn paint(of: Series, center: Point<Pixels>, radius: Pixels, color: Hsla, window: &mut Window) {
    let mut path = PathBuilder::fill();
    match of {
        Series::Own => {
            let [top, right, bottom, left] = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)]
                .map(|(x, y)| center + point(radius * x, radius * y));
            path.add_polygon(&[top, right, bottom, left], true);
        }
        Series::Group => {
            let side = point(radius, px(0.0));
            let radii = point(radius, radius);
            path.move_to(center - side);
            path.arc_to(radii, px(0.0), false, true, center + side);
            path.arc_to(radii, px(0.0), false, true, center - side);
            path.close();
        }
        Series::Most => return,
    }
    // A shape of some pixels always has a surface to paint.
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// Paints a point of a chart, with a ring in the color of the page.
pub fn paint_point(
    of: Series,
    center: Point<Pixels>,
    scale: f32,
    colors: &Theme,
    window: &mut Window,
) {
    let pixels = |size: f32| u(size * scale).to_pixels(window.rem_size());
    let (radius, ring) = match of {
        // The same width beside a side needs more at the points.
        Series::Own => (
            RADIUS * DIAMOND,
            RADIUS.mul_add(DIAMOND, RING * 2_f32.sqrt()),
        ),
        Series::Group | Series::Most => (RADIUS, RADIUS + RING),
    };
    let (radius, ring) = (pixels(radius), pixels(ring));
    paint(of, center, ring, colors.surface, window);
    paint(of, center, radius, of.color(colors), window);
}

/// The mark beside the name of a series.
pub fn mark(of: Series, cx: &App) -> impl IntoElement + use<> {
    let color = of.color(&theme(cx));
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let pixels = |size: f32| u(size).to_pixels(window.rem_size());
            match of {
                Series::Own => {
                    let radius = pixels(RADIUS * DIAMOND);
                    paint(of, bounds.center(), radius, color, window);
                }
                Series::Group => {
                    let radius = pixels(RADIUS);
                    paint(of, bounds.center(), radius, color, window);
                }
                Series::Most => {
                    let mut band = bounds;
                    band.size = size(bounds.size.width, pixels(BAND * 2.0));
                    band.origin.y += pixels(HALF - BAND);
                    window.paint_quad(fill(band, color));
                }
            }
        },
    )
    .flex_none()
    .size(u(HALF * 2.0))
}
