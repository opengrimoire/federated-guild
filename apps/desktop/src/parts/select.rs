//! A control that chooses one of several values from a list.

use std::rc::Rc;

use gpui::{
    App, ElementId, FocusHandle, FontWeight, IntoElement, RenderOnce, Role, SharedString, Window,
    div, prelude::*,
};

use crate::app::keys::{ScrollBy, Step};
use crate::assets::Icon;
use crate::parts::cut::cut;
use crate::parts::disabled::{DISABLED, says_disabled};
use crate::parts::focus::{own_focus, place_of};
use crate::parts::icon::icon;
use crate::parts::labelled::Around;
use crate::parts::list::{self, Kind, Line, Lines, List};
use crate::parts::options::Choice;
use crate::parts::popup::Side;
use crate::parts::style::{CONTROL, SMALL_CONTROL, TextStyles};
use crate::theme::{theme, u};

/// Width of a small one, which stands at the end of a row of the settings.
pub const SMALL_WIDTH: f32 = 176.0;
/// From this number of values on, the list has a place to search.
const MANY: usize = 12;

type Choose<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

/// A control that shows a value and opens the list of all values.
#[derive(IntoElement)]
pub struct Select<T: Clone + PartialEq + 'static> {
    id: ElementId,
    around: Around,
    choices: Vec<Choice<T>>,
    value: Option<T>,
    /// What it shows without a value.
    empty: SharedString,
    is_small: bool,
    is_disabled: bool,
    focus: Option<FocusHandle>,
    choose: Option<Choose<T>>,
}

impl<T: Clone + PartialEq + 'static> Select<T> {
    /// A control with its label above.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        choices: Vec<Choice<T>>,
        value: Option<T>,
    ) -> Self {
        Self {
            id: id.into(),
            around: Around {
                label: label.into(),
                ..Around::default()
            },
            choices,
            value,
            empty: SharedString::default(),
            is_small: false,
            is_disabled: false,
            focus: None,
            choose: None,
        }
    }

    /// What it shows while nothing is chosen.
    pub fn empty(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = text.into();
        self
    }

    /// The page shows what it asks for in another way. A screen reader still says it.
    pub fn without_label(mut self) -> Self {
        self.around.hides_label = true;
        self
    }

    /// A text below that helps to choose.
    pub fn note(mut self, note: Option<SharedString>) -> Self {
        self.around.note = note;
        self
    }

    /// What is wrong with the value.
    pub fn error(mut self, error: Option<SharedString>) -> Self {
        self.around.error = error;
        self
    }

    /// Makes it as small as the controls of the settings, without a label.
    pub fn small(mut self) -> Self {
        self.is_small = true;
        self.without_label()
    }

    /// Makes it impossible to open.
    pub fn disabled(mut self, is_disabled: bool) -> Self {
        self.is_disabled = is_disabled;
        self
    }

    /// Uses this handle, for a view that gives the focus to the control. It has to be a tab stop.
    pub fn focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    /// What happens with another value.
    pub fn on_choose(mut self, choose: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.choose = Some(Rc::new(choose));
        self
    }
}

impl<T: Clone + PartialEq + 'static> RenderOnce for Select<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx);
        let list = List::of(&self.id, window, cx);
        let focus = self
            .focus
            .unwrap_or_else(|| own_focus(&self.id, window, cx));
        let chosen = self.value.as_ref().and_then(|value| {
            self.choices
                .iter()
                .position(|choice| choice.value == *value)
        });
        let shown = chosen.map_or_else(|| self.empty.clone(), |at| self.choices[at].label.clone());
        let is_open = list.read(cx).is_open();
        let lines: Vec<Line> = (self.choices.iter().enumerate())
            .map(|(at, choice)| Line {
                label: choice.label.clone(),
                note: choice.note.clone(),
                unavailable: choice.unavailable.clone(),
                is_chosen: chosen == Some(at),
            })
            .collect();
        let (choices, choose) = (self.choices, self.choose);
        let searches = choices.len() >= MANY;
        let choose: list::Choose = Rc::new(move |line, window, cx| {
            if chosen != Some(line)
                && let Some(choose) = &choose
            {
                choose(&choices[line].value, window, cx);
            }
        });
        let label = self.around.label.clone();
        let popup = list::show(
            &list,
            Kind::Choice,
            label.clone(),
            Lines {
                all: &lines,
                choose: &choose,
            },
            Side::Left,
            window,
            cx,
        );
        let start = chosen.or(Some(0));
        let (pressed, stepped) = (list.downgrade(), list.downgrade());
        let is_small = self.is_small;
        let edge = if self.around.error.is_some() {
            colors.problem
        } else if is_small {
            colors.rule
        } else {
            colors.rule_strong
        };
        let control = div()
            .id(self.id)
            .role(Role::ComboBox)
            .aria_label(label)
            .aria_value(shown.clone())
            .aria_expanded(is_open)
            .when_some(self.around.description(), |control, text| {
                control.aria_description(text)
            })
            .flex()
            .items_center()
            .justify_between()
            .gap(u(8.0))
            .px(u(10.0))
            .rounded(u(6.0))
            .border_1()
            .border_color(edge)
            .map(|control| {
                if is_small {
                    control
                        .w(u(SMALL_WIDTH))
                        .h(u(SMALL_CONTROL))
                        .note()
                        .font_weight(FontWeight::MEDIUM)
                } else {
                    control.w_full().h(u(CONTROL)).body()
                }
            })
            .when(is_open, |control| control.bg(colors.hover))
            .when(self.is_disabled, |control| {
                control.opacity(DISABLED).cursor_not_allowed()
            })
            .when(!self.is_disabled, |control| {
                control
                    .track_focus(&focus)
                    .child(place_of(&focus))
                    .focus_visible(move |style| style.border_color(colors.select))
                    .hover(move |style| style.bg(colors.hover))
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        let _ =
                            pressed.update(cx, |list, cx| list.open(start, searches, window, cx));
                    })
                    .on_action(move |action: &ScrollBy, window, cx| match action.0 {
                        Step::Up | Step::Down => {
                            let _ = stepped
                                .update(cx, |list, cx| list.open(start, searches, window, cx));
                        }
                        _ => cx.propagate(),
                    })
            })
            .child(
                div()
                    .min_w_0()
                    .when(chosen.is_none(), |text| text.text_color(colors.text_3))
                    .child(cut("name", shown)),
            )
            .child(
                icon(Icon::Down)
                    .size(u(13.0))
                    .turned(is_open)
                    .text_color(colors.text_2),
            );
        let control = says_disabled(control, self.is_disabled);
        // The list stands beside the control, because the text of the control has another opacity and size.
        let control = div()
            .relative()
            .when(is_small, |area| area.flex_none())
            .child(control)
            .children(popup);
        if is_small {
            control
        } else {
            self.around.show(control, cx)
        }
    }
}
