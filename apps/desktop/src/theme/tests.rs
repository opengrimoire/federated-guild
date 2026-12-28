use gpui::{Rgba, TestAppContext};

use super::*;

/// Contrast of two colors, as WCAG 2.2 defines it.
fn contrast(first: Hsla, second: Hsla) -> f32 {
    let light = |color: Hsla| {
        let color = Rgba::from(color);
        let part = |part: f32| {
            if part <= 0.040_45 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(color.r) + 0.7152 * part(color.g) + 0.0722 * part(color.b)
    };
    let (first, second) = (light(first), light(second));
    (first.max(second) + 0.05) / (first.min(second) + 0.05)
}

/// The color that a person sees where a part of the background shows through.
fn over(color: Hsla, background: Hsla) -> Hsla {
    background.blend(color)
}

const TEXT: f32 = 4.5;
const MARK: f32 = 3.0;

/// Each color with a background that it can have, and the lowest contrast that is allowed.
fn pairs(theme: &Theme) -> Vec<(&'static str, Hsla, Hsla, f32)> {
    let selected = over(theme.selection, theme.surface);
    let backgrounds = [
        theme.frame,
        theme.surface,
        theme.raised,
        theme.dialog,
        over(theme.inset, theme.dialog),
        theme.hover,
    ];
    let mut pairs = vec![
        ("text on the title bar", theme.text, theme.frame_hover, TEXT),
        (
            "text_2 on the title bar",
            theme.text_2,
            theme.frame_hover,
            TEXT,
        ),
        ("text on a small button", theme.text, theme.button, TEXT),
        ("text on a key", theme.text_2, theme.key, TEXT),
        ("selected text", theme.text, selected, TEXT),
        ("on_accent", theme.on_accent, theme.accent, TEXT),
        ("on_close", theme.on_close, theme.close, MARK),
        ("group", theme.group, theme.surface, MARK),
        ("group on its spread", theme.group, theme.group_soft, MARK),
        ("text on the spread", theme.text, theme.group_soft, TEXT),
        ("own on the spread", theme.own, theme.group_soft, MARK),
        ("own on own_soft", theme.own, theme.own_soft, TEXT),
        ("text on own_soft", theme.text, theme.own_soft, TEXT),
        ("text_2 on own_soft", theme.text_2, theme.own_soft, TEXT),
    ];
    for background in backgrounds {
        pairs.extend([
            ("text", theme.text, background, TEXT),
            ("text_2", theme.text_2, background, TEXT),
            ("text_3", theme.text_3, background, TEXT),
            ("own", theme.own, background, TEXT),
            ("problem", theme.problem, background, TEXT),
            ("accent", theme.accent, background, MARK),
            ("rule_strong", theme.rule_strong, background, MARK),
            ("select", theme.select, background, MARK),
        ]);
    }
    pairs
}

#[test]
fn each_color_has_enough_contrast_with_its_backgrounds() {
    for (name, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        let weak: Vec<_> = pairs(&theme)
            .into_iter()
            .map(|(pair, color, background, least)| (pair, contrast(color, background), least))
            .filter(|(_, found, least)| found < least)
            .collect();
        assert_eq!(weak, [], "in the {name} theme");
    }
}

#[gpui::test]
fn the_theme_is_the_one_of_the_person_or_of_the_system(cx: &mut TestAppContext) {
    let (light, dark) = (WindowAppearance::Light, WindowAppearance::Dark);
    for (choice, system, expected) in [
        (Choice::System, light, Theme::light()),
        (Choice::System, dark, Theme::dark()),
        (Choice::Light, dark, Theme::light()),
        (Choice::Dark, light, Theme::dark()),
    ] {
        cx.update(|cx| {
            apply(choice, system, cx);
            assert_eq!(theme(cx).surface, expected.surface);
        });
    }
}

#[test]
fn a_size_goes_through_its_levels() {
    let usual = Percent::default();
    assert_eq!(larger(usual, ZOOMS), Percent(110));
    assert_eq!(smaller(usual, ZOOMS), Percent(90));
    assert_eq!(larger(Percent(200), ZOOMS), Percent(200));
    assert_eq!(smaller(Percent(50), ZOOMS), Percent(50));
    assert_eq!(nearest(Percent(0), ZOOMS), Percent(50));
    assert_eq!(nearest(Percent(102), TEXT_SIZES), usual);
}

#[test]
fn the_text_follows_its_size_and_the_rest_does_not() {
    set_text_size(Percent(125));
    assert_eq!((t(16.0), u(16.0)), (rems(1.25), rems(1.0)));
    set_text_size(Percent::default());
    assert_eq!(t(16.0), rems(1.0));
    assert!((root(Percent(200)) - 2.0 * ROOT).abs() < f32::EPSILON);
}
