//! What each section of the settings has.

use gpui::{
    AnyElement, App, Div, ElementId, Entity, IntoElement, ParentElement, Role, SharedString,
    Stateful, Text, Window, div, prelude::*,
};
use guild_app::{Percent, Preferences, Setting, Theme};

use super::licenses::PACKAGES;
use super::{Section, Settings};
use crate::app::choices::{choices, choose, is_unsaved};
use crate::assets::Icon;
use crate::copies::make;
use crate::format::day;
use crate::parts::button::{Button, Look};
use crate::parts::facts::fact;
use crate::parts::heading::small;
use crate::parts::options::Choice;
use crate::parts::problem::problem;
use crate::parts::said::said;
use crate::parts::select::Select;
use crate::parts::style::TextStyles;
use crate::parts::switch::switch;
use crate::texts::{Language, copies, language, settings};
use crate::theme::{TEXT_SIZES, ZOOMS, nearest, theme, u};

/// Name of the main key of the shortcuts.
const MAIN_KEY: &str = "Ctrl";
/// The project, for the license list.
const ADDRESS: &str = env!("CARGO_PKG_REPOSITORY");

/// The content of the open section.
pub fn content(
    this: &Entity<Settings>,
    is_wide: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(section) = this.read(cx).open.as_ref().map(|open| open.section) else {
        return div().into_any_element();
    };
    let content = match section {
        Section::General => general(is_wide, window, cx),
        Section::Data => data(this, cx),
        Section::About => about(this, cx),
    };
    let unsaved = is_unsaved(cx).then(|| {
        let text = settings::not_saved(language(cx));
        div().pb(u(16.0)).child(problem(text, cx))
    });
    div().children(unsaved).child(content).into_any_element()
}

/// A part of a section, with its name and a line above when another one is before it.
fn part(name: &'static str, is_first: bool, content: impl IntoElement, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(u(15.0))
        .when(!is_first, |part| {
            part.mt(u(11.5))
                .pt(u(22.5))
                .border_t_1()
                .border_color(theme(cx).rule.opacity(0.5))
        })
        .child(small(name))
        .child(content)
}

/// A setting with its control: in one line, or below the name when there is less space.
fn row(
    name: &'static str,
    help: impl IntoElement,
    control: impl IntoElement,
    is_wide: bool,
    cx: &App,
) -> Div {
    div()
        .flex()
        .map(|row| {
            if is_wide {
                row.items_center().justify_between().gap(u(16.0))
            } else {
                row.flex_col().gap(u(6.0))
            }
        })
        .p(u(4.0))
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .gap(u(2.0))
                // The control says this name to a screen reader.
                .child(name)
                .child(div().note().text_color(theme(cx).text_2).child(help)),
        )
        .child(div().flex().flex_none().gap(u(6.0)).child(control))
}

/// A list of values, with the button that goes back to the usual one.
fn values<T: Copy + PartialEq + 'static>(
    id: &'static str,
    name: &'static str,
    list: Vec<Choice<T>>,
    (now, usual): (T, T),
    setting: fn(T) -> Setting,
    cx: &App,
) -> Div {
    div()
        .flex()
        .gap(u(6.0))
        .child(Select::new(id, name, list, Some(now)).small().on_choose(
            move |value, window, cx| {
                choose(setting(*value), window.appearance(), cx);
            },
        ))
        .child(
            Button::icon(
                SharedString::from(format!("reset-{id}")),
                Icon::Reset,
                settings::reset(language(cx)),
            )
            .spoken(format!("{}: {name}", settings::reset(language(cx))))
            .look(Look::Beside)
            .disabled(now == usual)
            .on_press(move |_, window, cx| choose(setting(usual), window.appearance(), cx)),
        )
}

fn percents(sizes: &[Percent]) -> Vec<Choice<Percent>> {
    let choice = |size: &Percent| Choice::new(*size, format!("{}%", size.0));
    sizes.iter().map(choice).collect()
}

