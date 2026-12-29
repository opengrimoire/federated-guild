//! Only a part writes a number for a space. A page uses a name of the scale, or a part that has the space.

use super::Problem;

/// The interface.
const INTERFACE: &str = "apps/desktop/src/";
/// The parts, which own their space.
const PARTS: &str = "apps/desktop/src/parts/";
/// The file with the functions that make a length.
const THEME: &str = "apps/desktop/src/theme.rs";
/// Methods of GPUI that put space inside a thing, around it, or between its children.
const METHODS: &[&str] = &[
    "p", "px", "py", "pt", "pb", "pl", "pr", "m", "mx", "my", "mt", "mb", "ml", "mr", "gap",
    "gap_x", "gap_y",
];
/// Functions that make a length from a number. A constant in one of them is a number with a name.
const MAKERS: &[&str] = &["u", "t", "px", "rems", "relative"];
/// The only ending of a method with a fixed space that is not a number: the space takes the room that is free.
const FREE: &str = "auto";

/// A call of a method.
struct Call<'a> {
    /// Where the name starts in the code.
    at: usize,
    name: &'a str,
    /// The text between the parentheses.
    argument: &'a str,
}

/// Tells whether the rule is for a file.
pub fn applies(file: &str) -> bool {
    file.starts_with(INTERFACE)
        && file.ends_with(".rs")
        && !file.starts_with(PARTS)
        && file != THEME
}

/// Finds the spaces of a file that are not a name of the scale.
pub fn check(file: &str, source: &str) -> Vec<Problem> {
    let code = without_comments(source);
    calls(&code)
        .filter(is_outside)
        .map(|call| Problem {
            file: file.to_owned(),
            line: code[..call.at].matches('\n').count() + 1,
            message: format!(
                "a space outside the scale: .{}({})",
                call.name,
                in_one_line(call.argument)
            ),
        })
        .collect()
}

/// The code with the same lines and without their comments.
fn without_comments(source: &str) -> String {
    let lines = source
        .lines()
        .map(|line| line.split("//").next().unwrap_or(line));
    lines.collect::<Vec<_>>().join("\n")
}

/// A text of many lines as one line.
fn in_one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

/// Every call of a method in the code. The argument of a call can have many lines.
fn calls(code: &str) -> impl Iterator<Item = Call<'_>> {
    code.match_indices('.').filter_map(move |(dot, _)| {
        let rest = &code[dot + 1..];
        let end = rest.find(|letter| !is_word(letter)).unwrap_or(rest.len());
        let (name, after) = rest.split_at(end);
        let argument = after.strip_prefix('(')?;
        Some(Call {
            at: dot + 1,
            name,
            argument: &argument[..closing(argument)?],
        })
    })
}

/// The place of the parenthesis that closes an argument.
fn closing(argument: &str) -> Option<usize> {
    let mut depth = 0_usize;
    argument.char_indices().find_map(|(at, letter)| {
        match letter {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(at),
            ')' => depth -= 1,
            _ => {}
        }
        None
    })
}

/// Tells whether a call puts a space that the scale does not name.
fn is_outside(call: &Call<'_>) -> bool {
    if METHODS.contains(&call.name) {
        return has_number(call.argument) || has_maker(call.argument);
    }
    // A method such as `gap_2` has its number in its name.
    METHODS.iter().any(|method| {
        let value = call.name.strip_prefix(method);
        let value = value.and_then(|value| value.strip_prefix('_'));
        value.is_some_and(|value| value != FREE)
    })
}

/// Tells whether a text has a number. The digit of a name, or of a field of a tuple, is not a number.
fn has_number(argument: &str) -> bool {
    let mut before = ' ';
    argument.chars().any(|letter| {
        let starts = letter.is_ascii_digit() && !is_word(before) && before != '.';
        before = letter;
        starts
    })
}

/// Tells whether a text calls a function that makes a length.
fn has_maker(argument: &str) -> bool {
    MAKERS.iter().any(|maker| {
        argument.match_indices(maker).any(|(at, _)| {
            let before = argument[..at].chars().next_back();
            let is_whole = before.is_none_or(|letter| !is_word(letter) && letter != '.');
            is_whole && argument[at + maker.len()..].starts_with('(')
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "apps/desktop/src/study/page.rs";

    #[test]
    fn a_number_for_a_space_is_found() {
        for line in [
            "div().gap(u(6.0))",
            "div().mt(px(4.0))",
            "div().p(rems(0.5))",
            "div().px(u(if is_wide { 12.0 } else { 9.0 }))",
            "div().px(if is_wide { 12. } else { 9. })",
            "div().gap_x(relative(0.1))",
            "div().gap_2()",
            "div().p_4()",
            "div().gap_x_1p5()",
            "div().mt_neg_1()",
            "div().map(|row| row.pb(u(4.0)))",
        ] {
            assert_eq!(check(FILE, line).len(), 1, "{line}");
        }
    }

    #[test]
    fn a_number_with_a_name_is_found() {
        for line in [
            "div().gap(u(BETWEEN))",
            "div().mx(u(-EDGE))",
            "div().ml(u(-S.pixels()))",
            "div().pb(px(BAR))",
        ] {
            assert_eq!(check(FILE, line).len(), 1, "{line}");
        }
    }

    #[test]
    fn a_name_of_the_scale_is_not_a_number() {
        for line in [
            "div().gap(M)",
            "div().pt(if has_back { M } else { XL })",
            "div().px(layout.margin())",
            "div().mt(self.spaces.0)",
            "div().ml_auto()",
            "div().map(|row| row.px(S))",
            "stack(XS).child(line(S))",
            "div().w(u(240.0)).h(px(1.0)).top(u(3.0))",
            "let width = px(4.0);",
            "let part = list.map(|item| item.gap);",
            "// div().gap(u(6.0))",
        ] {
            assert_eq!(check(FILE, line), [], "{line}");
        }
    }

    #[test]
    fn an_argument_of_many_lines_is_read_whole() {
        let source = "div()\n    .flex()\n    .px(\n        u(if is_wide { 12.0 } else { 9.0 }),\n    )\n    .gap(M)";
        let problems = check(FILE, source);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].line, 3);
        assert_eq!(
            problems[0].message,
            "a space outside the scale: .px(u(if is_wide { 12.0 } else { 9.0 }),)"
        );
    }

    #[test]
    fn each_space_of_a_line_is_found() {
        assert_eq!(check(FILE, "div().px(u(8.0)).py(u(4.0)).gap(S)").len(), 2);
    }

    #[test]
    fn only_the_parts_write_a_number() {
        assert!(applies(FILE));
        assert!(applies("apps/desktop/src/scenes/controls.rs"));
        assert!(!applies("apps/desktop/src/parts/button.rs"));
        assert!(!applies(THEME));
        assert!(!applies("crates/guild-app/src/lib.rs"));
    }
}
