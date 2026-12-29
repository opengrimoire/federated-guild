//! Only the theme has colors. Every other part of the interface uses its names.

use super::Problem;

/// The interface.
const INTERFACE: &str = "apps/desktop/src/";
/// The only file with colors.
const THEME: &str = "apps/desktop/src/theme.rs";
/// Functions of GPUI that make a color.
const MAKERS: &[&str] = &["rgb", "rgba", "hsla"];
/// Functions of GPUI that are a color.
const NAMES: &[&str] = &["black", "white", "red", "green", "blue", "yellow"];
/// Types of a color, which a file can also fill by hand.
const TYPES: &[&str] = &["Hsla", "Rgba"];

/// Tells whether the rule is for a file.
pub fn applies(file: &str) -> bool {
    file.starts_with(INTERFACE) && file.ends_with(".rs") && file != THEME
}

/// Finds the colors of a file.
pub fn check(file: &str, source: &str) -> Vec<Problem> {
    let lines = (1..).zip(source.lines());
    lines
        .flat_map(|(line, text)| {
            colors(text).map(move |color| Problem {
                file: file.to_owned(),
                line,
                message: format!("a color outside the theme: {color}"),
            })
        })
        .collect()
}

/// The words of a line that make a color.
fn colors(line: &str) -> impl Iterator<Item = &str> {
    let code = line.split("//").next().unwrap_or(line);
    let is_word = |letter: char| letter.is_alphanumeric() || letter == '_';
    code.split(move |letter| !is_word(letter))
        .filter(|word| !word.is_empty())
        .filter(move |word| {
            // The word is a part of the line, so the distance between both is its place.
            let end = word.as_ptr() as usize - code.as_ptr() as usize + word.len();
            let rest = code[end..].trim_start();
            let before = code[..end - word.len()].trim_end();
            (MAKERS.contains(word) && rest.starts_with('('))
                || (NAMES.contains(word) && rest.starts_with("()") && !before.ends_with("fn"))
                || (TYPES.contains(word) && rest.starts_with('{') && !before.ends_with("->"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "apps/desktop/src/parts/button.rs";

    #[test]
    fn a_color_outside_the_theme_is_found() {
        for line in [
            "div().bg(rgb(0xFF_00_00))",
            "div().bg(gpui::white())",
            "let color = hsla(0.0, 0.0, 0.1, 1.0);",
            "let color = Hsla { h: 0.0, s: 0.0, l: 0.0, a: 1.0 };",
        ] {
            assert_eq!(check(FILE, line).len(), 1, "{line}");
        }
    }

    #[test]
    fn a_name_of_the_theme_is_not_a_color() {
        for line in [
            "div().bg(colors.surface)",
            "div().border_color(gpui::transparent_black())",
            "fn paint(color: Hsla) {",
            "fn ink() -> Hsla {",
            "// Not rgb(1, 2, 3).",
        ] {
            assert_eq!(check(FILE, line), [], "{line}");
        }
    }

    #[test]
    fn only_the_theme_can_have_colors() {
        assert!(applies(FILE));
        assert!(!applies(THEME));
        assert!(!applies("crates/guild-app/src/lib.rs"));
    }
}