fn general(is_wide: bool, window: &mut Window, cx: &mut App) -> Div {
    let language = language(cx);
    let (now, usual) = (choices(cx).clone(), Preferences::default());
    let themes = [Theme::System, Theme::Light, Theme::Dark]
        .map(|theme| Choice::new(theme, settings::themes(language, theme)));
    let languages = [None, Some(Language::En), Some(Language::Es)].map(|value| {
        let name = value.map_or_else(|| settings::as_system(language), settings::language_name);
        Choice::new(value, name)
    });
    let theme_control = values(
        "theme-setting",
        settings::app_theme(language),
        themes.to_vec(),
        (now.theme, usual.theme),
        Setting::Theme,
        cx,
    );
    let zoom = values(
        "zoom-setting",
        settings::app_zoom(language),
        percents(ZOOMS),
        (nearest(now.zoom, ZOOMS), usual.zoom),
        Setting::Zoom,
        cx,
    );
    let text_size = values(
        "text-size-setting",
        settings::text_size(language),
        percents(TEXT_SIZES),
        (nearest(now.text_size, TEXT_SIZES), usual.text_size),
        Setting::TextSize,
        cx,
    );
    let language_control = values(
        "language-setting",
        settings::app_language(language),
        languages.to_vec(),
        (now.language, usual.language),
        Setting::Language,
        cx,
    );
    let mut on_or_off = |id: &'static str, name, is_on: bool, setting: fn(bool) -> Setting| {
        let press = move |_: &_, window: &mut Window, cx: &mut App| {
            choose(setting(!is_on), window.appearance(), cx);
        };
        switch(id, name, is_on, press, window, cx)
    };
    let smooth = settings::smooth(language);
    let motion = on_or_off("motion-setting", smooth, now.motion, Setting::Motion);
    let notify = settings::notify(language);
    let notifications = on_or_off(
        "notifications-setting",
        notify,
        now.notifications,
        Setting::Notifications,
    );
    let theme_keys = shortcuts(
        settings::shortcut(language),
        &[&[MAIN_KEY, "Shift", "L"]],
        cx,
    );
    let zoom_keys = shortcuts(
        settings::shortcuts(language),
        &[&[MAIN_KEY, "+"], &[MAIN_KEY, "-"], &[MAIN_KEY, "0"]],
        cx,
    );
    let app_theme = settings::app_theme(language);
    let app_zoom = settings::app_zoom(language);
    let size = settings::text_size(language);
    let size_help = said(settings::text_size_help(language));
    let app_language = settings::app_language(language);
    let smooth_help = said(settings::smooth_help(language));
    let notify_help = said(settings::notify_help(language));
    let rows = [
        (
            settings::theme(language),
            row(app_theme, theme_keys, theme_control, is_wide, cx),
        ),
        (
            settings::zoom(language),
            row(app_zoom, zoom_keys, zoom, is_wide, cx),
        ),
        (
            settings::text(language),
            row(size, size_help, text_size, is_wide, cx),
        ),
        (
            settings::motion(language),
            row(smooth, smooth_help, motion, is_wide, cx),
        ),
        (
            settings::language(language),
            row(app_language, div(), language_control, is_wide, cx),
        ),
        (
            settings::notifications(language),
            row(notify, notify_help, notifications, is_wide, cx),
        ),
    ];
    let parts = rows
        .into_iter()
        .enumerate()
        .map(|(index, (name, row))| part(name, index == 0, row, cx));
    div().flex().flex_col().gap(u(11.0)).children(parts)
}

/// The shortcuts of a setting, with the keys in boxes.
fn shortcuts(label: &'static str, shortcuts: &[&[&'static str]], cx: &App) -> Stateful<Div> {
    let colors = theme(cx);
    let key = |name: &'static str| {
        div()
            .flex()
            .items_center()
            .justify_center()
            .min_w(u(16.0))
            .h(u(16.0))
            .px(u(4.0))
            .rounded(u(4.0))
            .border_1()
            .border_color(colors.rule)
            .bg(colors.key)
            .text_color(colors.text)
            .shadow_xs()
            .child(name)
    };
    let names: Vec<String> = shortcuts.iter().map(|keys| keys.join("+")).collect();
    div()
        .id(ElementId::Name(label.into()))
        .role(Role::Label)
        .aria_value(format!("{label} {}", names.join(", ")))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(u(15.0))
        .gap_y(u(4.0))
        .children(shortcuts.iter().enumerate().map(|(index, shortcut)| {
            let mut keys = div().flex().items_center().gap(u(2.0));
            if index == 0 {
                keys = keys.child(div().mr(u(4.0)).child(label));
            }
            for (index, name) in shortcut.iter().enumerate() {
                keys = keys
                    .when(index > 0, |keys| keys.child("+"))
                    .child(key(name));
            }
            keys
        }))
}

