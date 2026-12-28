//! A button that opens a list of actions.

use std::rc::Rc;

use gpui::{App, ElementId, IntoElement, RenderOnce, SharedString, Window, div, prelude::*};

use crate::app::keys::{ScrollBy, Step};
use crate::parts::button::Button;
use crate::parts::list::{self, Kind, Line, Lines, List};
use crate::parts::popup::Side;

type Act = Rc<dyn Fn(&mut Window, &mut App)>;

/// One action of a menu.
pub struct MenuAction {
    label: SharedString,
    unavailable: Option<SharedString>,
    act: Act,
}

impl MenuAction {
    pub fn new(
        label: impl Into<SharedString>,
        act: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            unavailable: None,
            act: Rc::new(act),
        }
    }

    /// Says why it is not possible now, if there is a reason. It stays visible.
    pub fn unavailable(mut self, reason: Option<SharedString>) -> Self {
        self.unavailable = reason;
        self
    }
}

/// A button that opens a list of actions.
#[derive(IntoElement)]
pub struct Menu {
    id: ElementId,
    label: SharedString,
    button: Button,
    side: Side,
    actions: Vec<MenuAction>,
}

impl Menu {
    /// A menu with its own button. The label is the name of the list.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        button: Button,
        actions: Vec<MenuAction>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            button,
            side: Side::Left,
            actions,
        }
    }

    /// Lets the list share another side of the button.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }
}

impl RenderOnce for Menu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let list = List::of(&self.id, window, cx);
        let lines: Vec<Line> = (self.actions.iter())
            .map(|action| Line {
                label: action.label.clone(),
                note: None,
                unavailable: action.unavailable.clone(),
                is_chosen: false,
            })
            .collect();
        let acts: Vec<Act> = self.actions.into_iter().map(|action| action.act).collect();
        let choose: list::Choose = Rc::new(move |line, window, cx| acts[line](window, cx));
        let popup = list::show(
            &list,
            Kind::Actions,
            self.label,
            Lines {
                all: &lines,
                choose: &choose,
            },
            self.side,
            window,
            cx,
        );
        let is_open = list.read(cx).is_open();
        let is_disabled = self.button.is_disabled();
        let (pressed, stepped) = (list.downgrade(), list.downgrade());
        div()
            .id(self.id)
            .relative()
            .flex_none()
            .on_action(move |action: &ScrollBy, window, cx| match action.0 {
                Step::Up | Step::Down if !is_disabled => {
                    let _ = stepped.update(cx, |list, cx| list.open(Some(0), false, window, cx));
                }
                _ => cx.propagate(),
            })
            .child(self.button.open(is_open).on_press(move |_, window, cx| {
                let _ = pressed.update(cx, |list, cx| list.open(Some(0), false, window, cx));
            }))
            .children(popup)
    }
}
