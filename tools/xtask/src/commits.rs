//! The form of the commit messages: one line such as `feat(scope): text`, without an assistant and without an attribution.

use std::process::Command;

use crate::files;

/// The kinds of a change.
const KINDS: &[&str] = &[
    "feat", "fix", "refactor", "ci", "docs", "build", "test", "chore", "style", "perf", "revert",
];
/// Names of assistants. A message never names one.
const ASSISTANTS: &[&str] = &[
    "claude",
    "anthropic",
    "chatgpt",
    "openai",
    "codex",
    "copilot",
    "gemini",
];
/// Starts of lines that say who or what helped.
const ATTRIBUTIONS: &[&str] = &["co-authored-by", "generated-by", "assisted-by"];
/// The end of a line that names a session of an assistant, such as `Some-Session:`.
const SESSION: &str = "-session";
/// The middle of the line under which Git puts the changes when a person asks for them.
const SCISSORS: &str = " >8 ";
/// The start of a message that Git writes for `git revert`.
const REVERT: &str = "Revert \"";
/// The commit before the work of a branch, and the last one. CI gives both for a pull request.
const BASE: (&str, &str) = ("PR_BASE_SHA", "origin/dev");
const HEAD: (&str, &str) = ("PR_HEAD_SHA", "HEAD");

/// What is wrong in a message.
pub fn problems(message: &str) -> Vec<&'static str> {
    let text = message.trim();
    let first = text.lines().next().unwrap_or("");
    if first.starts_with(REVERT) && first.len() > REVERT.len() + 1 && first.ends_with('"') {
        return Vec::new();
    }
    let lower = text.to_lowercase();
    let names_assistant = lower
        .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
        .any(|word| ASSISTANTS.contains(&word));
    let has_attribution = lower.lines().any(|line| {
        let Some((start, _)) = line.split_once(':') else {
            return false;
        };
        let is_session = start.strip_suffix(SESSION).is_some_and(|name| {
            !name.is_empty() && name.chars().all(|letter| letter.is_ascii_lowercase())
        });
        ATTRIBUTIONS.contains(&start) || is_session
    });
    [
        (text.contains('\n'), "the message must have one line"),
        (
            !has_form(first),
            "the message must look like `feat(scope): text`",
        ),
        (names_assistant, "the message names an assistant"),
        (has_attribution, "the message has an attribution line"),
    ]
    .into_iter()
    .filter_map(|(is_wrong, problem)| is_wrong.then_some(problem))
    .collect()
}

/// Tells whether a line is a kind, maybe a scope, and a text that does not end with a period.
fn has_form(line: &str) -> bool {
    let Some((start, text)) = line.split_once(": ") else {
        return false;
    };
    let (kind, scope) = match start.split_once('(') {
        Some((kind, rest)) => (kind, rest.strip_suffix(')')),
        None => (start, Some("-")),
    };
    let is_scope = |scope: &str| {
        let is_letter =
            |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-';
        !scope.is_empty() && scope.chars().all(is_letter)
    };
    let starts_right = !text.starts_with(char::is_whitespace);
    let ends_right = !text.ends_with(|letter: char| letter == '.' || letter.is_whitespace());
    // The old rule asked for a first and a last letter, so one letter alone is too short.
    KINDS.contains(&kind)
        && scope.is_some_and(is_scope)
        && text.chars().count() >= 2
        && starts_right
        && ends_right
}

/// The message of a file that Git wrote, without the lines that are only for the person.
pub fn written(file: &str) -> String {
    let lines = file
        .lines()
        .take_while(|line| !(line.starts_with("# -") && line.contains(SCISSORS)));
    let lines: Vec<&str> = lines.filter(|line| !line.starts_with('#')).collect();
    lines.join("\n")
}

/// Checks the message of a commit that Git is about to make.
///
/// # Errors
///
/// Fails when the file cannot be read, or with what is wrong in the message.
pub fn check_file(path: &str) -> Result<(), String> {
    let file = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let problems = problems(&written(&file));
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// Checks the messages of the commits of this branch that `dev` does not have.
///
/// # Errors
///
/// Fails when Git does not answer, or with what is wrong in each message.
pub fn check_branch() -> Result<(), String> {
    let name = |(variable, default): (&str, &str)| {
        std::env::var(variable).unwrap_or_else(|_| default.to_owned())
    };
    let (base, head) = (name(BASE), name(HEAD));
    let start = git(&["merge-base", &base, &head])?;
    let range = format!("{start}..{head}");
    let commits = git(&["rev-list", "--no-merges", &range])?;
    let mut wrong = Vec::new();
    for commit in commits.lines() {
        let message = git(&["log", "-1", "--format=%B", commit])?;
        let short = commit.get(..7).unwrap_or(commit);
        wrong.extend(
            problems(&message)
                .into_iter()
                .map(|problem| format!("{short} {problem}")),
        );
    }
    if wrong.is_empty() {
        let count = commits.lines().count();
        println!("Commit messages: {count} checked, no problem");
        Ok(())
    } else {
        Err(wrong.join("\n"))
    }
}

/// The answer of Git to a command.
fn git(arguments: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(arguments)
        .current_dir(files::root())
        .output()
        .map_err(|error| format!("Git did not start: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_with_the_right_form_is_right() {
        for message in [
            "feat(data): read exact decimals\n",
            "fix: keep the cursor in the table",
            "Revert \"feat(data): read exact decimals\"\n\nThis reverts commit 1234567.",
            "docs(ui): say what the session of a person is not",
        ] {
            assert_eq!(problems(message), [] as [&str; 0], "{message}");
        }
    }

    #[test]
    fn a_message_with_another_form_is_found() {
        for message in [
            "Added things",
            "feat(Data): read exact decimals",
            "feat(data):read exact decimals",
            "feat(data): read exact decimals.",
            "feature: read exact decimals",
            "feat(): read exact decimals",
            "feat: x",
        ] {
            let expected = ["the message must look like `feat(scope): text`"];
            assert_eq!(problems(message), expected, "{message}");
        }
    }

    #[test]
    fn a_message_with_more_than_one_line_is_found() {
        let found = problems("feat(data): read exact decimals\n\nIt was wrong before.");
        assert_eq!(found, ["the message must have one line"]);
    }

    #[test]
    fn an_attribution_is_found() {
        let found = problems("feat: a thing\n\nCo-authored-by: Somebody <somebody@example.com>");
        assert_eq!(
            found,
            [
                "the message must have one line",
                "the message has an attribution line"
            ]
        );
        let found = problems("feat: a thing\n\nSome-Session: https://example.com/1");
        assert!(found.contains(&"the message has an attribution line"));
    }

    #[test]
    fn the_name_of_an_assistant_is_found() {
        let found = problems("feat: a thing from openai");
        assert_eq!(found, ["the message names an assistant"]);
        let found = problems("feat: a thing from Claude");
        assert_eq!(found, ["the message names an assistant"]);
        assert_eq!(problems("feat: read the codexes"), [] as [&str; 0]);
    }

    #[test]
    fn the_lines_that_git_adds_for_the_person_do_not_count() {
        let file = "feat(data): read exact decimals\n# Please enter the commit message.\n# ------------------------ >8 ------------------------\ndiff --git a/file b/file\n+Co-authored-by: nobody\n";
        assert_eq!(written(file), "feat(data): read exact decimals");
        assert_eq!(problems(&written(file)), [] as [&str; 0]);
    }
}
