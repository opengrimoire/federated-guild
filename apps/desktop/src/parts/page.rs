//! The frame of a page. It is the only part that writes the outer margins of a page, the widths of its columns and what stays in place while the rest scrolls.
//!
//! A page gives its content to [`Page`]. With enough room the page has two columns: the main column and the side panel, which stays in sight. With less room it has one column, and what a person can do now becomes the bar at the bottom, which never scrolls away.

use std::rc::Rc;

use gpui::{
    Action, AnyElement, App, ClickEvent, Div, ElementId, Global, IntoElement, ParentElement,
    Pixels, RenderOnce, Role, ScrollHandle, SharedString, Stateful, Text, Window, div, point,
    prelude::*, px,
};

use crate::app::keys::Back;
use crate::assets::Icon;
use crate::parts::beside::Beside;
use crate::parts::button::{Button, Look, at_edge};
use crate::parts::focus::{own_focus, place_of};
use crate::parts::frame::usual_width;
use crate::parts::heading::{question, small, title};
use crate::parts::icon::icon;
use crate::parts::news::news;
use crate::parts::problem::cause;
use crate::parts::scroll::{Scroll, stop_scrolling};
use crate::parts::space::{L, M, S, Space, XL, XS, XXL, line, stack};
use crate::parts::style::{MAIN_COLUMN, PROSE, SIDE_PANEL, TextStyles, on_first_line};
use crate::texts::faults::Said;
use crate::texts::{common, language};
use crate::theme::{theme, u};

/// Least width of the page area that has two columns, in pixels of the usual zoom.
const TWO_COLUMNS: f32 = 1000.0;
/// Least width of the page area that has the middle margin.
const MIDDLE: f32 = 600.0;
/// Least width of a text that has buttons beside it. With less room the buttons go under it.
const TEXT_LEAST: f32 = 240.0;
/// The least width of the line beside the marker of a bar.
const LINE: f32 = 160.0;

/// How a page uses the width of its area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// One column with the smallest margin.
    Narrow,
    /// One column.
    Middle,
    /// The main column and the side panel.
    Wide,
}

impl Layout {
    /// The layout for a width of the page area, in pixels of the usual zoom.
    fn of(width: f32) -> Self {
        if width >= TWO_COLUMNS {
            Self::Wide
        } else if width >= MIDDLE {
            Self::Middle
        } else {
            Self::Narrow
        }
    }

    /// The layout of the pages of this window. A page asks here and never measures the window itself.
    pub fn in_window(window: &Window) -> Self {
        Self::of(usual_width(window))
    }

    /// Whether the side panel is beside the main column. Without it, a page puts the content of its panel where it reads best.
    pub fn has_side_panel(self) -> bool {
        self == Self::Wide
    }

    /// The space at the left and at the right of a page.
    fn margin(self) -> Space {
        match self {
            Self::Narrow => L,
            Self::Middle => XL,
            Self::Wide => XXL,
        }
    }
}

/// Where the page of the window is scrolled. The app keeps one place for each view.
struct Place(ScrollHandle);

impl Global for Place {}

/// Makes the pages that are drawn after this scroll with a handle of the app.
pub fn scroll_with(handle: &ScrollHandle, cx: &mut App) {
    cx.set_global(Place(handle.clone()));
}

/// Moves the page by a height, after a part of that height closed above something. What a person pressed below the part stays at the same place on the screen, as far as the page was scrolled.
///
/// It moves the area of the page, so the part that closed has to be in that area and not in another one that scrolls, such as a dialog.
pub fn keep_below(height: Pixels, cx: &mut App) {
    stop_scrolling(cx);
    if let Some(Place(handle)) = cx.try_global::<Place>() {
        let now = handle.offset();
        handle.set_offset(point(now.x, (now.y + height).min(px(0.0))));
    }
}

/// Shows the start of the page, for another content in the same view.
pub fn to_top(cx: &mut App) {
    stop_scrolling(cx);
    if let Some(Place(handle)) = cx.try_global::<Place>() {
        handle.set_offset(point(px(0.0), px(0.0)));
    }
}

/// The lines that the app shows above every page. They are as wide as the window and scroll away with the page, so they take no room from a small window.
struct Above(Lines);

/// Makes the lines again for each frame, because an element is drawn once.
type Lines = Rc<dyn Fn(&App) -> Vec<AnyElement>>;

