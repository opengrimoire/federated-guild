//! A line of a list that opens its page.

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FocusHandle, FontWeight, IntoElement,
    ParentElement, RenderOnce, Role, SharedString, Toggled, Window, div, prelude::*,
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
    is_chosen: Option<bool>,
    focus: Option<FocusHandle>,
    content: Vec<AnyElement>,
}

impl Row {
    /// A line with the text that a screen reader says for it.
    pub fn new(id: impl Into<ElementId>, spoken: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            spoken: spoken.into(),
            press: None,
            is_chosen: None,
            focus: None,
            content: Vec::new(),
        }
    }

    /// The line is one of a list where a person chooses one, and this says whether it is the chosen one.
    pub fn chosen(mut self, is_chosen: bool) -> Self {
        self.is_chosen = Some(is_chosen);
        self
    }

    /// The focus of the line, for a page that moves it from one line to another. It has to be a stop of the keyboard.
    pub fn focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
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
        let focus = self.focus;
        let focus = focus.unwrap_or_else(|| own_focus(&self.id, window, cx));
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
            .when_some(self.is_chosen, |row, is_chosen| {
                let toggled = if is_chosen {
                    Toggled::True
                } else {
                    Toggled::False
                };
                row.aria_toggled(toggled).when(is_chosen, |row| {
                    row.bg(colors.hover).font_weight(FontWeight::MEDIUM)
                })
            })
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
