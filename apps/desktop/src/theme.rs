//! Colors and sizes. Every part of the interface uses these names, never a color of its own.

use std::cell::Cell;

use gpui::{App, Global, Hsla, Rems, WindowAppearance, rems, rgb};
use guild_app::{Percent, Theme as Choice};

/// The colors of a theme.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    /// Behind everything: the title bar.
    pub frame: Hsla,
    /// A control of the title bar under the pointer.
    pub frame_hover: Hsla,
    /// The page.
    pub surface: Hsla,
    /// A menu or a tooltip.
    pub raised: Hsla,
    /// A dialog.
    pub dialog: Hsla,
    /// Over a dialog, behind all the parts of the settings.
    pub inset: Hsla,
    /// A small button beside a control.
    pub button: Hsla,
    /// A key of a shortcut.
    pub key: Hsla,
    /// A row or a control of the page under the pointer.
    pub hover: Hsla,
    /// Behind a dialog.
    pub scrim: Hsla,
    /// The shadow of the window.
    pub shadow: Hsla,
    /// A line between parts.
    pub rule: Hsla,
    /// The edge of a control.
    pub rule_strong: Hsla,
    /// Main text.
    pub text: Hsla,
    /// Second level of text.
    pub text_2: Hsla,
    /// Third level of text: notes and examples.
    pub text_3: Hsla,
    /// The part of a scrollbar that moves.
    pub thumb: Hsla,
    /// The same under the pointer.
    pub thumb_hover: Hsla,
    /// The main action.
    pub accent: Hsla,
    /// Text on the main action.
    pub on_accent: Hsla,
    /// The button that closes the window, under the pointer.
    pub close: Hsla,
    /// The icon on that button.
    pub on_close: Hsla,
    /// The focus, and what the person chose.
    pub select: Hsla,
    /// Behind selected letters.
    pub selection: Hsla,
    /// Only the numbers of the own organization.
    pub own: Hsla,
    /// Behind the numbers of the own organization.
    pub own_soft: Hsla,
    /// The average of the group in a chart.
    pub group: Hsla,
    /// The spread of the group in a chart.
    pub group_soft: Hsla,
    /// The mark of an error, never a whole sentence.
    pub problem: Hsla,
}

impl Global for Theme {}

/// Opacity of what is behind a dialog, in both themes.
const SCRIM: f32 = 0.45;
/// Opacity of the shadow of the window, in both themes.
const SHADOW: f32 = 0.35;
/// Opacity of the line between parts, in both themes.
const RULE: f32 = 0.1;
/// Opacity of what is behind selected letters, in both themes.
const SELECTION: f32 = 0.3;

impl Theme {
    fn light() -> Self {
        Self {
            frame: color(0xEE_EE_F1),
            frame_hover: color(0xE0_E0_E5),
            surface: color(0xFF_FF_FF),
            raised: color(0xFF_FF_FF),
            dialog: color(0xFF_FF_FF),
            inset: color(0xF4_F4_F7).opacity(0.4),
            button: color(0xE2_E2_E7),
            key: color(0xF4_F4_F7),
            hover: color(0xE8_E8_ED),
            scrim: color(0x00_00_00).opacity(SCRIM),
            shadow: color(0x00_00_00).opacity(SHADOW),
            rule: color(0x00_00_14).opacity(RULE),
            rule_strong: color(0x82_82_8E),
            text: color(0x17_17_1F),
            text_2: color(0x52_52_5C),
            text_3: color(0x67_67_72),
            thumb: color(0xE2_E2_E7),
            thumb_hover: color(0x6F_6F_7A),
            accent: color(0x40_40_48),
            on_accent: color(0xF4_F4_F7),
            close: color(0xD9_3B_3B),
            on_close: color(0xFF_FF_FF),
            select: color(0x00_80_9A),
            selection: color(0x00_80_9A).opacity(SELECTION),
            own: color(0x94_47_00),
            own_soft: color(0xFC_EB_D9),
            group: color(0x4A_6F_A5),
            group_soft: color(0xD3_DE_EC),
            problem: color(0xA8_28_3A),
        }
    }

