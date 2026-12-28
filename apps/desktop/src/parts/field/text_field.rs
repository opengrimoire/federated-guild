//! A field with what a page says around it.

use std::rc::Rc;

use gpui::{
    App, Entity, Focusable, KeyDownEvent, RenderOnce, SharedString, Window, div, prelude::*,
};

use super::Field;
use crate::parts::labelled::Around;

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
    pub unit: Option<SharedString>,
}

type OnEnter = Rc<dyn Fn(&mut Window, &mut App)>;

/// Shows a field with its label, its note and its problem. The view gives the texts each time, so they follow the language.
#[derive(IntoElement)]
pub struct TextField {
    field: Entity<Field>,
    around: Around,
    placeholder: SharedString,
    unit: Option<SharedString>,
    is_plain: bool,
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
            unit: None,
            is_plain: false,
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

    /// What the number counts, after the text.
    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// A text below that helps to answer.
    pub fn note(mut self, note: Option<SharedString>) -> Self {
        self.around.note = note;
        self
    }

    /// What is wrong with the text.
    pub fn error(mut self, error: Option<SharedString>) -> Self {
        self.around.error = error;
        self
    }
}

impl RenderOnce for TextField {
    fn render(mut self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let description = match (&self.unit, self.around.description()) {
            (Some(unit), Some(text)) => Some(format!("{unit}. {text}").into()),
            (unit, text) => text.or_else(|| unit.clone()),
        };
        let face = Face {
            label: self.around.label.clone(),
            placeholder: self.placeholder,
            description,
            is_wrong: self.around.error.is_some(),
            is_plain: self.is_plain,
            unit: self.unit,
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
        self.around.show(field, cx)
    }
}
