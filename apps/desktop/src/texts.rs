//! Every text of the interface, in English and in Spanish, side by side. The compiler refuses a text that one language does not have, and a text without a level.

use gpui::{App, Global};

pub use guild_app::Language;

pub use crate::parts::detail::Detail;

/// Declares the catalogs, and makes the list of their tables for the tests.
macro_rules! catalogs {
    ($($name:ident),+ $(,)?) => {
        $(pub mod $name;)+

        /// The table of each catalog, with its name.
        #[cfg(test)]
        fn catalogs() -> Vec<(&'static str, &'static [Text])> {
            vec![$((stringify!($name), $name::TABLE)),+]
        }
    };
}

catalogs! {
    common, copies, faults, file, findings, groups, history, propose, result, settings, studies,
    study, time,
}

/// Where a text stands, which decides how long it can be.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// The name of a field, a row, a column, a tab or a marker, and a part of another text.
    Label,
    /// The name of a button. It starts with a verb.
    Button,
    /// The title of a page, a section or a dialog.
    Title,
    /// A sentence that is in sight.
    Line,
    /// The text of a help mark.
    Help,
    /// The inside of a fold or of a dialog.
    Detail,
    /// A text of a person or of a study, and a sentence of a fault that must name things.
    Given,
}

/// A text of a catalog as it is written there, for the tests of the limits.
#[cfg(test)]
#[derive(Debug)]
pub struct Text {
    /// The name of its function.
    pub name: &'static str,
    pub level: Level,
    /// Its forms: one, or one for each case of a kind, or the form of one thing and the form of many.
    pub forms: &'static [Form],
}

/// One form of a text. A value is still a name in braces.
#[cfg(test)]
#[derive(Debug)]
pub struct Form {
    /// The case of a kind, `1` for the form of one thing, or nothing.
    pub case: &'static str,
    pub english: &'static str,
    pub spanish: &'static str,
}

