//! The settings and what they change.

use std::path::PathBuf;

use guild_app::{Language, Preferences};

use super::*;

fn now(cx: &mut VisualTestContext) -> Preferences {
    cx.update(|_, cx| choices::choices(cx).clone())
}

fn is_open(cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds("close-settings").is_some()
}

#[gpui::test]
fn the_settings_open_and_close_in_each_way_and_give_the_focus_back(cx: &mut TestAppContext) {
    let (shell, cx) = example(Start::Usual, cx);
    go_to("Settings", cx);
    let before = cx.update(|window, cx| window.focused(cx));
    press_keys("enter", cx);
    assert!(is_open(cx));
    // Nothing below changes, and the keys do not open them twice.
    press_keys("alt-3 ctrl-,", cx);
    assert_eq!(view_of(&shell, cx), View::Studies);
    press_keys("escape", cx);
    assert!(!is_open(cx));
    assert_eq!(cx.update(|window, cx| window.focused(cx)), before);
    press_keys("ctrl-,", cx);
    assert!(is_open(cx));
    press("close-settings", cx);
    assert!(!is_open(cx));
    press("open-settings", cx);
    assert!(is_open(cx));
    cx.simulate_click(point(px(5.0), px(400.0)), Modifiers::default());
    assert!(!is_open(cx));
}

#[gpui::test]
fn each_setting_works_at_once_and_goes_back_to_the_usual_one(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    press_keys("ctrl-,", cx);
    for (name, keys) in [
        ("App theme", "enter down down enter"),
        ("App zoom", "enter down enter"),
        ("Text size", "enter down enter"),
    ] {
        go_to(name, cx);
        press_keys(keys, cx);
    }
    let chosen = now(cx);
    assert_eq!(chosen.theme, Theme::Dark);
    assert_eq!(chosen.zoom, Percent(110));
    assert_eq!(chosen.text_size, Percent(105));
    for name in ["Smooth scrolling", "Tell me about my studies"] {
        go_to(name, cx);
        press_keys("space", cx);
    }
    let chosen = now(cx);
    assert!(!chosen.motion && !chosen.notifications);
    assert!(cx.update(|_, cx| cx.reduce_motion()));
    for name in ["Reset: App theme", "Reset: App zoom", "Reset: Text size"] {
        go_to(name, cx);
        press_keys("enter", cx);
    }
    let chosen = now(cx);
    let usual = Preferences::default();
    assert_eq!(chosen.theme, usual.theme);
    assert_eq!(chosen.zoom, usual.zoom);
    assert_eq!(chosen.text_size, usual.text_size);
}

#[gpui::test]
fn the_language_changes_the_open_window_and_can_follow_the_system_again(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    press_keys("ctrl-,", cx);
    go_to("App language", cx);
    press_keys("enter down down enter", cx);
    assert_eq!(now(cx).language, Some(Language::Es));
    assert!(spoken(cx).contains("Tamaño del texto"));
    go_to("Restablecer: Idioma de la aplicación", cx);
    press_keys("enter", cx);
    assert_eq!(now(cx).language, None);
}

#[gpui::test]
fn a_copy_from_the_settings_shows_its_key_over_them(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    press_keys("ctrl-,", cx);
    press("section-1", cx);
    press("make-copy", cx);
    cx.simulate_new_path_selection(|_| Some(PathBuf::from("/one.guildcopy")));
    cx.run_until_parked();
    // The window is over the settings, so the press reaches its button.
    press("copy", cx);
    press("keep-key", cx);
    assert!(!spoken(cx).contains("Nobody can open the copy without this key"));
    assert!(is_open(cx));
}

#[gpui::test]
fn the_data_section_works_without_groups_and_after_a_fault(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Fault(Fault::DamagedData), cx);
    press_keys("ctrl-,", cx);
    press("section-1", cx);
    assert!(cx.debug_bounds("make-copy").is_none());
    assert!(spoken(cx).contains("org.opengrimoire.guild"));
}

#[gpui::test]
fn a_person_can_read_the_license_of_each_part(cx: &mut TestAppContext) {
    let (_, cx) = example(Start::Usual, cx);
    press_keys("ctrl-,", cx);
    press("section-2", cx);
    assert!(spoken(cx).contains("Apache 2.0"));
    go_to("Part", cx);
    press_keys("enter", cx);
    cx.simulate_input("source sans");
    press_keys("enter", cx);
    assert!(spoken(cx).contains("SIL OPEN FONT LICENSE"));
}

#[gpui::test]
fn the_choices_of_an_old_installation_are_still_there(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let old = r#"{ "language": "es", "theme": "dark" }"#;
    std::fs::create_dir(folder.join("data")).unwrap();
    std::fs::write(folder.join("data").join("preferences.json"), old).unwrap();
    let (engine, _, cx) = open(&folder, cx);
    let chosen = now(cx);
    assert_eq!(chosen.language, Some(Language::Es));
    assert_eq!(chosen.theme, Theme::Dark);
    assert!(chosen.motion && chosen.notifications);
    press_keys("ctrl-,", cx);
    assert!(spoken(cx).contains("Tamaño del texto"));
    go_to("Desplazamiento suave", cx);
    press_keys("space", cx);
    engine.close();
    let kept = saved(&folder);
    assert!(!kept.motion);
    assert_eq!(kept.language, Some(Language::Es));
}
