//! Where a person is in a process.

use std::rc::Rc;

use gpui::{
    App, ElementId, FontWeight, IntoElement, RenderOnce, Role, SharedString, Window, div,
    prelude::*,
};

use crate::assets::Icon;
use crate::parts::focus::{own_focus, place_of};
use crate::parts::icon::icon;
use crate::parts::space::{L, S, XS, line};
use crate::parts::style::TextStyles;
use crate::texts::{common, language};
use crate::theme::{t, theme, u};

/// Size of the mark of a step.
const MARK: f32 = 18.0;
/// Size of the number in a mark.
const NUMBER: f32 = 11.0;

/// What a press on a step does, with the place of the step.
type Go = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The steps of a process in one line, each with a mark and a name.
///
/// The step of now has a filled mark and a heavier name, a step that is done has a check, and another step has an empty mark. A screen reader hears the step of now with its place, such as "Step 2 of 4: Wait for the others".
#[derive(IntoElement)]
pub struct Steps {
    id: ElementId,
    names: Vec<SharedString>,
    now: usize,
    go: Option<Go>,
    done: Option<Vec<bool>>,
}

impl Steps {
    /// The steps with their names, and the place of the step of now, from zero.
    pub fn new(
        id: impl Into<ElementId>,
        names: impl IntoIterator<Item = impl Into<SharedString>>,
        now: usize,
    ) -> Self {
        Self {
            id: id.into(),
            names: names.into_iter().map(Into::into).collect(),
            now,
            go: None,
            done: None,
        }
    }

    /// Says which steps are done, for a process without an order. Without it, the steps before the one of now are done.
    pub fn done(mut self, done: impl IntoIterator<Item = bool>) -> Self {
        self.done = Some(done.into_iter().collect());
        self
    }

    /// Makes each step a button, for a process where a person can go to any step.
    pub fn on_go(mut self, go: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.go = Some(Rc::new(go));
        self
    }
}

impl RenderOnce for Steps {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx);
        let count = self.names.len();
        let spoken = self.names.get(self.now).map(|name| {
            let text = common::step_of(language(cx), self.now + 1, count, name);
            SharedString::from(text)
        });
        let group = self.id.to_string();
        let done = self.done;
        let now = self.now;
        let is_done = move |at: usize| match &done {
            Some(done) => done.get(at).copied().unwrap_or_default(),
            None => at < now,
        };
        let has_check = common::step_done(language(cx));
        let steps = self.names.into_iter().enumerate().map(|(at, name)| {
            let mark = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(u(MARK))
                .rounded_full()
                .border_1()
                .text_size(t(NUMBER))
                .line_height(t(NUMBER))
                .font_weight(FontWeight::SEMIBOLD);
            let mark = if at == self.now {
                mark.border_color(colors.accent)
                    .bg(colors.accent)
                    .text_color(colors.on_accent)
                    .child((at + 1).to_string())
            } else if is_done(at) {
                mark.border_color(colors.text)
                    .text_color(colors.text)
                    .child(icon(Icon::Check).size(u(NUMBER)))
            } else {
                mark.border_color(colors.rule_strong)
                    .text_color(colors.text_2)
                    .child((at + 1).to_string())
            };
            let id = ElementId::from(("step", at));
            let step = line(S)
                .id(id.clone())
                .debug_selector({
                    let group = group.clone();
                    move || format!("{group}-{at}")
                })
                .aria_label(name.clone())
                .aria_position_in_set(at + 1)
                .aria_size_of_set(count)
                // The check, for a screen reader.
                .when(at != self.now && is_done(at), |step| {
                    step.aria_description(has_check)
                })
                .map(|step| {
                    if at == self.now {
                        step.font_weight(FontWeight::SEMIBOLD)
                    } else if is_done(at) {
                        step
                    } else {
                        step.text_color(colors.text_2)
                    }
                })
                .child(mark)
                .child(name);
            let Some(go) = self.go.clone() else {
                return step.role(Role::ListItem);
            };
            // The focus has the name of the group, so two groups in one place do not share it.
            let key = ElementId::NamedInteger(format!("{group}-step").into(), at as u64);
            let focus = own_focus(&key, window, cx);
            step.relative()
                .role(Role::Button)
                .aria_selected(at == self.now)
                .track_focus(&focus)
                .child(place_of(&focus))
                // The line of the focus stands apart from the mark, and takes no space between the steps.
                .p(XS)
                .m(u(-XS.pixels() - 1.0))
                .rounded(u(6.0))
                .border_1()
                .border_color(gpui::transparent_black())
                .hover(move |style| style.bg(colors.hover))
                .focus_visible(move |style| style.border_color(colors.select))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    go(at, window, cx);
                })
        });
        let is_list = self.go.is_none();
        let steps: Vec<_> = steps.collect();
        div()
            .id(self.id)
            // A list has items. Steps that are buttons are a group of them.
            .role(if is_list { Role::List } else { Role::Group })
            .when_some(spoken, |group, spoken| group.aria_label(spoken))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(L)
            .gap_y(S)
            .note()
            .children(steps)
    }
}
