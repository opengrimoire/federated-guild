//! Only a part writes a number for a space. A page uses a name of the scale, or a part that has the space.
//!
//! The check reads the text of the code, not its types. It does not find a length that gets a name first, as in `let gap = u(6.0)`, and is given to a method later.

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
/// Endings of a method of GPUI with a fixed space that are not a number, as in `p_px` and `mx_full`.
const FIXED: &[&str] = &["px", "full"];
/// How the ending of a method with a negative space starts, as in `mt_neg_1`.
const NEGATIVE: &str = "neg_";

/// The letters that start and end a text, a letter or a comment in the code.
const QUOTE: char = '"';
const TICK: char = '\'';
const ESCAPE: char = '\\';
const SLASH: char = '/';
const STAR: char = '*';
const HASH: char = '#';
const RAW: char = 'r';
const NEW_LINE: char = '\n';
/// What stays of a text and of a letter.
const NO_TEXT: &str = "\"\"";
const NO_LETTER: &str = "' '";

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
    let code = only_code(source);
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

/// The code with the same lines, without its comments and with nothing in its texts. So a parenthesis or two slashes in a text are not read as code.
fn only_code(source: &str) -> String {
    let letters: Vec<char> = source.chars().collect();
    let mut code = String::with_capacity(source.len());
    let mut at = 0;
    while let Some(&letter) = letters.get(at) {
        let rest = &letters[at..];
        let is_new_word = at == 0 || !is_word(letters[at - 1]);
        let (length, left) = match rest {
            [QUOTE, ..] => (1 + text(&rest[1..]), NO_TEXT),
            [SLASH, SLASH, ..] => (until(rest, &[NEW_LINE]), ""),
            [SLASH, STAR, ..] => (2 + through(&rest[2..], &[STAR, SLASH]), ""),
            [RAW, QUOTE | HASH, ..] if is_new_word => match raw_text(&rest[1..]) {
                Some(length) => (1 + length, NO_TEXT),
                None => (1, "r"),
            },
            [TICK, ESCAPE, _, ..] => (3 + through(&rest[3..], &[TICK]), NO_LETTER),
            [TICK, _, TICK, ..] => (3, NO_LETTER),
            _ => {
                code.push(letter);
                at += 1;
                continue;
            }
        };
        code.push_str(left);
        let lines = rest[..length].iter().filter(|&&letter| letter == NEW_LINE);
        code.extend(lines);
        at += length;
    }
    code
}

/// How many letters come before a mark, or all of them without the mark.
fn until(letters: &[char], mark: &[char]) -> usize {
    let found = letters.windows(mark.len()).position(|part| part == mark);
    found.unwrap_or(letters.len())
}

/// How many letters a part has with the mark that ends it.
fn through(letters: &[char], mark: &[char]) -> usize {
    (until(letters, mark) + mark.len()).min(letters.len())
}

/// The length of a text after its first quote, with the quote that closes it. A quote after a backslash does not close it.
fn text(letters: &[char]) -> usize {
    let mut at = 0;
    while let Some(&letter) = letters.get(at) {
        match letter {
            ESCAPE => at += 2,
            QUOTE => return at + 1,
            _ => at += 1,
        }
    }
    letters.len()
}

/// The length of a raw text after its `r`, or nothing if the hash starts a raw name. A backslash in it is a letter like the others, and it ends with a quote and as many hashes as it started with.
fn raw_text(letters: &[char]) -> Option<usize> {
    let hashes = letters.iter().take_while(|&&letter| letter == HASH).count();
    let inside = letters.get(hashes + 1..)?;
    let mut close = vec![QUOTE];
    close.resize(hashes + 1, HASH);
    (letters[hashes] == QUOTE).then(|| hashes + 1 + through(inside, &close))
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
    // A method such as `gap_2` has its number in its name. A method of the code can start like one, as `p_value` does.
    METHODS.iter().any(|method| {
        let value = call.name.strip_prefix(method);
        let value = value.and_then(|value| value.strip_prefix('_'));
        value.is_some_and(|value| {
            value.starts_with(|letter: char| letter.is_ascii_digit())
                || value.starts_with(NEGATIVE)
                || FIXED.contains(&value)
        })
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
    fn a_text_or_a_comment_is_not_code() {
        for line in [
            "div().child(\"a (\").gap(M)",
            "div().child(\".gap(u(6.0))\")",
            "div().child(r#\"a \" .gap(u(6.0))\"#)",
            "div().when(letter == '(', |row| row.gap(M))",
            "div().when(letter == '\\'', |row| row.gap(M))",
            "div() /* .gap(u(6.0)) */ .gap(M)",
            "fn of<'a>(row: &'a Row) -> Div { div().gap(M) }",
        ] {
            assert_eq!(check(FILE, line), [], "{line}");
        }
        for line in [
            "div().child(\"https://example.org\").gap(u(6.0))",
            "div().child(\"a (\").gap(u(6.0))",
            "div().child('(').gap(u(6.0))",
            "div().child(\"a \\\" b\").gap(u(6.0))",
            "div().child(r\"a\\\").gap(u(6.0))",
        ] {
            assert_eq!(check(FILE, line).len(), 1, "{line}");
        }
    }

    #[test]
    fn a_problem_after_a_long_text_has_its_line() {
        let source = "let text = \"one\ntwo\";\n/* three\nfour */\ndiv().gap(u(6.0))";
        assert_eq!(check(FILE, source)[0].line, 5);
    }

    #[test]
    fn a_method_that_only_starts_like_a_space_is_not_one() {
        for line in ["test.p_value()", "list.gap_of(row)", "row.m_estimate()"] {
            assert_eq!(check(FILE, line), [], "{line}");
        }
        for line in ["div().p_px()", "div().mx_full()", "div().p_0p5()"] {
            assert_eq!(check(FILE, line).len(), 1, "{line}");
        }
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
