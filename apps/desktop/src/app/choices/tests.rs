use gpui::TestAppContext;
use guild_app::{Percent, Theme};

use super::*;
use crate::testing::{Folder, until};

const LIGHT: WindowAppearance = WindowAppearance::Light;

fn started(folder: &Folder, cx: &mut TestAppContext) -> crate::work::Engine {
    let engine = folder.engine();
    // The file is written on the threads of the runtime.
    cx.executor().allow_parking();
    cx.update(|cx| {
        cx.set_global(engine.work());
        start(cx);
    });
    engine
}

#[gpui::test]
fn the_last_of_many_quick_choices_is_there_the_next_time(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let engine = started(&folder, cx);
    cx.update(|cx| {
        for percent in 100..=150 {
            choose(Setting::Zoom(Percent(percent)), LIGHT, cx);
        }
        choose(Setting::Theme(Theme::Dark), LIGHT, cx);
        assert_eq!(choices(cx).zoom, Percent(150));
    });
    // The window closes before the file has all of them.
    engine.close();
    let again = folder.engine();
    let saved = again.work().preferences();
    assert_eq!((saved.zoom, saved.theme), (Percent(150), Theme::Dark));
}

#[gpui::test]
fn a_choice_works_even_when_the_file_does_not_take_it(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let engine = started(&folder, cx);
    // A file is where the folder of the data must be.
    folder.block();
    cx.update(|cx| choose(Setting::Theme(Theme::Dark), LIGHT, cx));
    cx.update(|cx| assert_eq!(choices(cx).theme, Theme::Dark));
    until(cx, |cx| cx.update(|cx| is_unsaved(cx)));
    engine.close();
}
