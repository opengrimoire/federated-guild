//! The frame of the window: its edges, its shadow and its buttons.

use gpui::{
    AnyElement, App, Bounds, BoxShadow, CursorStyle, Decorations, Div, HitboxBehavior, IntoElement,
    MouseButton, ParentElement, Pixels, Point, ResizeEdge, Size, Stateful, Styled, Tiling, Window,
    WindowControlArea, canvas, div, point, prelude::*, px,
};

use crate::app::keys::CloseApp;
use crate::assets::Icon;
use crate::parts::icon::icon;
use crate::parts::style::SMALL_CONTROL;
use crate::parts::tooltip::{TOOLTIP_DELAY, tooltip};
use crate::texts::{common, language};
use crate::theme::{ROOT, theme, u};

/// Space around the window for its shadow, where the pointer changes the size.
const EDGE: Pixels = px(10.0);
/// Radius of the corners.
const RADIUS: Pixels = px(12.0);

/// Puts the content in a window that draws its own edges when the system does not.
pub fn frame(content: impl IntoElement, window: &mut Window, cx: &App) -> AnyElement {
    let colors = theme(cx);
    let Decorations::Client { tiling } = window.window_decorations() else {
        window.set_client_inset(px(0.0));
        return div().size_full().bg(colors.frame).child(content).into_any();
    };
    window.set_client_inset(EDGE);
    let inside = div()
        .size_full()
        .overflow_hidden()
        .bg(colors.frame)
        .border_color(colors.rule)
        .when(!tiling.top, |div| div.border_t_1())
        .when(!tiling.bottom, |div| div.border_b_1())
        .when(!tiling.left, |div| div.border_l_1())
        .when(!tiling.right, |div| div.border_r_1())
        .when(!tiling.is_tiled(), |div| {
            div.shadow(vec![
                BoxShadow::new(px(0.0), px(1.0), colors.shadow).blur_radius(EDGE / 2.0),
            ])
        })
        .cursor(CursorStyle::Arrow)
        // The edges are outside this part.
        .on_mouse_move(|_, _, cx| cx.stop_propagation());
    div()
        .id("edges")
        .size_full()
        .bg(gpui::transparent_black())
        .child(edges(tiling).absolute().size_full())
        .when(!tiling.top, |div| div.pt(EDGE))
        .when(!tiling.bottom, |div| div.pb(EDGE))
        .when(!tiling.left, |div| div.pl(EDGE))
        .when(!tiling.right, |div| div.pr(EDGE))
        .on_mouse_move(|_, window, _| window.refresh())
        .on_mouse_down(MouseButton::Left, move |event, window, _| {
            if let Some(edge) = edge(event.position, window.viewport_size(), tiling) {
                window.start_window_resize(edge);
            }
        })
        .child(round_as_window(inside, window).child(content))
        .into_any()
}

/// The window without the space for its shadow.
pub fn inside(window: &Window) -> Bounds<Pixels> {
    let size = window.viewport_size();
    let Decorations::Client { tiling } = window.window_decorations() else {
        return Bounds::new(point(px(0.0), px(0.0)), size);
    };
    let space = |tiled: bool| if tiled { px(0.0) } else { EDGE };
    Bounds::from_corners(
        point(space(tiling.left), space(tiling.top)),
        point(
            size.width - space(tiling.right),
            size.height - space(tiling.bottom),
        ),
    )
}

/// The width of the window in pixels of the usual zoom. A zoom of 200% in a window of 1280 pixels gives 640, so a layout that asks here has less room when everything is larger.
pub fn usual_width(window: &Window) -> f32 {
    inside(window).size.width / window.rem_size() * ROOT
}

/// Rounds the corners of a part that covers the whole window. GPUI does not cut it at those corners.
pub fn round_as_window<T: Styled + FluentBuilder>(part: T, window: &Window) -> T {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return part;
    };
    round_bottom_as_window(part, window)
        .when(!(tiling.top || tiling.left), |part| part.rounded_tl(RADIUS))
        .when(!(tiling.top || tiling.right), |part| {
            part.rounded_tr(RADIUS)
        })
}

/// Rounds the corners of a part that covers the bottom of the window.
pub fn round_bottom_as_window<T: Styled + FluentBuilder>(part: T, window: &Window) -> T {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return part;
    };
    part.when(!(tiling.bottom || tiling.left), |part| {
        part.rounded_bl(RADIUS)
    })
    .when(!(tiling.bottom || tiling.right), |part| {
        part.rounded_br(RADIUS)
    })
}

/// Shows the right pointer over the edges.
fn edges(tiling: Tiling) -> gpui::Canvas<gpui::Hitbox> {
    canvas(
        |_, window, _| {
            window.insert_hitbox(
                Bounds::new(point(px(0.0), px(0.0)), window.viewport_size()),
                HitboxBehavior::Normal,
            )
        },
        move |_, hitbox, window, _| {
            if let Some(edge) = edge(window.mouse_position(), window.viewport_size(), tiling) {
                window.set_cursor_style(pointer(edge), &hitbox);
            }
        },
    )
}

fn pointer(edge: ResizeEdge) -> CursorStyle {
    match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}