impl Global for Above {}

/// Puts lines above the pages that are drawn after this.
pub fn above_with(lines: impl Fn(&App) -> Vec<AnyElement> + 'static, cx: &mut App) {
    cx.set_global(Above(Rc::new(lines)));
}

/// What a person can do now, with the line that says where things are. It is the end of a side panel or the bar at the bottom.
#[derive(Default)]
pub struct Actions {
    marker: Option<AnyElement>,
    sign: Option<AnyElement>,
    line: Option<Said>,
    main: Option<AnyElement>,
    quiet: Vec<AnyElement>,
    reason: Option<SharedString>,
    press: Option<Press>,
}

/// What a press on the line of a bar does.
type Press = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The line of a bar as a button, for a line that leads to what it names.
#[derive(IntoElement)]
struct Pressed {
    text: SharedString,
    press: Press,
}

impl RenderOnce for Pressed {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx);
        let id = ElementId::from("page-line-press");
        let focus = own_focus(&id, window, cx);
        let press = self.press;
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(self.text.clone())
            .track_focus(&focus)
            .relative()
            .min_w_0()
            .child(place_of(&focus))
            .cursor_pointer()
            // The line of the focus takes no room from the text.
            .px(XS)
            .mx(u(-XS.pixels() - 1.0))
            .rounded(u(6.0))
            .border_1()
            .border_color(gpui::transparent_black())
            .hover(move |style| style.bg(colors.hover))
            .focus_visible(move |style| style.border_color(colors.select))
            .on_click(move |event, window, cx| press(event, window, cx))
            .child(news("page-line", Some(self.text)).debug_selector(|| "page-line".into()))
    }
}

impl Actions {
    pub fn new() -> Self {
        Self::default()
    }

    /// The state in one or two words, before the line.
    pub fn marker(mut self, marker: impl IntoElement) -> Self {
        self.marker = Some(marker.into_any_element());
        self
    }

    /// One line that says what happens or what is missing. A screen reader says its changes. A fault also has the mark that opens its cause.
    pub fn line(mut self, text: impl Into<Said>) -> Self {
        self.line = Some(text.into());
        self
    }

    /// Why the last action did nothing, as the line, with a sign before it.
    pub fn trouble(mut self, text: impl Into<Said>, cx: &App) -> Self {
        let sign = icon(Icon::Warning).text_color(theme(cx).problem);
        self.sign = Some(on_first_line(sign).into_any_element());
        self.line(text)
    }

    /// Makes the line a button. A line without a text has nothing to press.
    pub fn on_line(mut self, press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.press = Some(Rc::new(press));
        self
    }

    /// The button of the main action.
    pub fn main(mut self, button: impl IntoElement) -> Self {
        self.main = Some(button.into_any_element());
        self
    }

    /// The button of another action. A page has few of them.
    pub fn quiet(mut self, button: impl IntoElement) -> Self {
        self.quiet.push(button.into_any_element());
        self
    }

    /// One line that says why the main action is not possible now.
    pub fn reason(mut self, text: impl Into<SharedString>) -> Self {
        self.reason = Some(text.into());
        self
    }

    fn is_empty(&self) -> bool {
        self.marker.is_none()
            && self.line.is_none()
            && self.main.is_none()
            && self.quiet.is_empty()
            && self.reason.is_none()
    }

    /// Why the main action is not possible, in the quiet color.
    fn why(text: SharedString, cx: &App) -> Div {
        div()
            .note()
            .text_color(theme(cx).text_2)
            .child(Text::new("page-reason".into(), text))
    }

    /// The line with its sign and the mark of its cause. The line is there without a text too, because a screen reader only says changes of what it knows.
    fn text(sign: Option<AnyElement>, said: Option<Said>, press: Option<Press>) -> Div {
        let mark = said.as_ref().and_then(cause);
        let text = said.map(|said| said.lines());
        match (press, text) {
            (Some(press), Some(text)) => div().flex().child(Pressed { text, press }),
            (_, text) => line(XS)
                .items_start()
                .children(sign)
                .child(
                    news("page-line", text)
                        .min_w_0()
                        .debug_selector(|| "page-line".into()),
                )
                .children(mark),
        }
    }