fn data(this: &Entity<Settings>, cx: &App) -> Div {
    let (language, colors) = (language(cx), theme(cx));
    let state = this.read(cx);
    let overview = state.desk.read(cx).overview().ready();
    let copy = overview.filter(|overview| !overview.groups.is_empty());
    let copy = copy.map(|overview| {
        let last =
            (overview.copy.made).map(|made| said(copies::last(language, day(language, made))));
        let content = div()
            .flex()
            .flex_col()
            .gap(u(8.0))
            .child(make(&state.copies, cx))
            .children(last.map(|last| div().note().text_color(colors.text_2).child(last)));
        part(copies::title(language), true, content, cx)
    });
    let has_copy = copy.is_some();
    let place = state.open.as_ref().map(|open| {
        let content = div()
            .flex()
            .flex_col()
            .gap(u(8.0))
            .child(fact(
                settings::folder(language),
                said(open.about.folder.clone()),
                &colors,
            ))
            .child(fact(
                settings::key(language),
                said(settings::keys(language, open.about.key)),
                &colors,
            ));
        part(settings::place(language), !has_copy, content, cx)
    });
    div()
        .flex()
        .flex_col()
        .gap(u(11.0))
        .children(copy)
        .children(place)
}

fn about(this: &Entity<Settings>, cx: &App) -> Div {
    let (language, colors) = (language(cx), theme(cx));
    let Some(open) = &this.read(cx).open else {
        return div();
    };
    let app = div()
        .flex()
        .flex_col()
        .gap(u(8.0))
        .child(fact(
            settings::version(language),
            said(open.about.version.clone()),
            &colors,
        ))
        .child(fact(
            settings::license(language),
            said(settings::LICENSE),
            &colors,
        ))
        .child(fact(settings::address(language), said(ADDRESS), &colors));
    let itself = this.clone();
    let list = PACKAGES.iter().enumerate();
    let list = list.map(|(at, package)| Choice::new(at, package.label()));
    let choice = Select::new("part", settings::part(language), list.collect(), open.part)
        .empty(settings::choose_part(language))
        .without_label()
        .on_choose(move |part, _, cx| {
            itself.update(cx, |settings, cx| settings.show_part(*part, cx));
        });
    let license = open
        .part
        .and_then(|part| PACKAGES.get(part))
        .map(|package| {
            let mut texts: Vec<_> = (package.texts().enumerate())
                .map(|(at, text)| {
                    div()
                        .pt(u(12.0))
                        .border_t_1()
                        .border_color(colors.rule)
                        .note()
                        .child(Text::new(("text", at).into(), text.into()))
                })
                .collect();
            if texts.is_empty() {
                texts.push(div().child(said(settings::no_text(language))));
            }
            div()
                .id(ElementId::Name(package.label()))
                .flex()
                .flex_col()
                .gap(u(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(u(4.0))
                        .child(fact(
                            settings::license(language),
                            said(package.license),
                            &colors,
                        ))
                        .child(fact(
                            settings::address(language),
                            said(package.address),
                            &colors,
                        )),
                )
                .children(texts)
        });
    let parts = div()
        .flex()
        .flex_col()
        .gap(u(16.0))
        .child(choice)
        .children(license);
    div()
        .flex()
        .flex_col()
        .gap(u(11.0))
        .child(part(crate::APP_NAME, true, app, cx))
        .child(part(settings::licenses(language), false, parts, cx))
}
