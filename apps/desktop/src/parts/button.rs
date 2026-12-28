//! Buttons.

use gpui::{
    App, ClickEvent, ElementId, FocusHandle, FontWeight, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, Toggled, Window, div, prelude::*,
};

use crate::assets::Icon;
use crate::parts::disabled::{DISABLED, says_disabled};
use crate::parts::focus::{own_focus, place_of};
use crate::parts::icon::icon;
use crate::parts::style::{CONTROL, SMALL_CONTROL, TextStyles};
use crate::parts::tooltip::{TOOLTIP_DELAY, tooltip};
use crate::theme::{theme, u};

/// Height of an answer to a question.
const ANSWER: f32 = 48.0;
/// Opacity of the main action under the pointer.
const MAIN_HOVER: f32 = 0.88;

/// How a button looks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// The main action of a page.
    Main,
    /// Another action.
    Quiet,
    /// An action that leads away and does nothing. It has no edge.
    Plain,
    /// An action in the settings, which is smaller. It has no tooltip.
    Small,
    /// A small action beside a control, with an edge. It has no tooltip.
    Beside,
    /// An action on the title bar, which is smaller.
    Frame,
    /// An answer to a question, which is larger.
    Answer,
    /// The answer that does what the question says.
    MainAnswer,
}

/// What a control does when it is pressed.
type Press = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// A text that takes the place of the usual one for a while.
struct Moment {
    text: SharedString,
    is_now: bool,
}

impl Moment {
    fn new(text: impl Into<SharedString>, is_now: bool) -> Self {
        Self {
            text: text.into(),
            is_now,
        }
    }
}

/// A button with an icon, a text, or both.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    spoken: Option<SharedString>,
    icon: Option<Icon>,
    has_only_icon: bool,
    has_arrow: bool,
    look: Look,
    is_selected: Option<bool>,
    is_open: Option<bool>,
    is_disabled: bool,
    busy: Option<Moment>,
    done: Option<Moment>,
    focus: Option<FocusHandle>,
    press: Option<Press>,
}

