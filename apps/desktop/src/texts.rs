//! Every text of the interface, in English and in Spanish, side by side. The compiler refuses a text that one language does not have.

pub mod common;
pub mod copies;
pub mod faults;
pub mod file;
pub mod findings;
pub mod groups;
pub mod history;
pub mod propose;
pub mod result;
pub mod settings;
pub mod studies;
pub mod study;
pub mod time;

use gpui::{App, Global};

pub use guild_app::Language;

/// Writes the functions of a topic. Each one takes the language first.
///
/// - `name: "English", "Spanish";` is a text.
/// - `name(value): "English {value}", "Spanish {value}";` is a sentence. Both languages need every value, or it does not compile.
/// - `name #(value): "1 thing", "{count} things"; "1 cosa", "{count} cosas";` is a sentence with a count. The list of values can be empty.
/// - `name[Kind]: { Case: "English", "Spanish"; }` has a text for each case of a type. A new case without a text does not compile. It can also have values, but there the compiler does not see a value that one language forgets.
macro_rules! texts {
    () => {};
    ($name:ident: $en:literal, $es:literal; $($rest:tt)*) => {
        pub fn $name(language: $crate::texts::Language) -> &'static str {
            match language {
                $crate::texts::Language::En => $en,
                $crate::texts::Language::Es => $es,
            }
        }
        texts! { $($rest)* }
    };
    ($name:ident($($value:ident),+): $en:literal, $es:literal; $($rest:tt)*) => {
        pub fn $name(
            language: $crate::texts::Language,
            $($value: impl std::fmt::Display),+
        ) -> String {
            match language {
                $crate::texts::Language::En => format!($en, $($value = $value),+),
                $crate::texts::Language::Es => format!($es, $($value = $value),+),
            }
        }
        texts! { $($rest)* }
    };
    ($name:ident #($($value:ident),*):
        $en_one:literal, $en:literal; $es_one:literal, $es:literal; $($rest:tt)*) => {
        pub fn $name(
            language: $crate::texts::Language,
            count: usize
            $(, $value: impl std::fmt::Display)*
        ) -> String {
            let text = $crate::format::count(count);
            match (language, count) {
                ($crate::texts::Language::En, 1) => format!($en_one $(, $value = $value)*),
                ($crate::texts::Language::En, _) => format!($en, count = text $(, $value = $value)*),
                ($crate::texts::Language::Es, 1) => format!($es_one $(, $value = $value)*),
                ($crate::texts::Language::Es, _) => format!($es, count = text $(, $value = $value)*),
            }
        }
        texts! { $($rest)* }
    };
    ($name:ident[$kind:ident]: {
        $($case:ident: $en:literal, $es:literal;)+
    } $($rest:tt)*) => {
        pub fn $name(language: $crate::texts::Language, kind: $kind) -> &'static str {
            match (language, kind) {
                $(
                    ($crate::texts::Language::En, $kind::$case) => $en,
                    ($crate::texts::Language::Es, $kind::$case) => $es,
                )+
            }
        }
        texts! { $($rest)* }
    };
    ($name:ident[$kind:ident]($($value:ident),+): {
        $($case:ident: $en:literal, $es:literal;)+
    } $($rest:tt)*) => {
        pub fn $name(
            language: $crate::texts::Language,
            kind: $kind,
            $($value: impl std::fmt::Display),+
        ) -> String {
            match (language, kind) {
                $(
                    ($crate::texts::Language::En, $kind::$case) => format!($en),
                    ($crate::texts::Language::Es, $kind::$case) => format!($es),
                )+
            }
        }
        texts! { $($rest)* }
    };
}
use texts;

/// The language of the interface.
struct Current(Language);

impl Global for Current {}

/// The language of the interface.
pub fn language(cx: &App) -> Language {
    cx.global::<Current>().0
}

/// Changes the language. Without a choice of the person, the interface follows the system.
pub fn apply(chosen: Option<Language>, cx: &mut App) {
    cx.set_global(Current(chosen.unwrap_or_else(of_system)));
}

/// The first language of the system that the app has, or English.
fn of_system() -> Language {
    first_known(sys_locale::get_locales())
}

fn first_known(locales: impl Iterator<Item = String>) -> Language {
    locales
        .filter_map(|locale| match locale.split(['-', '_', '.']).next() {
            Some("en") => Some(Language::En),
            Some("es") => Some(Language::Es),
            _ => None,
        })
        .next()
        .unwrap_or(Language::En)
}

#[cfg(test)]
mod tests;
