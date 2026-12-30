//! The fonts and the icons, inside the program.

use std::borrow::Cow;

use gpui::{App, AssetSource, Result, SharedString};

/// Name of the font.
pub const FONT: &str = "Source Sans 3";

macro_rules! icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        /// An icon of the interface.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icon { $(#[doc = $file] $name),* }

        impl Icon {
            /// Where [`Assets`] has it.
            pub const fn path(self) -> &'static str {
                match self { $(Self::$name => $file),* }
            }
        }

        fn find(path: &str) -> Option<&'static [u8]> {
            match path {
                $($file => Some(include_bytes!(concat!("../assets/icons/", $file)).as_slice()),)*
                _ => None,
            }
        }

        const PATHS: &[&str] = &[$($file),*];
    };
}

icons! {
    Appearance = "palette.svg",
    Back = "arrow-left.svg",
    Check = "check.svg",
    Clock = "clock.svg",
    Close = "x.svg",
    Data = "folder.svg",
    Dot = "circle-dot.svg",
    Down = "chevron-down.svg",
    Groups = "users.svg",
    Help = "circle-question-mark.svg",
    History = "history.svg",
    Info = "info.svg",
    Loader = "loader.svg",
    Maximize = "square.svg",
    Minimize = "minus.svg",
    Moon = "moon.svg",
    Next = "chevron-right.svg",
    Nothing = "circle-slash.svg",
    Reset = "rotate-ccw.svg",
    Restore = "minimize-2.svg",
    Search = "search.svg",
    Settings = "settings.svg",
    Studies = "file-text.svg",
    Sun = "sun.svg",
    Warning = "triangle-alert.svg",
    You = "user.svg",
}

/// Gives the icons to GPUI.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(find(path).map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(PATHS
            .iter()
            .filter(|name| name.starts_with(path))
            .map(|name| SharedString::from(*name))
            .collect())
    }
}

/// Loads the fonts.
///
/// # Errors
///
/// Fails if the system cannot use them.
pub fn load_fonts(cx: &App) -> Result<()> {
    cx.text_system().add_fonts(vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/SourceSans3-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/SourceSans3-Semibold.ttf").as_slice()),
    ])
}
