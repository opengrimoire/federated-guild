//! A row that opens the detail under it, and the owner of which row of a group is open.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, ElementId, FontWeight, IntoElement, Pixels, RenderOnce,
    Role, SharedString, Window, canvas, div, prelude::*,
};

use crate::assets::Icon;
use crate::parts::detail::Detail;
use crate::parts::focus::{own_focus, place_of};
use crate::parts::icon::icon;
use crate::parts::marker::{Kind, marker};
use crate::parts::page::keep_below;
use crate::parts::said::said;
use crate::parts::space::{L, M, S, XS, XXL, line};
use crate::parts::style::{CONTROL, LABEL, TextStyles};
use crate::theme::{theme, u};

/// The least width of the answer. With less room it goes below the label.
const ANSWER: f32 = 200.0;
/// The least width of the label beside a marker. With less room the marker goes below it.
const NAME: f32 = 240.0;
/// The level of the label as a heading: a part of a section, or a thing of a list that is the page.
const LEVEL: usize = 3;
const THING_LEVEL: usize = 2;
/// The space above and below the text of a plain line.
const DENSE: f32 = 2.0;

/// What a row does when it is pressed.
type Press = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Where the open detail of a group was drawn last.
type Drawn = Rc<Cell<Option<Bounds<Pixels>>>>;

/// A row with a label, one line with the answer and an arrow. A press on the whole row opens the detail under it. A row that no press opens has no arrow and is only its texts.
///
/// The label is a heading for a screen reader. The row is a button that says the label, the answer and whether it is open.
#[derive(IntoElement)]
pub struct Fold {
    id: ElementId,
    label: SharedString,
    answer: Option<SharedString>,
    below: Option<SharedString>,
    marker: Option<(Kind, SharedString)>,
    spoken: Option<SharedString>,
    description: Option<SharedString>,
    is_plain: bool,
    detail: Option<AnyElement>,
    press: Option<Press>,
    drawn: Option<Drawn>,
}

impl Fold {
    /// A closed row with its label.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            answer: None,
            below: None,
            marker: None,
            spoken: None,
            description: None,
            is_plain: false,
            detail: None,
            press: None,
            drawn: None,
        }
    }

    /// The answer in a few words. It stays in sight when the row is open.
    pub fn answer(mut self, answer: impl Into<SharedString>) -> Self {
        self.answer = Some(answer.into());
        self
    }

    /// The row is a thing of a list, such as a group. This quiet line stands under its name, which has the whole width.
    pub fn below(mut self, line: impl Into<SharedString>) -> Self {
        self.below = Some(line.into());
        self
    }

    /// The state of the thing at the right.
    pub fn marker(mut self, marker: Option<(Kind, SharedString)>) -> Self {
        self.marker = marker;
        self
    }

    /// The name for a screen reader, when the page has other rows with the same label.
    pub fn spoken(mut self, name: impl Into<SharedString>) -> Self {
        self.spoken = Some(name.into());
        self
    }

    /// The whole text that the row opens. A screen reader says it after the name of the row, so it needs no press for it.
    pub fn described(mut self, whole: &Detail) -> Self {
        self.description = Some(whole.in_one_line());
        self
    }

    /// The row is a line of a list and no heading. Without an answer, its label is the line and has the weight of a text.
    pub fn plain(mut self) -> Self {
        self.is_plain = true;
        self
    }

    /// What is under the row. The row is open when it has a detail.
    pub fn detail(mut self, detail: Option<impl IntoElement>) -> Self {
        self.detail = detail.map(IntoElement::into_any_element);
        self
    }

    /// Makes the row one of a group with one open row.
    pub fn of<Key>(mut self, group: &Folds<Key>) -> Self {
        self.drawn = Some(group.drawn.clone());
        self
    }

    /// What a press on the row does.
    pub fn on_press(
        mut self,
        press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.press = Some(Box::new(press));
        self
    }
}

