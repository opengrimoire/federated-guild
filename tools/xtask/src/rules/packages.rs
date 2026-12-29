//! Only the desktop app knows the interface library, so every other part also works without a screen.

use super::Problem;

/// The name of a manifest of Cargo.
const MANIFEST: &str = "Cargo.toml";
/// The manifest of the workspace, which gives the version, and the one of the desktop app.
const FREE: &[&str] = &["Cargo.toml", "apps/desktop/Cargo.toml"];
/// The start of the names of the packages of the interface library.
const LIBRARY: &str = "gpui";
/// The end of a table that has dependencies.
const TABLE: &str = "dependencies";

/// Tells whether the rule is for a file.
pub fn applies(file: &str) -> bool {
    file.rsplit('/').next() == Some(MANIFEST) && !FREE.contains(&file)
}

/// Finds the lines of a manifest that depend on the interface library.
pub fn check(file: &str, source: &str) -> Vec<Problem> {
    let mut has_packages = false;
    let mut problems = Vec::new();
    for (line, text) in (1..).zip(source.lines()) {
        let text = text.split('#').next().unwrap_or(text).trim();
        let name = if let Some(table) = text.strip_prefix('[') {
            let table = table.trim_end_matches(']').trim();
            has_packages = table.ends_with(TABLE);
            // A package can have its own table, such as `[dependencies.name]`.
            let (before, last) = table.rsplit_once('.').unwrap_or(("", table));
            before.ends_with(TABLE).then_some(last)
        } else if has_packages {
            let key = text.split(['=', '.']).next().unwrap_or(text);
            Some(key)
        } else {
            None
        };
        let name = name.map(|name| name.trim().trim_matches(['"', '\'']));
        let is_renamed = has_packages && renamed(text).is_some_and(is_library);
        if name.is_some_and(is_library) || is_renamed {
            problems.push(Problem {
                file: file.to_owned(),
                line,
                message: "only the desktop app depends on the interface library".to_owned(),
            });
        }
    }
    problems
}

/// Tells whether a package is a part of the interface library.
fn is_library(name: &str) -> bool {
    name.starts_with(LIBRARY)
}

/// The real name of a package that a manifest calls in another way.
fn renamed(line: &str) -> Option<&str> {
    let (_, rest) = line.split_once("package")?;
    let rest = rest.trim_start().strip_prefix('=')?.trim_start();
    rest.strip_prefix('"')?.split('"').next()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "crates/guild-app/Cargo.toml";

    #[test]
    fn a_crate_that_depends_on_the_interface_library_is_found() {
        for source in [
            "[dependencies]\ngpui.workspace = true\n",
            "[dependencies]\ngpui_platform = { workspace = true }\n",
            "[dev-dependencies]\n\"gpui\" = \"0.3.0\"\n",
            "[dependencies.gpui]\nversion = \"0.3.0\"\n",
            "[target.'cfg(unix)'.dependencies]\nscreen = { package = \"gpui\", version = \"0.3.0\" }\n",
        ] {
            let problems = check(FILE, source);
            assert_eq!(problems.len(), 1, "{source}");
            assert!(problems[0].line <= 2);
        }
    }

    #[test]
    fn other_packages_and_other_tables_are_right() {
        for source in [
            "[dependencies]\nserde.workspace = true\n",
            "[package]\nname = \"gpui-like\"\n",
            "[dependencies]\n# gpui = \"0.3.0\"\n",
            "[features]\ngpui = []\n",
        ] {
            assert_eq!(check(FILE, source), [], "{source}");
        }
    }

    #[test]
    fn only_the_desktop_app_and_the_workspace_are_free() {
        assert!(applies(FILE));
        assert!(applies("tools/xtask/Cargo.toml"));
        assert!(!applies("Cargo.toml"));
        assert!(!applies("apps/desktop/Cargo.toml"));
        assert!(!applies("crates/guild-app/src/lib.rs"));
    }
}