    /// The bar at the bottom of a page, as wide as the content above it.
    fn bar(self, layout: Layout, width: f32, cx: &App) -> Stateful<Div> {
        let reason = self.reason.map(|text| Self::why(text, cx));
        // A line with less room than this goes under the marker.
        let text = Self::text(self.sign, self.line, self.press)
            .flex_1()
            .min_w(u(LINE));
        let text = line(S)
            .flex_wrap()
            .items_start()
            .children(self.marker)
            .child(text);
        let text = stack(XS).child(text).children(reason);
        let text = beside_buttons(text);
        let buttons = beside_text(line(S))
            .children(self.quiet)
            .children(self.main);
        let inside = div()
            .w_full()
            .max_w(u(width))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(L)
            .gap_y(S)
            .child(text)
            .child(buttons);
        div()
            .id("page-bar")
            .debug_selector(|| "page-bar".into())
            .flex_none()
            .flex()
            .justify_center()
            .border_t_1()
            .border_color(theme(cx).rule)
            .px(layout.margin())
            .py(M)
            .child(inside)
    }
}

/// The panel beside the main column.
#[derive(Default)]
pub struct Side {
    name: Option<SharedString>,
    actions: Actions,
    rest: Vec<AnyElement>,
}

impl Side {
    pub fn new() -> Self {
        Self::default()
    }

    /// The name of the panel, which is a heading.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// What a person can do now. In one column it becomes the bar of the page.
    pub fn actions(mut self, actions: Actions) -> Self {
        self.actions = actions;
        self
    }

    /// The whole panel: its name, the marker and the line, its other content, then the buttons.
    fn panel(self, cx: &App) -> Div {
        let Actions {
            marker,
            sign,
            line: text,
            main,
            quiet,
            reason,
            press,
        } = self.actions;
        let has_text = marker.is_some() || text.is_some();
        let has_buttons = main.is_some() || !quiet.is_empty() || reason.is_some();
        let reason = reason.map(|text| Actions::why(text, cx));
        let buttons = has_buttons.then(|| {
            stack(S)
                .items_start()
                .children(main)
                .children(reason)
                .children(quiet)
        });
        stack(M)
            .children(self.name.map(small))
            // The line is as wide as the panel, so a long one goes to more lines and stays inside.
            .children(has_text.then(|| {
                stack(S)
                    .children(marker)
                    .child(Actions::text(sign, text, press))
            }))
            .children(self.rest)
            .children(buttons)
    }
}

impl ParentElement for Side {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.rest.extend(elements);
    }
}

/// One page of the app.
#[derive(IntoElement)]
pub struct Page {
    has_back: bool,
    heading: Option<Stateful<Div>>,
    below_head: Space,
    marker: Option<AnyElement>,
    actions: Vec<AnyElement>,
    main: AnyElement,
    side: Option<Side>,
    bar: Option<Actions>,
    column: f32,
}

impl Page {
    /// A page with this content in its main column.
    pub fn new(main: impl IntoElement) -> Self {
        Self {
            has_back: false,
            heading: None,
            below_head: XL,
            marker: None,
            actions: Vec::new(),
            main: main.into_any_element(),
            side: None,
            bar: None,
            column: MAIN_COLUMN,
        }
    }

    /// Makes the page as wide as a text that a person reads, for a page with one form.
    pub fn narrow(mut self) -> Self {
        self.column = PROSE;
        self
    }

    /// Shows the way back, for a page inside an area.
    pub fn back(mut self) -> Self {
        self.has_back = true;
        self
    }

    /// The name of the page.
    pub fn title(mut self, text: impl Into<SharedString>) -> Self {
        self.heading = Some(title(text));
        self.below_head = XL;
        self
    }

    /// The question of a study as the name of the page. What the answer is for comes right below it.
    pub fn question(mut self, text: impl Into<SharedString>) -> Self {
        self.heading = Some(question(text));
        self.below_head = S;
        self
    }

    /// The state of the thing of this page, at the right of its name.
    pub fn marker(mut self, marker: impl IntoElement) -> Self {
        self.marker = Some(marker.into_any_element());
        self
    }

    /// A button at the right of the name: at most two quiet ones, or one main button.
    pub fn action(mut self, button: impl IntoElement) -> Self {
        self.actions.push(button.into_any_element());
        self
    }

    /// The side panel.
    pub fn side(mut self, side: Side) -> Self {
        self.side = Some(side);
        self
    }

