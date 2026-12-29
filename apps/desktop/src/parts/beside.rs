//! A panel beside a long column, which stays visible while the column scrolls.

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Rems, Style, Window, point, px,
};

/// Keeps its content at the top of the area that scrolls. Its place in the page has the height of the column beside it.
pub struct Beside {
    width: Rems,
    above: Rems,
    content: AnyElement,
}

impl Beside {
    /// A panel with this width. While the page is scrolled, the panel keeps the space `above` to the top of the area.
    pub fn new(width: Rems, above: Rems, content: impl IntoElement) -> Self {
        Self {
            width,
            above,
            content: content.into_any_element(),
        }
    }
}

/// How far the content goes down inside its place, to stay `above` below the top of the visible part. A content that is higher than the visible part stays where it is, because its end would never be visible.
fn lowered(
    place: Bounds<Pixels>,
    content: Pixels,
    visible: Bounds<Pixels>,
    above: Pixels,
) -> Pixels {
    if content + above > visible.size.height {
        return px(0.0);
    }
    let room = (place.size.height - content).max(px(0.0));
    (visible.top() + above - place.top()).max(px(0.0)).min(room)
}

impl Element for Beside {
    /// The layout of the content.
    type RequestLayoutState = LayoutId;
    type PrepaintState = ();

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
    ) -> (LayoutId, LayoutId) {
        let content = self.content.request_layout(window, cx);
        let mut style = Style::default();
        style.size.width = self.width.into();
        style.flex_shrink = 0.0;
        (window.request_layout(style, [content], cx), content)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        place: Bounds<Pixels>,
        content: &mut LayoutId,
        window: &mut Window,
        cx: &mut App,
    ) {
        let height = window.layout_bounds(*content).size.height;
        let visible = window.content_mask().bounds;
        let above = self.above.to_pixels(window.rem_size());
        let down = lowered(place, height, visible, above);
        window.with_element_offset(point(px(0.0), down), |window| {
            self.content.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut LayoutId,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.content.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    fn down(top: f32, content: f32) -> f32 {
        let area =
            |y: f32, height: f32| Bounds::new(point(px(0.0), px(y)), size(px(200.0), px(height)));
        lowered(area(top, 1000.0), px(content), area(50.0, 600.0), px(24.0)).into()
    }

    #[test]
    fn the_content_starts_at_the_top_of_its_place() {
        assert_eq!(down(120.0, 300.0), 0.0);
        assert_eq!(down(74.0, 300.0), 0.0);
    }

    #[test]
    fn the_content_stays_visible_while_its_place_scrolls() {
        assert_eq!(down(-250.0, 300.0), 324.0);
    }

    #[test]
    fn the_content_never_leaves_its_place() {
        assert_eq!(down(-900.0, 300.0), 700.0);
    }

    #[test]
    fn a_content_that_does_not_fit_scrolls_with_the_page() {
        assert_eq!(down(-250.0, 700.0), 0.0);
        assert_eq!(down(-250.0, 580.0), 0.0);
        assert_eq!(down(-250.0, 576.0), 324.0);
    }
}
