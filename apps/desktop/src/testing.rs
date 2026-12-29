//! What the tests of several modules use.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use gpui::{
    App, KeyDownEvent, KeyUpEvent, Keystroke, TestAppContext, VisualTestContext, WindowAppearance,
};
use guild_app::{KeyPlace, Language, Options, Theme};

use crate::work::Engine;

/// The longest wait for something that really happens on other threads.
const PATIENCE: Duration = Duration::from_secs(30);
const PAUSE: Duration = Duration::from_millis(5);

/// A folder that disappears after the test.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new() -> Self {
        static LAST: AtomicUsize = AtomicUsize::new(0);
        let number = LAST.fetch_add(1, Ordering::Relaxed);
        let name = format!("federated-guild-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    /// The path of something in it.
    pub fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// The core with its data in this folder.
    pub fn engine(&self) -> Engine {
        Engine::new(Options {
            folder: self.join("data"),
            key: KeyPlace::File,
            certificate: None,
        })
        .unwrap()
    }

    /// Makes the folder of the data impossible.
    pub fn block(&self) {
        std::fs::write(self.join("data"), "").unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Lets the window work until something is true.
pub fn until(cx: &mut TestAppContext, mut is_true: impl FnMut(&mut TestAppContext) -> bool) {
    until_within(PATIENCE, PAUSE, || {
        cx.run_until_parked();
        is_true(cx)
    });
}

/// Tries again after each pause until something is true.
pub fn until_within(limit: Duration, pause: Duration, mut is_true: impl FnMut() -> bool) {
    let start = Instant::now();
    loop {
        if is_true() {
            return;
        }
        assert!(start.elapsed() < limit, "it did not happen in time");
        std::thread::sleep(pause);
    }
}

/// What every control needs, without a core.
pub fn dress(cx: &mut App) {
    crate::theme::apply(Theme::Light, WindowAppearance::Light, cx);
    crate::texts::apply(Some(Language::En), cx);
}

/// Presses keys and lets them go, as a person does. A button works only when its key goes up.
pub fn keys(names: &'static str, cx: &mut VisualTestContext) {
    for name in names.split(' ') {
        let keystroke = Keystroke::parse(name).unwrap();
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke });
    }
    cx.run_until_parked();
}

/// Lets some frames pass, for a movement that goes on after the first one.
pub fn frames(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
    }
}