    fn dark() -> Self {
        Self {
            frame: color(0x15_15_18),
            frame_hover: color(0x2A_2B_2F),
            surface: color(0x1F_20_23),
            raised: color(0x35_36_38),
            dialog: color(0x2E_2F_31),
            inset: color(0x00_00_00).opacity(0.2),
            button: color(0x33_34_36),
            key: color(0x27_28_2A),
            hover: color(0x3B_3B_3F),
            scrim: color(0x00_00_00).opacity(SCRIM),
            shadow: color(0x00_00_00).opacity(SHADOW),
            rule: color(0xFF_FF_FF).opacity(RULE),
            rule_strong: color(0x86_86_92),
            text: color(0xEC_EC_F2),
            text_2: color(0xC2_C2_CC),
            text_3: color(0xA8_A8_B4),
            thumb: color(0x4A_4B_4F),
            thumb_hover: color(0x9C_9C_A8),
            accent: color(0xEC_EC_F2),
            on_accent: color(0x27_28_2A),
            close: color(0xE5_45_45),
            on_close: color(0xFF_FF_FF),
            select: color(0x0F_A3_BE),
            selection: color(0x0F_A3_BE).opacity(SELECTION),
            own: color(0xF2_A6_5A),
            own_soft: color(0x35_26_1A),
            group: color(0x7E_9C_C4),
            group_soft: color(0x26_34_4A),
            problem: color(0xF0_8C_95),
        }
    }
}

fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// Tells whether a choice is dark with the theme that the system has.
pub fn is_dark(choice: Choice, system: WindowAppearance) -> bool {
    match choice {
        Choice::Light => false,
        Choice::Dark => true,
        Choice::System => matches!(
            system,
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ),
    }
}

/// Sets the theme that the person chose, or the one of the system.
pub fn apply(choice: Choice, system: WindowAppearance, cx: &mut App) {
    let dark = is_dark(choice, system);
    cx.set_global(if dark { Theme::dark() } else { Theme::light() });
    cx.refresh_windows();
}

/// The colors now.
pub fn theme(cx: &App) -> Theme {
    *cx.global::<Theme>()
}

/// Pixels of one rem at the usual zoom. The real size follows the zoom of the person.
pub const ROOT: f32 = 16.0;

/// A length that follows the zoom of the person.
pub fn u(pixels: f32) -> Rems {
    rems(pixels / ROOT)
}

/// Levels of the zoom, in percent.
pub const ZOOMS: &[Percent] = &percents([50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200]);
/// Sizes of the text, in percent.
pub const TEXT_SIZES: &[Percent] = &percents([85, 90, 95, 100, 105, 110, 115, 120, 125, 130]);

const fn percents<const N: usize>(numbers: [u16; N]) -> [Percent; N] {
    let mut levels = [Percent(0); N];
    let mut index = 0;
    while index < N {
        levels[index] = Percent(numbers[index]);
        index += 1;
    }
    levels
}

/// The nearest of some levels. A file can have any number.
pub fn nearest(size: Percent, levels: &[Percent]) -> Percent {
    let near = levels.iter().min_by_key(|level| level.0.abs_diff(size.0));
    near.copied().unwrap_or(size)
}

/// The next level, or the same one at the end.
pub fn larger(size: Percent, levels: &[Percent]) -> Percent {
    let next = levels.iter().find(|level| level.0 > size.0);
    next.copied().unwrap_or(size)
}

/// The level before, or the same one at the start.
pub fn smaller(size: Percent, levels: &[Percent]) -> Percent {
    let before = levels.iter().rev().find(|level| level.0 < size.0);
    before.copied().unwrap_or(size)
}

fn factor(size: Percent) -> f32 {
    f32::from(size.0) / 100.0
}

/// Pixels of one rem with a zoom, before the scale of the text in the system.
pub fn root(zoom: Percent) -> f32 {
    ROOT * factor(nearest(zoom, ZOOMS))
}

thread_local! {
    /// The styles of text have no context, and only one thread draws.
    static TEXT_SIZE: Cell<f32> = const { Cell::new(1.0) };
}

/// Sets the size of the text for the next frame.
pub fn set_text_size(size: Percent) {
    TEXT_SIZE.set(factor(nearest(size, TEXT_SIZES)));
}

/// A length of text, which follows its size and the zoom.
pub fn t(pixels: f32) -> Rems {
    u(pixels * TEXT_SIZE.get())
}

#[cfg(test)]
mod tests;
