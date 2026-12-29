//! The areas of the app, as tabs in the title bar.

use gpui::{
    App, Context, ElementId, IntoElement, Role, Window, div, prelude::*, px, transparent_black,
};

use crate::app::Shell;
use crate::app::route::Area;
use crate::format::count;
use crate::parts::focus::{own_focus, place_of};
use crate::parts::frame::usual_width;
use crate::parts::icon::icon;
use crate::parts::space::{M, S, XS};
use crate::parts::style::{SMALL_CONTROL, TextStyles};
use crate::parts::tooltip::{TOOLTIP_DELAY, tooltip};
use crate::texts::{common, language};
use crate::theme::{theme, u};

/// Width of a tab with its name.
const TAB: f32 = 200.0;
/// Width of a tab with only its icon.
const SMALL_TAB: f32 = 30.0;

/// How much the title bar can show. The limits are widths of the window at the usual zoom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Space {
    /// The tabs show only their icons, and the bar has only what no key replaces.
    Least,
    /// The tabs show only their icons.
    Icons,
    /// The tabs show their names in less space.
    Short,
    Full,
}

impl Space {
    fn of(width: f32) -> Self {
        match width {
            900.0.. => Self::Full,
            680.0.. => Self::Short,
            480.0.. => Self::Icons,
            _ => Self::Least,
        }
    }

    pub fn in_window(window: &Window) -> Self {
        Self::of(usual_width(window))
    }
}

/// The tabs of all areas.
pub fn tabs(
    now: Area,
    pointed: Option<Area>,
    undecided: usize,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> impl IntoElement + use<> {
    let is_plain = |area: Area| area != now && Some(area) != pointed;
    let mut before = None;
    let tabs: Vec<_> = Area::ALL
        .into_iter()
        .enumerate()
        .map(|(index, area)| {
            // A line divides two tabs that have no other edge.
            let has_line = before.is_some_and(is_plain) && is_plain(area);
            before = Some(area);
            let undecided = if area == Area::Studies { undecided } else { 0 };
            tab(index, area, area == now, undecided, window, cx)
                .on_hover(cx.listener(move |shell, is_inside: &bool, _, cx| {
                    if *is_inside {
                        shell.pointed = Some(area);
                    } else if shell.pointed == Some(area) {
                        shell.pointed = None;
                    }
                    cx.notify();
                }))
                .on_click(cx.listener(move |shell, _, _, cx| shell.open(area.first(), cx)))
                .when(has_line, |tab| {
                    tab.child(
                        div()
                            .absolute()
                            .left(u(-3.0))
                            .top(u(5.0))
                            .w(px(1.0))
                            .h(u(16.0))
                            .bg(theme(cx).text.opacity(0.12)),
                    )
                })
        })
        .collect();
    div()
        .id("areas")
        .role(Role::TabList)
        .aria_label(common::areas(language(cx)))
        .flex()
        .min_w_0()
        .gap(XS)
        .children(tabs)
}

fn tab(
    index: usize,
    area: Area,
    is_selected: bool,
    undecided: usize,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<gpui::Div> {
    let space = Space::in_window(window);
    let id = ElementId::from(("area", index));
    let focus = own_focus(&id, window, cx);
    let colors = theme(cx);
    let (frame_hover, select) = (colors.frame_hover, colors.select);
    let language = language(cx);
    let name = area.name(language);
    let spoken = if undecided > 0 {
        format!("{name}, {}", common::undecided(language, count(undecided)))
    } else {
        name.to_owned()
    };
    let hint = format!("{spoken} (Alt+{})", index + 1);
    let has_name = space > Space::Icons;
    div()
        .id(id)
        .debug_selector(move || format!("area-{index}"))
        .role(Role::Tab)
        .aria_label(spoken)
        .aria_selected(is_selected)
        .track_focus(&focus)
        .child(place_of(&focus))
        .relative()
        .flex()
        .items_center()
        .gap(S)
        .w(u(if has_name { TAB } else { SMALL_TAB }))
        .min_w_0()
        .h(u(SMALL_CONTROL))
        // A tab with only its icon has the icon in its middle.
        .map(|tab| match space {
            Space::Full => tab.px(M),
            Space::Short => tab.px(S),
            Space::Icons | Space::Least => tab.justify_center(),
        })
        .rounded(u(6.0))
        .border_1()
        .border_color(transparent_black())
        .body()
        .map(|tab| {
            if is_selected {
                tab.bg(colors.surface).text_color(colors.text)
            } else {
                tab.text_color(colors.text.opacity(0.7))
                    .hover(move |style| style.bg(frame_hover))
            }
        })
        .focus_visible(move |style| style.border_color(select))
        .child(icon(area.icon()).size(u(14.0)))
        .when(has_name, |tab| {
            tab.child(div().flex_1().min_w_0().truncate().child(name))
        })
        .when(undecided > 0, |tab| {
            if has_name {
                tab.child(div().flex_none().numbers().child(count(undecided)))
            } else {
                tab.child(
                    div()
                        .absolute()
                        .top(u(3.0))
                        .right(u(3.0))
                        .size(u(8.0))
                        .rounded(u(4.0))
                        .bg(select),
                )
            }
        })
        .when(!is_selected || space < Space::Full, |tab| {
            tab.tooltip(move |_, cx| tooltip(hint.clone(), cx))
                .tooltip_show_delay(TOOLTIP_DELAY)
        })
}