    /// The bar at the bottom, for a page that has its actions in no side panel.
    pub fn bar(mut self, bar: Actions) -> Self {
        self.bar = Some(bar);
        self
    }
}

/// Where the parts of a side panel and the bar go in a layout: the panel beside the main column, what comes right under the head, and the bar.
fn arrange(
    layout: Layout,
    side: Option<Side>,
    bar: Option<Actions>,
    cx: &App,
) -> (Option<Div>, Option<Div>, Option<Actions>) {
    let Some(side) = side else {
        return (None, None, bar);
    };
    if layout.has_side_panel() {
        return (Some(side.panel(cx)), None, bar);
    }
    if bar.is_some() || side.actions.is_empty() {
        return (None, Some(side.panel(cx)), bar);
    }
    // The name of the panel says what the actions are for, so it goes away with them.
    let under = (!side.rest.is_empty()).then(|| stack(M).children(side.rest));
    (None, under, Some(side.actions))
}

/// Gives a text the room beside buttons. When that room is less than the least width, the buttons go under the text. The text is never wider than its place.
fn beside_buttons<Part: Styled>(text: Part) -> Part {
    text.flex_grow_1().flex_basis(u(TEXT_LEAST)).min_w_0()
}

/// Puts a group of buttons at the end of the line of a text. Buttons that are wider than the page go to more lines, so none is cut.
fn beside_text(buttons: Div) -> Div {
    buttons
        .flex_none()
        .flex_wrap()
        .justify_end()
        .max_w_full()
        .ml_auto()
}

/// The way back of a page inside an area.
fn way_back(cx: &App) -> Div {
    let back = Button::new("back", common::back(language(cx)))
        .with_icon(Icon::Back)
        .look(Look::Plain)
        .on_press(|_, window, cx| window.dispatch_action(Back.boxed_clone(), cx));
    at_edge(back).mb(XS)
}

impl RenderOnce for Page {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let layout = Layout::in_window(window);
        let has_head = self.heading.is_some() || self.marker.is_some() || !self.actions.is_empty();
        let head =
            has_head.then(|| {
                let has_beside = self.marker.is_some() || !self.actions.is_empty();
                let beside = has_beside.then(|| {
                    beside_text(line(S))
                        .children(self.marker)
                        .children(self.actions)
                });
                div()
                    .debug_selector(|| "page-head".into())
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_x(L)
                    .gap_y(S)
                    .children(self.heading.map(|heading| {
                        beside_buttons(heading).debug_selector(|| "page-name".into())
                    }))
                    .children(beside)
            });
        let (panel, under, bar) = arrange(layout, self.side, self.bar, cx);
        let width = if panel.is_some() {
            self.column + XXL.pixels() + SIDE_PANEL
        } else {
            self.column
        };
        let under = under.map(|under| {
            div()
                .debug_selector(|| "page-under".into())
                .when(has_head, |under| under.mt(L))
                .child(under)
        });
        let has_above = has_head || under.is_some();
        let main = div()
            .debug_selector(|| "page-main".into())
            .when(has_above, |main| main.mt(self.below_head))
            .child(self.main);
        let column = div()
            .flex_1()
            .min_w_0()
            .max_w(u(self.column))
            .children(head)
            .children(under)
            .child(main);
        let columns = div()
            .flex()
            .gap(XXL)
            .child(column)
            .children(panel.map(|panel| {
                let panel = panel.debug_selector(|| "page-side".into());
                Beside::new(u(SIDE_PANEL), XL.into(), panel)
            }));
        let content = div()
            .w_full()
            .max_w(u(width))
            .children(self.has_back.then(|| way_back(cx)))
            .child(columns);
        let area = div()
            .flex()
            .flex_col()
            .items_center()
            .px(layout.margin())
            .pt(if self.has_back { M } else { XL })
            .pb(XXL)
            .child(content);
        let above = cx.try_global::<Above>().map(|above| above.0.clone());
        let above = above.map(|lines| lines(cx)).unwrap_or_default();
        let area = div().id("page-area").children(above).child(area);
        let scroll = Scroll::new("page", area).flex_1();
        let scroll = match cx.try_global::<Place>() {
            Some(place) => scroll.track(&place.0),
            None => scroll,
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(scroll)
            .children(bar.map(|bar| bar.bar(layout, width, cx)))
    }
}

#[cfg(test)]
mod tests;
