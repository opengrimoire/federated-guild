//! A menu that opens beside its control.

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Div, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, ParentElement, Pixels, Position, Stateful, Style,
    Styled, Window, anchored, deferred, div, point, prelude::*, px, relative, size,
};

use crate::parts::frame::inside;
use crate::parts::scroll::stop_scrolling;
use crate::theme::{theme, u};

/// Layer of a popup, which can be on a dialog.
pub const POPUP: usize = 3;
/// Space between a popup and its control.
pub const SPACE: f32 = 6.0;
/// Space around the lines of a popup. Its scrollbar is there.
pub const EDGE: f32 = 6.0;
/// Largest height of a menu. A longer one scrolls inside.
const HEIGHT: f32 = 306.0;
/// Space between a popup and the edge of the window.
const MARGIN: f32 = 8.0;

/// The side of the control that a popup shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// A popup next to its control, over everything else. The control needs a relative position.
///
/// It opens below, or above if it does not fit there and has more space above. It is at least as wide as the control. A press or the wheel outside of it only closes it: if the press also reached the control, it would open the popup again.
pub fn popup(
    menu: Stateful<Div>,
    side: Side,
    close: impl Fn(&mut Window, &mut App) + Clone + 'static,
    window: &Window,
    cx: &App,
) -> Div {
    let colors = theme(cx);
    let around = window.viewport_size();
    let scrolled = close.clone();
    let menu = menu
        .occlude()
        .flex()
        .flex_col()
        .p(u(EDGE))
        .rounded(u(8.0))
        .border_1()
        .border_color(colors.rule)
        .bg(colors.raised)
        .text_color(colors.text)
        .shadow_md();
    div()
        .absolute()
        .inset_0()
        .child(
            deferred(
                anchored().position(point(px(0.0), px(0.0))).child(
                    div()
                        .occlude()
                        .w(around.width)
                        .h(around.height)
                        .on_any_mouse_down(move |_, window, cx| {
                            cx.stop_propagation();
                            close(window, cx);
                        })
                        .on_scroll(move |_, window, cx| {
                            // The rest of the movement belongs to nobody.
                            stop_scrolling(cx);
                            scrolled(window, cx);
                        }),
                ),
            )
            .with_priority(POPUP),
        )
        .child(
            deferred(Beside {
                side,
                menu: Some(menu),
            })
            .with_priority(POPUP + 1),
        )
}

/// Where a menu goes, beside its control.
#[derive(Debug, PartialEq)]
struct Room {
    /// Largest height of the menu.
    height: Pixels,
    below: Pixels,
}

impl Room {
    fn new(control: Bounds<Pixels>, window: Bounds<Pixels>, space: Pixels) -> Self {
        let below = window.bottom() - control.bottom() - space;
        let above = control.top() - space - window.top();
        Self {
            height: below.max(above).max(px(0.0)),
            below,
        }
    }

    /// The corner of a menu with this size. A menu that fits on no side was made as high as the larger one.
    fn corner(
        &self,
        menu: gpui::Size<Pixels>,
        side: Side,
        control: Bounds<Pixels>,
        window: Bounds<Pixels>,
        space: Pixels,
    ) -> gpui::Point<Pixels> {
        let left = match side {
            Side::Left => control.left(),
            Side::Right => control.right() - menu.width,
        };
        let left = left.min(window.right() - menu.width).max(window.left());
        let top = if menu.height <= self.below {
            control.bottom() + space
        } else {
            control.top() - space - menu.height
        };
        point(left, top)
    }
}

/// Puts a menu beside the area that it covers.
struct Beside {
    side: Side,
    menu: Option<Stateful<Div>>,
}

impl Element for Beside {
    type RequestLayoutState = ();
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            position: Position::Absolute,
            size: size(relative(1.0).into(), relative(1.0).into()),
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        control: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let menu = self.menu.take()?;
        let rem = window.rem_size();
        let space = u(SPACE).to_pixels(rem);
        let area = inside(window).inset(px(MARGIN));
        let room = Room::new(control, area, space);
        let mut menu = menu
            .min_w(control.size.width.min(area.size.width))
            .max_w(area.size.width)
            .max_h(room.height.min(u(HEIGHT).to_pixels(rem)))
            .into_any_element();
        let available = area.size.map(AvailableSpace::Definite);
        let size = menu.layout_as_root(available, window, cx);
        let corner = room.corner(size, self.side, control, area, space);
        menu.prepaint_at(corner, window, cx);
        Some(menu)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        menu: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(menu) = menu {
            menu.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACE: Pixels = px(6.0);

    fn window() -> Bounds<Pixels> {
        Bounds::new(point(px(8.0), px(8.0)), size(px(784.0), px(584.0)))
    }

    fn control(x: f32, y: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(176.0), px(32.0)))
    }

    fn corner(x: f32, y: f32, side: Side, width: f32, height: f32) -> (f32, f32) {
        let room = Room::new(control(x, y), window(), SPACE);
        let height = px(height).min(room.height);
        let corner = room.corner(
            size(px(width), height),
            side,
            control(x, y),
            window(),
            SPACE,
        );
        (corner.x.into(), corner.y.into())
    }

    #[test]
    fn a_menu_opens_below_while_it_fits() {
        assert_eq!(
            corner(100.0, 100.0, Side::Left, 200.0, 300.0),
            (100.0, 138.0)
        );
        assert_eq!(
            corner(100.0, 400.0, Side::Left, 200.0, 154.0),
            (100.0, 438.0)
        );
    }

    #[test]
    fn a_menu_opens_above_only_with_more_space_there() {
        assert_eq!(
            corner(100.0, 400.0, Side::Left, 200.0, 155.0),
            (100.0, 239.0)
        );
        // The menu gets the height above and touches the edge.
        assert_eq!(corner(100.0, 400.0, Side::Left, 200.0, 900.0), (100.0, 8.0));
        assert_eq!(
            corner(100.0, 100.0, Side::Left, 200.0, 900.0),
            (100.0, 138.0)
        );
    }

    #[test]
    fn a_menu_stays_in_the_window() {
        assert_eq!(corner(600.0, 100.0, Side::Left, 300.0, 50.0).0, 492.0);
        assert_eq!(corner(20.0, 100.0, Side::Right, 300.0, 50.0).0, 8.0);
        assert_eq!(corner(500.0, 100.0, Side::Right, 300.0, 50.0).0, 376.0);
    }
}
