//! The settings: how the app looks, what it may do, the data, and what is inside the program.

pub mod licenses;
mod sections;

use gpui::{
    AnyElement, App, Context, ElementId, Entity, FontWeight, ParentElement, Role, ScrollHandle,
    Window, div, prelude::*, transparent_black,
};
use guild_app::About;

use crate::assets::Icon;
use crate::copies::Copies;
use crate::parts::button::{Button, Look};
use crate::parts::dialog::modal;
use crate::parts::focus::{Borrowed, own_focus, place_of};
use crate::parts::frame::{inside, usual_width};
use crate::parts::icon::icon;
use crate::parts::scroll::Scroll;
use crate::parts::space::{L, M, S, XS, XXL};
use crate::parts::style::TextStyles;
use crate::parts::tooltip::{TOOLTIP_DELAY, tooltip};
use crate::texts::{Language, common, language, settings};
use crate::theme::{theme, u};
use crate::work::{Desk, Work};

/// Width of the settings.
const WIDTH: f32 = 900.0;
/// Part of the height of the window that they use.
const HEIGHT: f32 = 0.8;
/// Width of the list of sections, with and without names.
const SECTIONS: (f32, f32) = (232.0, 48.0);
/// Smallest width of a window that has space for the names of the sections, and for a setting in one line.
const WIDE: f32 = 760.0;

/// A section of the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    General,
    Data,
    About,
}

impl Section {
    const ALL: [Self; 3] = [Self::General, Self::Data, Self::About];

    fn name(self, language: Language) -> &'static str {
        match self {
            Self::General => settings::general(language),
            Self::Data => settings::data(language),
            Self::About => settings::about(language),
        }
    }

    const fn icon(self) -> Icon {
        match self {
            Self::General => Icon::Appearance,
            Self::Data => Icon::Data,
            Self::About => Icon::Help,
        }
    }
}

/// The settings, over every page.
pub struct Settings {
    desk: Entity<Desk>,
    copies: Entity<Copies>,
    open: Option<Open>,
}

/// What is open.
struct Open {
    section: Section,
    about: About,
    /// The part of the program with the license that the person reads.
    part: Option<usize>,
    content: ScrollHandle,
    focus: Borrowed,
}

impl Settings {
    pub fn new(desk: Entity<Desk>, copies: Entity<Copies>) -> Self {
        Self {
            desk,
            copies,
            open: None,
        }
    }

    /// Opens a section.
    pub fn show(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &mut self.open {
            open.section = section;
            // The next section begins at its start.
            open.content = ScrollHandle::new();
        } else {
            self.open = Some(Open {
                section,
                about: cx.global::<Work>().about(),
                part: None,
                content: ScrollHandle::new(),
                focus: Borrowed::take(window, cx),
            });
        }
        cx.notify();
    }

