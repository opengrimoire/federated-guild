//! A field with what a page says around it.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, Entity, Focusable, KeyDownEvent, RenderOnce, SharedString, Window,
    div, prelude::*,
};

use super::Field;
use crate::parts::detail::Detail;
use crate::parts::labelled::Around;
use crate::parts::space::{S, line};
use crate::texts::faults::Said;

/// What the page says about the text of a field.
#[derive(Clone, Default)]
pub struct Face {
    /// What the field asks for. A screen reader says it.
    pub label: SharedString,
    /// An example of what to write, for an empty field.
    pub placeholder: SharedString,
    /// What a screen reader says after the name.
    pub description: Option<SharedString>,
    pub is_wrong: bool,
    /// Something else draws the edge, or the text needs none.
    pub is_plain: bool,
}

type OnEnter = Rc<dyn Fn(&mut Window, &mut App)>;

/// Shows a field with its label, its note and its problem. The view gives the texts each time, so they follow the language.
#[derive(IntoElement)]
pub struct TextField {
    field: Entity<Field>,
    around: Around,
    placeholder: SharedString,
    is_plain: bool,
    after: Option<AnyElement>,
    on_enter: Option<OnEnter>,
}

impl TextField {
    pub fn new(field: &Entity<Field>, label: impl Into<SharedString>) -> Self {
        Self {
            field: field.clone(),
            around: Around {
                label: label.into(),
                ..Around::default()
            },
            placeholder: SharedString::default(),
            is_plain: false,
            after: None,
            on_enter: None,
        }
    }

    /// The page shows what it asks for in another way. A screen reader still says it.
    pub fn without_label(mut self) -> Self {
        self.around.hides_label = true;
        self
    }

    /// Shows only the text, without an edge and a label.
    pub fn plain(mut self) -> Self {
        self.is_plain = true;
        self.without_label()
    }

    /// An example of what to write, for an empty field.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// What Enter does in a field with one line, such as sending its form.
    pub fn on_enter(mut self, act: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_enter = Some(Rc::new(act));
        self
    }

    /// The label stands beside the control and has this width, as in a row of a form. In a narrow place the control goes below it.
    pub fn beside(mut self, label: f32) -> Self {
        self.around.beside = Some(label);
        self
    }

    /// The largest width of the control beside its label, for a short answer.
    pub fn width(mut self, width: f32) -> Self {
        self.around.width = Some(width);
        self
    }

    /// The button that sends the text, at the right of the field.
    pub fn after(mut self, button: impl IntoElement) -> Self {
        self.after = Some(button.into_any_element());
        self
    }

    /// A question mark beside the label that explains the field.
    pub fn help(mut self, id: impl Into<ElementId>, text: impl Into<Detail>) -> Self {
        self.around.help = Some((id.into(), text.into()));
        self
    }

    /// A text below that helps to answer.
    pub fn note(mut self, note: Option<SharedString>) -> Self {
        self.around.note = note;
        self
    }

    /// What is wrong with the text.
    pub fn error(mut self, error: Option<Said>) -> Self {
        self.around.error = error;
        self
    }
}

impl RenderOnce for TextField {
    fn render(mut self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let face = Face {
            label: self.around.label.clone(),
            placeholder: self.placeholder,
            description: self.around.description(),
            is_wrong: self.around.error.is_some(),
            is_plain: self.is_plain,
        };
        // The field is drawn after this, so it needs no notice.
        self.field.update(cx, |field, _| field.face = face);
        self.around.focus = Some(self.field.focus_handle(cx));
        let field = div()
            .when_some(self.on_enter, |area, act| {
                area.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let is_enter =
                        event.keystroke.key == "enter" && !event.keystroke.modifiers.modified();
                    if is_enter && !event.is_held {
                        cx.stop_propagation();
                        act(window, cx);
                    }
                })
            })
            .child(self.field);
        let field = match self.after {
            Some(after) => line(S)
                .child(field.flex_1().min_w_0())
                .child(after)
                .into_any_element(),
            None => field.into_any_element(),
        };
        self.around.show(field, cx)
    }
}
