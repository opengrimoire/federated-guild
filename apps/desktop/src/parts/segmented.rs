//! A choice between a few values that are all visible.

use std::rc::Rc;

use gpui::{
    App, ElementId, IntoElement, RenderOnce, Role, SharedString, Toggled, Window, div, prelude::*,
};

use crate::app::keys::{ScrollBy, Step};
use crate::parts::detail::Detail;
use crate::parts::focus::{own_focus, place_of};
use crate::parts::labelled::Around;
use crate::parts::options::after;
use crate::parts::style::{CONTROL, TextStyles};
use crate::theme::{theme, u};

/// Smallest width of a value. In a narrow place the values go to the next line.
const NARROW: f32 = 80.0;

type Choose<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

/// A choice between a few values that are always possible. It is one stop of the keyboard, and the arrows choose.
#[derive(IntoElement)]
pub struct Segmented<T: Clone + PartialEq + 'static> {
    id: ElementId,
    around: Around,
    choices: Vec<(T, SharedString)>,
    value: T,
    choose: Option<Choose<T>>,
}

impl<T: Clone + PartialEq + 'static> Segmented<T> {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        choices: Vec<(T, SharedString)>,
        value: T,
    ) -> Self {
        Self {
            id: id.into(),
            around: Around {
                label: label.into(),
                ..Around::default()
            },
            choices,
            value,
            choose: None,
        }
    }

    /// The page shows what it asks for in another way. A screen reader still says it.
    pub fn without_label(mut self) -> Self {
        self.around.hides_label = true;
        self
    }

    /// The label stands beside the control and has this width, as in a row of a form. In a narrow place the control goes below it.
    pub fn beside(mut self, label: f32) -> Self {
        self.around.beside = Some(label);
        self
    }

    /// A question mark beside the label that explains the control.
    pub fn help(mut self, id: impl Into<ElementId>, text: impl Into<Detail>) -> Self {
        self.around.help = Some((id.into(), text.into()));
        self
    }

    /// A text below that helps to choose.
    pub fn note(mut self, note: Option<SharedString>) -> Self {
        self.around.note = note;
        self
    }

    /// What happens with another value.
    pub fn on_choose(mut self, choose: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.choose = Some(Rc::new(choose));
        self
    }
}

impl<T: Clone + PartialEq + 'static> RenderOnce for Segmented<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx);
        let focus = own_focus(&self.id, window, cx);
        // Only the control with the focus says where it is, because a page can have many of them.
        let is_focused = focus.is_focused(window);
        let count = self.choices.len();
        let chosen = self
            .choices
            .iter()
            .position(|(value, _)| *value == self.value);
        let labels: Vec<SharedString> = self
            .choices
            .iter()
            .map(|(_, label)| label.clone())
            .collect();
        let (choices, choose) = (Rc::new(self.choices), self.choose);
        let choose = Rc::new(move |at: usize, window: &mut Window, cx: &mut App| {
            if chosen != Some(at)
                && let Some(choose) = &choose
            {
                choose(&choices[at].0, window, cx);
            }
        });
        let values = labels.into_iter().enumerate().map(|(at, label)| {
            let is_chosen = chosen == Some(at);
            let choose = choose.clone();
            div()
                .id(("value", at))
                .debug_selector(move || format!("value-{at}"))
                .role(Role::RadioButton)
                .aria_label(label.clone())
                .aria_toggled(if is_chosen {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .aria_position_in_set(at + 1)
                .aria_size_of_set(count)
                .when(is_chosen && is_focused, |value| {
                    value.aria_active_descendant()
                })
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .min_w(u(NARROW))
                .min_h(u(CONTROL - 2.0))
                .px(u(8.0))
                .pt(u(2.0))
                .bg(colors.surface)
                .border_b_2()
                .map(|value| {
                    if is_chosen {
                        value.border_color(colors.accent).text_color(colors.text)
                    } else {
                        value
                            .border_color(gpui::transparent_black())
                            .text_color(colors.text_2)
                    }
                })
                .hover(move |style| style.bg(colors.hover))
                .on_click(move |_, window, cx| choose(at, window, cx))
                .child(label)
        });
        let label = self.around.label.clone();
        let control = div()
            .id(self.id)
            .role(Role::RadioGroup)
            .aria_label(label)
            .when_some(self.around.description(), |control, text| {
                control.aria_description(text)
            })
            .relative()
            .flex()
            .flex_wrap()
            .gap(gpui::px(1.0))
            .overflow_hidden()
            .rounded(u(6.0))
            .border_1()
            .border_color(colors.rule_strong)
            .bg(colors.rule)
            .children(values)
            .track_focus(&focus)
            .child(place_of(&focus))
            .focus_visible(move |style| style.border_color(colors.select))
            .on_action(move |action: &ScrollBy, window, cx| match action.0 {
                step @ (Step::Up | Step::Down | Step::Left | Step::Right) => {
                    if let Some(next) = after(step, chosen, count) {
                        choose(next, window, cx);
                    }
                }
                _ => cx.propagate(),
            });
        self.around.show(control, cx).body()
    }
}