impl RenderOnce for Fold {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx);
        let focus = own_focus(&self.id, window, cx);
        let is_open = self.detail.is_some();
        // A row with nothing under it is a line of text: no button and no arrow. Its answer is a text for a screen reader, because no button says it.
        let opens = self.press.is_some() || is_open;
        let name = self.spoken.unwrap_or_else(|| self.label.clone());
        let state = self.marker.as_ref().map(|(_, text)| text);
        let said_after = [self.answer.as_ref(), self.below.as_ref(), state];
        let mut spoken = name.to_string();
        for text in said_after.into_iter().flatten() {
            spoken.push_str(", ");
            spoken.push_str(text);
        }
        let level = if self.below.is_some() {
            THING_LEVEL
        } else {
            LEVEL
        };
        let is_text = self.is_plain && self.answer.is_none();
        let label = div()
            .when(!is_text, |label| label.font_weight(FontWeight::MEDIUM))
            .map(|label| {
                // No button and no heading says the label of a plain line that does not open.
                if self.is_plain && !opens {
                    label.child(said(self.label.clone()))
                } else {
                    label.child(self.label.clone())
                }
            });
        let selector = self.id.to_string();
        let texts = match self.answer {
            Some(answer) => {
                let selector = selector.clone();
                let answer = div()
                    .debug_selector(move || format!("{selector}-answer"))
                    .flex_1()
                    .min_w(u(ANSWER))
                    .map(|line| {
                        if opens {
                            line.child(answer)
                        } else {
                            line.child(said(answer))
                        }
                    });
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(XXL)
                    .child(label.flex_none().w(u(LABEL)))
                    .child(answer)
            }
            None => label,
        };
        let texts = match self.below {
            Some(below) => div()
                .child(texts)
                .child(div().note().text_color(colors.text_2).child(below)),
            None => texts,
        };
        let texts = match self.marker {
            Some((kind, state)) => line(L)
                .flex_wrap()
                .gap_y(XS)
                .child(
                    texts
                        .flex_grow(1.0)
                        .flex_shrink(1.0)
                        .flex_basis(u(NAME))
                        .min_w_0(),
                )
                .child(marker(kind, state, cx)),
            None => texts,
        };
        let row = div()
            .id("row")
            .debug_selector({
                let selector = selector.clone();
                move || selector
            })
            .relative()
            .when(opens, |row| {
                row.role(Role::Button)
                    .aria_label(spoken)
                    .aria_expanded(is_open)
                    .when_some(self.description, |row, text| row.aria_description(text))
                    .track_focus(&focus)
                    .child(place_of(&focus))
                    .hover(move |style| style.bg(colors.hover))
                    .focus_visible(move |style| style.border_color(colors.select))
            })
            .flex()
            .items_center()
            .gap(M)
            // A plain line is one of a list, so it is as low as its text allows.
            .when(!self.is_plain, |row| row.min_h(u(CONTROL)))
            // The texts stay in line with the page, and the edge of the row is outside of it.
            .mx(u(-S.pixels() - 1.0))
            .px(S)
            .py(u(if self.is_plain { DENSE } else { XS.pixels() }))
            .rounded(u(6.0))
            .border_1()
            .border_color(gpui::transparent_black())
            .when_some(self.press, |row, press| {
                row.on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    press(event, window, cx);
                })
            })
            .child(texts.flex_1().min_w_0())
            .when(opens, |row| {
                let arrow = icon(Icon::Down).size(u(13.0)).turned(is_open);
                row.child(arrow.text_color(colors.text_2))
            });
        let drawn = self.drawn;
        let detail = self.detail.map(|detail| {
            let place = canvas(
                move |place, _, _| {
                    if let Some(drawn) = &drawn {
                        drawn.set(Some(place));
                    }
                },
                |_, (), _, _| (),
            );
            div()
                .debug_selector(move || format!("{selector}-detail"))
                .relative()
                .pt(XS)
                .pb(M)
                .child(place.absolute().inset_0())
                .child(detail)
        });
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .min_w_0()
            .body()
            .child(
                div()
                    .id("label")
                    .when(!self.is_plain, |label| {
                        label.role(Role::Heading).aria_level(level).aria_label(name)
                    })
                    .flex()
                    .flex_col()
                    .child(row),
            )
            .children(detail)
    }
}

/// Which row of a group is open. At most one is.
///
/// When a row closes above the one that a person pressed, the group moves the page with [`keep_below`], so the rows have to be in the area of a page.
pub struct Folds<Key> {
    open: Option<Key>,
    drawn: Drawn,
}

impl<Key> Default for Folds<Key> {
    fn default() -> Self {
        Self::new(None)
    }
}

impl<Key> Folds<Key> {
    /// A group that starts with this row open.
    pub fn new(open: Option<Key>) -> Self {
        Self {
            open,
            drawn: Rc::default(),
        }
    }
}

impl<Key: PartialEq> Folds<Key> {
    /// Whether a row is the open one.
    pub fn is_open(&self, key: &Key) -> bool {
        self.open.as_ref() == Some(key)
    }

    /// Opens a row without a press, when the page itself goes to it.
    pub fn open(&mut self, key: Key) {
        self.drawn.take();
        self.open = Some(key);
    }

    /// Opens the pressed row and closes the other one, or closes the pressed row if it is open.
    ///
    /// A detail that closes above the pressed row takes its height away. The page moves by that height, so the row stays at the same place on the screen.
    pub fn press(&mut self, key: Key, event: &ClickEvent, cx: &mut App) {
        let closed = self.open.take();
        let drawn = self.drawn.take();
        if closed.as_ref() == Some(&key) {
            return;
        }
        // The place of a press is inside the row, or at its lower edge with the keyboard.
        let above =
            drawn.filter(|detail| closed.is_some() && detail.bottom() <= event.position().y);
        if let Some(detail) = above {
            keep_below(detail.size.height, cx);
        }
        self.open = Some(key);
    }
}