impl Button {
    /// A button with a text.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            spoken: None,
            icon: None,
            has_only_icon: false,
            has_arrow: false,
            look: Look::Quiet,
            is_selected: None,
            is_open: None,
            is_disabled: false,
            busy: None,
            done: None,
            focus: None,
            press: None,
        }
    }

    /// A button with only an icon. The text is its tooltip.
    pub fn icon(id: impl Into<ElementId>, icon: Icon, label: impl Into<SharedString>) -> Self {
        Self {
            icon: Some(icon),
            has_only_icon: true,
            ..Self::new(id, label)
        }
    }

    /// Adds an icon before the text.
    pub fn with_icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// What a screen reader says in place of the text, when the text needs what is around it. It begins with the text.
    pub fn spoken(mut self, name: impl Into<SharedString>) -> Self {
        self.spoken = Some(name.into());
        self
    }

    /// Changes how it looks.
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }

    /// Makes it one of several choices.
    pub fn selected(mut self, is_selected: bool) -> Self {
        self.is_selected = Some(is_selected);
        self
    }

    /// Makes it the button of a panel, which can be open.
    pub fn open(mut self, is_open: bool) -> Self {
        self.is_open = Some(is_open);
        self
    }

    /// Makes it impossible to press.
    pub fn disabled(mut self, is_disabled: bool) -> Self {
        self.is_disabled = is_disabled;
        self
    }

    /// While its action works, it shows this text and nobody can press it again. It always has room for the text, so its width never changes.
    pub fn busy(mut self, text: impl Into<SharedString>, is_now: bool) -> Self {
        self.busy = Some(Moment::new(text, is_now));
        self
    }

    /// For a while after its action, it shows this text. It always has room for it.
    pub fn done(mut self, text: impl Into<SharedString>, is_now: bool) -> Self {
        self.done = Some(Moment::new(text, is_now));
        self
    }

    /// Whether nobody can press it.
    pub fn is_disabled(&self) -> bool {
        self.is_disabled
    }

    /// Puts an arrow at the end, for a button that opens a list.
    pub fn arrow(mut self) -> Self {
        self.has_arrow = true;
        self
    }

    /// Uses this handle, for a view that has to know or to give the focus. It has to be a tab stop.
    pub fn focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    /// What it does.
    pub fn on_press(
        mut self,
        press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.press = Some(Box::new(press));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx);
        let is_open = self.is_open == Some(true);
        let is_selected = is_open || self.is_selected == Some(true);
        let hover = match self.look {
            Look::Frame => colors.frame_hover,
            Look::Quiet | Look::Plain | Look::Small | Look::Beside | Look::Answer => colors.hover,
            Look::Main | Look::MainAnswer => colors.accent.opacity(MAIN_HOVER),
        };
        let (size, picture_size) = match self.look {
            Look::Frame | Look::Small => (SMALL_CONTROL, 14.0),
            Look::Beside => (SMALL_CONTROL, 12.0),
            Look::Main | Look::Quiet | Look::Plain => (CONTROL, 16.0),
            Look::Answer | Look::MainAnswer => (ANSWER, 16.0),
        };
        let focus = self
            .focus
            .unwrap_or_else(|| own_focus(&self.id, window, cx));
        let label = self.label.clone();
        let is_answer = matches!(self.look, Look::Answer | Look::MainAnswer);
        // With large text an answer, and a text that opens something, take more lines.
        let has_lines = is_answer || (self.look == Look::Plain && self.has_arrow);
        let has_tooltip =
            self.has_only_icon && !is_open && !matches!(self.look, Look::Small | Look::Beside);
        let is_busy = self.busy.as_ref().is_some_and(|busy| busy.is_now);
        // The texts for a while, each with its picture.
        let texts = [(self.busy, self.icon), (self.done, Some(Icon::Check))];
        let texts = texts
            .into_iter()
            .filter_map(|(text, picture)| Some((text?, picture)));
        let texts: Vec<_> = texts.collect();
        let status = texts.iter().find(|(text, _)| text.is_now);
        let status = status.map(|(text, picture)| (*picture, text.text.clone()));
        let spoken = status.as_ref().map_or_else(
            || self.spoken.unwrap_or_else(|| self.label.clone()),
            |(_, text)| text.clone(),
        );
        // A form can switch off the button that the person just pressed. It keeps the focus, so that the next tab goes on from there.
        let keeps_focus = self.is_disabled && focus.is_focused(window);
        let focus = focus.tab_stop(!self.is_disabled);
        let selector = self.id.clone();
        let button = div()
            .id(self.id)
            .debug_selector(move || selector.to_string())
            .relative()
            .role(Role::Button)
            .aria_label(spoken)
            .when_some(self.is_open, |button, is_open| {
                button.aria_expanded(is_open)
            })
            .when_some(self.is_selected, |button, is_selected| {
                button.aria_toggled(if is_selected {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(u(8.0))
            .rounded(u(6.0))
            .body()
            .border_1()
            .border_color(gpui::transparent_black())
            .map(|button| {
                if self.has_only_icon {
                    button.size(u(size))
                } else if has_lines {
                    let button = button.min_h(u(size)).max_w_full().py(u(4.0));
                    if is_answer {
                        button.px(u(14.0)).font_weight(FontWeight::SEMIBOLD)
                    } else {
                        button.px(u(8.0))
                    }
                } else {
                    let side = if self.look == Look::Plain { 8.0 } else { 12.0 };
                    button.h(u(size)).px(u(side)).whitespace_nowrap()
                }
            })
            .map(|button| match self.look {
                Look::Main => button.bg(colors.accent).text_color(colors.on_accent),
                Look::MainAnswer => button
                    .border_color(colors.rule)
                    .bg(colors.accent)
                    .text_color(colors.on_accent),
                Look::Answer => button
                    .border_color(colors.rule)
                    .bg(colors.dialog)
                    .text_color(colors.text),
                Look::Quiet if !self.has_only_icon && self.is_selected.is_none() => button
                    .border_color(colors.rule_strong)
                    .text_color(colors.text),
                Look::Beside => button
                    .border_color(colors.rule)
                    .bg(colors.button)
                    .text_color(colors.text),
                Look::Small | Look::Plain => button.text_color(colors.text_2),
                Look::Quiet | Look::Frame => button.text_color(if is_selected {
                    colors.text
                } else {
                    colors.text_2
                }),
            })
            .when(is_selected, |button| button.bg(hover))
            .when(self.is_disabled, |button| {
                button.opacity(DISABLED).cursor_not_allowed()
            })
            .when(!self.is_disabled || keeps_focus, |button| {
                button
                    .track_focus(&focus)
                    .child(place_of(&focus))
                    .focus_visible(move |style| style.border_color(colors.select))
            })
            .when(!self.is_disabled && !is_busy, |button| {
                button
                    .hover(move |style| style.bg(hover))
                    .when_some(self.press, |button, press| {
                        button.on_click(move |event, window, cx| {
                            cx.stop_propagation();
                            press(event, window, cx);
                        })
                    })
            })
            .map(|button| {
                let content = |picture: Option<Icon>, text: Option<SharedString>| {
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(u(8.0))
                        // A text gives its whole length as its smallest width, so these say that their text can take more lines.
                        .when(has_lines, Styled::min_w_0)
                        .when(is_answer, Styled::text_center)
                        .children(picture.map(|picture| icon(picture).size(u(picture_size))))
                        .children(
                            text.map(|text| div().when(has_lines, Styled::min_w_0).child(text)),
                        )
                };
                let usual = content(self.icon, (!self.has_only_icon).then_some(self.label))
                    .children(self.has_arrow.then(|| {
                        icon(Icon::Down)
                            .size(u(13.0))
                            .turned(is_open)
                            .text_color(colors.text_2)
                    }));
                let button = if texts.is_empty() {
                    button
                } else {
                    button
                        .flex_col()
                        .gap_0()
                        .children(texts.into_iter().map(|(text, picture)| {
                            // It takes only its width.
                            content(picture, Some(text.text)).h_0().invisible()
                        }))
                };
                match status {
                    None => button.child(usual),
                    // The usual text still gives the size.
                    Some((picture, text)) => button
                        .child(usual.invisible())
                        .child(content(picture, Some(text)).absolute().inset_0()),
                }
            })
            .when(has_tooltip, |button| {
                button
                    .tooltip(move |_, cx| tooltip(label.clone(), cx))
                    .tooltip_show_delay(TOOLTIP_DELAY)
            });
        says_disabled(button, self.is_disabled || is_busy)
    }
}