/// The edge under the pointer. The corners are larger, so that they are easy to reach.
///
/// `size` is the one that the window has now. The bounds of a maximized window are those that it goes
/// back to, and they would put edges in the middle of it. A tiled side has no edge.
fn edge(position: Point<Pixels>, size: Size<Pixels>, tiling: Tiling) -> Option<ResizeEdge> {
    let corner = EDGE * 2.0;
    let near = |distance: Pixels| {
        (
            !tiling.top && position.y < distance,
            !tiling.bottom && position.y > size.height - distance,
        )
    };
    let beside = |distance: Pixels| {
        (
            !tiling.left && position.x < distance,
            !tiling.right && position.x > size.width - distance,
        )
    };
    let (top, bottom) = near(EDGE);
    let (left, right) = beside(EDGE);
    if !(top || bottom || left || right) {
        return None;
    }
    let (high, low) = near(corner);
    let (start, end) = beside(corner);
    Some(match (high, low, start, end) {
        (true, _, true, _) => ResizeEdge::TopLeft,
        (true, _, _, true) => ResizeEdge::TopRight,
        (_, true, true, _) => ResizeEdge::BottomLeft,
        (_, true, _, true) => ResizeEdge::BottomRight,
        _ if top => ResizeEdge::Top,
        _ if bottom => ResizeEdge::Bottom,
        _ if left => ResizeEdge::Left,
        _ => ResizeEdge::Right,
    })
}

/// Makes a part of the frame move the window, as a title bar does.
pub fn moves_window(part: Stateful<Div>) -> Stateful<Div> {
    part.window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, |event, window, _| {
            if event.click_count == 1 && cfg!(not(target_os = "windows")) {
                window.start_window_move();
            }
        })
        .on_mouse_down(MouseButton::Right, |event, window, _| {
            window.show_window_menu(event.position);
        })
        .on_click(|event, window, _| {
            if event.click_count() == 2 {
                window.zoom_window();
            }
        })
}

/// The buttons of the window.
pub fn window_buttons(window: &Window, cx: &App) -> Div {
    let language = language(cx);
    let can = window.window_controls();
    let (size_icon, size_label) = if window.is_maximized() {
        (Icon::Restore, common::restore(language))
    } else {
        (Icon::Maximize, common::maximize(language))
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(6.0))
        .when(can.minimize, |buttons| {
            buttons.child(
                window_button(
                    "minimize",
                    Icon::Minimize,
                    common::minimize(language),
                    WindowControlArea::Min,
                    cx,
                )
                .on_click(|_, window, _| window.minimize_window()),
            )
        })
        .when(can.maximize, |buttons| {
            buttons.child(
                window_button(
                    "maximize",
                    size_icon,
                    size_label,
                    WindowControlArea::Max,
                    cx,
                )
                .on_click(|_, window, _| window.zoom_window()),
            )
        })
        .child(
            window_button(
                "close",
                Icon::Close,
                common::close(language),
                WindowControlArea::Close,
                cx,
            )
            .on_click(|_, window, cx| window.dispatch_action(Box::new(CloseApp), cx)),
        )
}

fn window_button(
    id: &'static str,
    picture: Icon,
    label: &'static str,
    area: WindowControlArea,
    cx: &App,
) -> Stateful<Div> {
    let colors = theme(cx);
    let closes = matches!(area, WindowControlArea::Close);
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label)
        .window_control_area(area)
        .flex()
        .items_center()
        .justify_center()
        .size(u(SMALL_CONTROL))
        .rounded(u(6.0))
        .text_color(colors.text_2)
        .hover(move |style| {
            if closes {
                style.bg(colors.close).text_color(colors.on_close)
            } else {
                style.bg(colors.frame_hover)
            }
        })
        // A press on a button does not move the window.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(icon(picture).size(u(14.0)))
        .tooltip(move |_, cx| tooltip(label, cx))
        .tooltip_show_delay(TOOLTIP_DELAY)
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    #[test]
    fn the_corners_are_easier_to_reach_than_the_edges() {
        let window = size(px(400.0), px(300.0));
        let at = |x, y| edge(point(px(x), px(y)), window, Tiling::default());
        assert_eq!(at(200.0, 150.0), None);
        assert_eq!(at(15.0, 15.0), None);
        assert_eq!(at(15.0, 5.0), Some(ResizeEdge::TopLeft));
        assert_eq!(at(200.0, 5.0), Some(ResizeEdge::Top));
        assert_eq!(at(395.0, 150.0), Some(ResizeEdge::Right));
        assert_eq!(at(395.0, 285.0), Some(ResizeEdge::BottomRight));
    }

    #[test]
    fn a_tiled_side_has_no_edge() {
        let window = size(px(2560.0), px(1400.0));
        let at = |x, y, tiling| edge(point(px(x), px(y)), window, tiling);
        for (x, y) in [(2.0, 2.0), (2555.0, 700.0), (40.0, 1395.0), (1300.0, 805.0)] {
            assert_eq!(at(x, y, Tiling::tiled()), None);
        }
        let left_half = Tiling {
            right: false,
            ..Tiling::tiled()
        };
        assert_eq!(at(2.0, 700.0, left_half), None);
        assert_eq!(at(2555.0, 1395.0, left_half), Some(ResizeEdge::Right));
    }
}