/// Writes the functions of a topic, and the table of its texts for the tests. Each function takes the language first. Each text has its level after the colon: `label`, `button`, `title`, `line`, `help`, `detail` or `given`.
///
/// - `name: label "English", "Spanish";` is a text.
/// - `name(value): line "English {value}", "Spanish {value}";` is a sentence. Both languages need every value, or it does not compile.
/// - `name #(value): line "1 thing", "{count} things"; "1 cosa", "{count} cosas";` is a sentence with a count. The list of values can be empty.
/// - `name[Kind]: label { Case: "English", "Spanish"; }` has a text for each case of a type. A new case without a text does not compile. It can also have values, but there the compiler does not see a value that one language forgets.
macro_rules! texts {
    (@functions) => {};
    (@functions $name:ident: $level:ident $en:literal, $es:literal; $($rest:tt)*) => {
        pub fn $name(language: $crate::texts::Language) -> texts!(@plain $level) {
            let text = match language {
                $crate::texts::Language::En => $en,
                $crate::texts::Language::Es => $es,
            };
            texts!(@wrap $level text)
        }
        texts! { @functions $($rest)* }
    };
    (@functions $name:ident($($value:ident),+): $level:ident $en:literal, $es:literal; $($rest:tt)*) => {
        pub fn $name(
            language: $crate::texts::Language,
            $($value: impl std::fmt::Display),+
        ) -> texts!(@made $level) {
            let text = match language {
                $crate::texts::Language::En => format!($en, $($value = $value),+),
                $crate::texts::Language::Es => format!($es, $($value = $value),+),
            };
            texts!(@wrap $level text)
        }
        texts! { @functions $($rest)* }
    };
    (@functions $name:ident #($($value:ident),*): $level:ident
        $en_one:literal, $en:literal; $es_one:literal, $es:literal; $($rest:tt)*) => {
        pub fn $name(
            language: $crate::texts::Language,
            count: usize
            $(, $value: impl std::fmt::Display)*
        ) -> texts!(@made $level) {
            let number = $crate::format::count(count);
            let text = match (language, count) {
                ($crate::texts::Language::En, 1) => format!($en_one $(, $value = $value)*),
                ($crate::texts::Language::En, _) => format!($en, count = number $(, $value = $value)*),
                ($crate::texts::Language::Es, 1) => format!($es_one $(, $value = $value)*),
                ($crate::texts::Language::Es, _) => format!($es, count = number $(, $value = $value)*),
            };
            texts!(@wrap $level text)
        }
        texts! { @functions $($rest)* }
    };
    (@functions $name:ident[$kind:ident]: $level:ident {
        $($case:ident: $en:literal, $es:literal;)+
    } $($rest:tt)*) => {
        pub fn $name(language: $crate::texts::Language, kind: $kind) -> texts!(@plain $level) {
            let text = match (language, kind) {
                $(
                    ($crate::texts::Language::En, $kind::$case) => $en,
                    ($crate::texts::Language::Es, $kind::$case) => $es,
                )+
            };
            texts!(@wrap $level text)
        }
        texts! { @functions $($rest)* }
    };
    (@functions $name:ident[$kind:ident]($($value:ident),+): $level:ident {
        $($case:ident: $en:literal, $es:literal;)+
    } $($rest:tt)*) => {
        pub fn $name(
            language: $crate::texts::Language,
            kind: $kind,
            $($value: impl std::fmt::Display),+
        ) -> texts!(@made $level) {
            let text = match (language, kind) {
                $(
                    ($crate::texts::Language::En, $kind::$case) => format!($en),
                    ($crate::texts::Language::Es, $kind::$case) => format!($es),
                )+
            };
            texts!(@wrap $level text)
        }
        texts! { @functions $($rest)* }
    };

    (@plain detail) => { $crate::parts::detail::Detail };
    (@plain $level:ident) => { texts!(@known $level &'static str) };
    (@made detail) => { $crate::parts::detail::Detail };
    (@made $level:ident) => { texts!(@known $level String) };
    (@wrap detail $text:ident) => { $crate::parts::detail::Detail::new($text) };
    (@wrap $level:ident $text:ident) => { texts!(@known $level $text) };
    (@known label $($as:tt)+) => { $($as)+ };
    (@known button $($as:tt)+) => { $($as)+ };
    (@known title $($as:tt)+) => { $($as)+ };
    (@known line $($as:tt)+) => { $($as)+ };
    (@known help $($as:tt)+) => { $($as)+ };
    (@known given $($as:tt)+) => { $($as)+ };

    (@table [$($done:tt)*]) => {
        /// Every text of this catalog as it is written here.
        #[cfg(test)]
        pub const TABLE: &[$crate::texts::Text] = &[$($done)*];
    };
    (@table [$($done:tt)*] $name:ident $(($($value:ident),+))?: $level:ident
        $en:literal, $es:literal; $($rest:tt)*) => {
        texts! { @table [$($done)* texts!(@text $name $level [("", $en, $es)]),] $($rest)* }
    };
    (@table [$($done:tt)*] $name:ident #($($value:ident),*): $level:ident
        $en_one:literal, $en:literal; $es_one:literal, $es:literal; $($rest:tt)*) => {
        texts! {
            @table [$($done)* texts!(@text $name $level [("1", $en_one, $es_one) ("", $en, $es)]),]
            $($rest)*
        }
    };
    (@table [$($done:tt)*] $name:ident[$kind:ident] $(($($value:ident),+))?: $level:ident {
        $($case:ident: $en:literal, $es:literal;)+
    } $($rest:tt)*) => {
        texts! {
            @table [$($done)* texts!(@text $name $level [$((stringify!($case), $en, $es))+]),]
            $($rest)*
        }
    };
    (@text $name:ident $level:ident [$(($case:expr, $en:literal, $es:literal))+]) => {
        $crate::texts::Text {
            name: stringify!($name),
            level: texts!(@level $level),
            forms: &[$($crate::texts::Form { case: $case, english: $en, spanish: $es }),+],
        }
    };

    (@level label) => { $crate::texts::Level::Label };
    (@level button) => { $crate::texts::Level::Button };
    (@level title) => { $crate::texts::Level::Title };
    (@level line) => { $crate::texts::Level::Line };
    (@level help) => { $crate::texts::Level::Help };
    (@level detail) => { $crate::texts::Level::Detail };
    (@level given) => { $crate::texts::Level::Given };

    ($($all:tt)*) => {
        texts! { @functions $($all)* }
        texts! { @table [] $($all)* }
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
