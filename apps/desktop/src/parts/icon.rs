//! Icons.

use gpui::{
    App, IntoElement, RenderOnce, StyleRefinement, Transformation, Window, percentage, prelude::*,
    svg,
};

use crate::assets::Icon;
use crate::theme::u;

/// An icon with the color of the text around it.
#[derive(IntoElement)]
pub struct IconView {
    icon: Icon,
    is_turned: bool,
    style: StyleRefinement,
}

/// An icon of 16 pixels.
pub fn icon(icon: Icon) -> IconView {
    IconView {
        icon,
        is_turned: false,
        style: StyleRefinement::default(),
    }
    .size(u(16.0))
    .flex_none()
}

impl IconView {
    /// Turns it upside down, as the arrow of an open menu.
    pub fn turned(mut self, is_turned: bool) -> Self {
        self.is_turned = is_turned;
        self
    }
}

impl Styled for IconView {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for IconView {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        // GPUI draws an icon only with a color of its own.
        let color = self.style.text.color.unwrap_or(window.text_style().color);
        let mut drawing = svg().path(self.icon.path());
        *drawing.style() = self.style;
        if self.is_turned {
            drawing = drawing.with_transformation(Transformation::rotate(percentage(0.5)));
        }
        drawing.text_color(color)
    }
}