    /// Shows the license of a part of the program.
    pub fn show_part(&mut self, part: usize, cx: &mut Context<Self>) {
        if let Some(open) = &mut self.open {
            open.part = Some(part);
            cx.notify();
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.open.take() {
            open.focus.give_back(window, cx);
            cx.notify();
        }
    }
}

/// Whether the window has space for the names of the sections.
fn is_wide(window: &Window) -> bool {
    usual_width(window) >= WIDE
}

/// The settings, if they are open.
pub fn settings_dialog(
    this: &Entity<Settings>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let open = this.read(cx).open.as_ref()?;
    let (section, focus) = (open.section, open.focus.handle().clone());
    let (handle, is_wide) = (open.content.clone(), is_wide(window));
    let content = div()
        .id(ElementId::Name(section.name(language(cx)).into()))
        .role(Role::TabPanel)
        .aria_label(section.name(language(cx)))
        .p(if is_wide { XXL } else { L })
        .child(sections::content(this, is_wide, window, cx));
    let panel = div()
        .id("settings")
        .w(u(WIDTH))
        .h(inside(window).size.height * HEIGHT)
        .flex()
        .body()
        .child(
            // One color behind the sections and the content.
            div()
                .flex()
                .size_full()
                .rounded(u(11.0))
                .bg(theme(cx).inset)
                .child(list(this, section, is_wide, window, cx))
                .child(
                    Scroll::new("settings-scroll", content)
                        .track(&handle)
                        .inset(if is_wide { 24.0 } else { 16.0 })
                        .flex_1()
                        .h_full(),
                ),
        );
    let itself = this.clone();
    let close = move |window: &mut Window, cx: &mut App| {
        itself.update(cx, |settings, cx| settings.close(window, cx));
    };
    let name = common::settings(language(cx));
    Some(modal(name, &focus, panel, close, window, cx))
}

/// The names of the sections, with the title and the button that closes.
fn list(
    this: &Entity<Settings>,
    now: Section,
    is_wide: bool,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let (colors, language) = (theme(cx), language(cx));
    let itself = this.clone();
    let close = Button::icon("close-settings", Icon::Close, common::close(language))
        .look(Look::Small)
        .on_press(move |_, window, cx| {
            itself.update(cx, |settings, cx| settings.close(window, cx));
        });
    let sections: Vec<_> = Section::ALL
        .into_iter()
        .map(|section| line(this, section, section == now, is_wide, window, cx))
        .collect();
    div()
        .flex()
        .flex_none()
        .flex_col()
        .gap(S)
        .w(u(if is_wide { SECTIONS.0 } else { SECTIONS.1 }))
        .h_full()
        .px(if is_wide { M } else { S })
        .py(L)
        .child(
            div()
                .flex()
                .items_center()
                .gap(M)
                .when(!is_wide, |row| row.justify_center())
                .when(is_wide, |row| {
                    // The same edge as the line of a section, so the icons stand in one line.
                    row.pl(M)
                        .border_l_1()
                        .border_color(transparent_black())
                        .text_color(colors.text_2)
                        .child(icon(Icon::Settings).size(u(15.0)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(common::settings(language)),
                        )
                })
                .child(close),
        )
        .child(
            div()
                .id("sections")
                .role(Role::TabList)
                .aria_label(common::settings(language))
                .flex()
                .flex_col()
                .gap(XS)
                .children(sections),
        )
}

fn line(
    this: &Entity<Settings>,
    section: Section,
    is_chosen: bool,
    is_wide: bool,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let colors = theme(cx);
    let name = section.name(language(cx));
    let id = ElementId::from(("section", section as usize));
    let focus = own_focus(&id, window, cx);
    let itself = this.clone();
    div()
        .id(id)
        .debug_selector(move || format!("section-{}", section as usize))
        .role(Role::Tab)
        .aria_label(name)
        .aria_selected(is_chosen)
        .track_focus(&focus)
        .child(place_of(&focus))
        .relative()
        .flex()
        .items_center()
        .gap(M)
        .min_h(u(30.0))
        // A line with only its icon has the icon in its middle.
        .map(|line| {
            if is_wide {
                line.px(M)
            } else {
                line.justify_center()
            }
        })
        .rounded(u(6.0))
        .border_1()
        .border_color(transparent_black())
        .map(|line| {
            if is_chosen {
                line.bg(colors.hover)
            } else {
                line.text_color(colors.text_2)
                    .hover(move |style| style.bg(colors.hover))
            }
        })
        .focus_visible(move |style| style.border_color(colors.select))
        .font_weight(FontWeight::MEDIUM)
        .on_click(move |_, window, cx| {
            itself.update(cx, |settings, cx| settings.show(section, window, cx));
        })
        .child(icon(section.icon()).size(u(15.0)))
        .map(|line| {
            if is_wide {
                line.child(div().min_w_0().truncate().child(name))
            } else {
                line.tooltip(move |_, cx| tooltip(name, cx))
                    .tooltip_show_delay(TOOLTIP_DELAY)
            }
        })
}
