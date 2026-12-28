//! Example states of the app, for images and for checks from outside. The app that ships does not have them.

mod trial;

use gpui::{App, AppContext, WindowOptions};

use trial::Trial;

/// The option that asks for a scene in place of the app.
const OPTION: &str = "--scene";

/// Opens the scene that the command line asks for. Without one it answers `false`.
pub fn show() -> bool {
    let mut arguments = std::env::args().skip(1);
    if arguments.next().as_deref() != Some(OPTION) {
        return false;
    }
    match arguments.next().as_deref() {
        Some("trial") => gpui_platform::application().run(open),
        other => eprintln!("There is no scene {other:?}"),
    }
    true
}

fn open(cx: &mut App) {
    if let Err(error) = crate::assets::load_fonts(cx) {
        eprintln!("The font was not loaded: {error}");
    }
    crate::theme::apply(guild_app::Theme::System, cx.window_appearance(), cx);
    crate::parts::field::bind(cx);
    trial::bind(cx);
    let options = WindowOptions {
        app_id: Some(crate::APP_ID.to_owned()),
        ..WindowOptions::default()
    };
    let window = cx.open_window(options, |window, cx| cx.new(|cx| Trial::new(window, cx)));
    cx.spawn(async move |cx| {
        if let Err(error) = window.await {
            eprintln!("The window did not open: {error}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}
