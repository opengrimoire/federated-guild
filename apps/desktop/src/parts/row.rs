//! A line of a list that opens its page.

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Window, div, prelude::*,
};

use crate::parts::focus::{own_focus, place_of};
use crate::parts::space::{Space, XS};
use crate::parts::style::{CONTROL, TextStyles};
use crate::theme::{theme, u};

/// Space between two lines of a list.
pub const BETWEEN: Space = XS;
/// From the edge of a line to its text: the space inside it and its edge.
const EDGE: f32 = 9.0;

/// What a line does when it is pressed.
type Press = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// A line that a person presses as a whole. A screen reader says it as one button, so it needs every text of its content.
#[derive(IntoElement)]
pub struct Row {
    id: ElementId,
    spoken: SharedString,
    press: Option<Press>,
    content: Vec<AnyElement>,
}

impl Row {
    /// A line with the text that a screen reader says for it.
    pub fn new(id: impl Into<ElementId>, spoken: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            spoken: spoken.into(),
            press: None,
            content: Vec::new(),
        }
    }

    /// What the line does.
    pub fn on_press(
        mut self,
        press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.press = Some(Box::new(press));
        self
    }
}

impl ParentElement for Row {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl RenderOnce for Row {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx);
        let focus = own_focus(&self.id, window, cx);
        let selector = self.id.clone();
        div()
            .id(self.id)
            .debug_selector(move || selector.to_string())
            .relative()
            .role(Role::Button)
            .aria_label(self.spoken)
            .track_focus(&focus)
            .child(place_of(&focus))
            .w_full()
            .min_h(u(CONTROL))
            .px(u(8.0))
            .py(u(8.0))
            .rounded(u(6.0))
            .border_1()
            .border_color(gpui::transparent_black())
            .body()
            .text_color(colors.text)
            .hover(move |style| style.bg(colors.hover))
            .focus_visible(move |style| style.border_color(colors.select))
            .when_some(self.press, |row, press| {
                row.on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    press(event, window, cx);
                })
            })
            .children(self.content)
    }
}

/// A list whose texts stand in line with the page. The space of a line is around its text, so the list is wider than the page on both sides.
pub fn in_line(list: impl IntoElement) -> Div {
    div().mx(u(-EDGE)).child(list)
}
