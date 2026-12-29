//! Every package that the product or its checks use has a license from the list of this file.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::files;

/// The licenses that the project accepts. None of them asks to open the code of the product.
const ALLOWED: &[&str] = &[
    "0BSD",
    "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception",
    "BSD-1-Clause",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "BSL-1.0",
    "BlueOak-1.0.0",
    "CC0-1.0",
    "CDLA-Permissive-2.0",
    "ISC",
    "MIT",
    "MIT-0",
    "MIT-CMU",
    "MPL-2.0",
    "NCSA",
    "OFL-1.1",
    "PSF-2.0",
    "Python-2.0",
    "Unicode-3.0",
    "Unlicense",
    "Zlib",
];
/// Names that old Python packages give to a license, and the identifier of each.
const OLD_NAMES: &[(&str, &str)] = &[
    ("Apache Software License", "Apache-2.0"),
    ("BSD License", "BSD-3-Clause"),
    ("ISC License (ISCL)", "ISC"),
    ("MIT License", "MIT"),
    ("Mozilla Public License 2.0 (MPL 2.0)", "MPL-2.0"),
    ("Python Software Foundation License", "PSF-2.0"),
];
/// The start of the line of a Python package that puts its license in a class.
const CLASSIFIER: &str = "License :: ";
/// A part of that line that some packages have and others do not.
const APPROVED: &str = "OSI Approved :: ";
/// The folder where `uv` installs the Python packages of the check against other programs.
const PYTHON: &str = "tools/oracle/.venv";
/// The folder with the packages, inside the folder of a version of Python or directly on Windows.
const PACKAGES: &str = "site-packages";
/// The end of the name of the folder that describes one Python package, and its file.
const DESCRIPTION: (&str, &str) = (".dist-info", "METADATA");

/// A package and the license that it declares.
#[derive(Debug, PartialEq, Eq)]
pub struct Package {
    /// The name, with the version when the source gives one.
    pub name: String,
    /// The license expression. It is empty when the package declares none.
    pub license: String,
}

/// Tells whether a license expression lets the project use the package.
///
/// With `OR` one accepted side is enough, and with `AND` both sides are needed.
pub fn is_allowed(expression: &str) -> bool {
    let spaced = expression
        .replace('/', " OR ")
        .replace('(', " ( ")
        .replace(')', " ) ");
    let mut parser = Parser {
        tokens: spaced.split_whitespace().collect(),
        position: 0,
    };
    parser.either() && parser.position == parser.tokens.len()
}

/// Reads a license expression from the left to the right.
struct Parser<'a> {
    tokens: Vec<&'a str>,
    position: usize,
}

impl<'a> Parser<'a> {
    fn next(&mut self) -> Option<&'a str> {
        let token = self.tokens.get(self.position).copied();
        self.position += 1;
        token
    }

    fn takes(&mut self, word: &str) -> bool {
        let is_next = self.tokens.get(self.position) == Some(&word);
        if is_next {
            self.position += 1;
        }
        is_next
    }

    fn either(&mut self) -> bool {
        let mut result = self.both();
        while self.takes("OR") {
            // The right side is read also when the left one is enough, so the whole expression is checked.
            let right = self.both();
            result = result || right;
        }
        result
    }

    fn both(&mut self) -> bool {
        let mut result = self.unit();
        while self.takes("AND") {
            let right = self.unit();
            result = result && right;
        }
        result
    }

    fn unit(&mut self) -> bool {
        let Some(token) = self.next() else {
            return false;
        };
        if token == "(" {
            let result = self.either();
            return self.takes(")") && result;
        }
        if !self.takes("WITH") {
            return ALLOWED.contains(&token);
        }
        let exception = self.next().unwrap_or("");
        ALLOWED.contains(&token) || ALLOWED.contains(&format!("{token} WITH {exception}").as_str())
    }
}

/// The packages of the answer of `cargo metadata`.
///
/// # Errors
///
/// Fails when the answer is not the JSON that Cargo documents.
pub fn rust_packages(metadata: &str) -> Result<Vec<Package>, String> {
    let wrong = |what: &str| format!("The answer of Cargo has no {what}.");
    let metadata: Value =
        serde_json::from_str(metadata).map_err(|error| format!("The answer of Cargo: {error}"))?;
    let packages = metadata["packages"].as_array();
    let packages = packages.ok_or_else(|| wrong("list of packages"))?;
    let package = |package: &Value| {
        let name = package["name"].as_str().ok_or_else(|| wrong("name"))?;
        let version = package["version"].as_str();
        let version = version.ok_or_else(|| wrong("version"))?;
        Ok(Package {
            name: format!("{name}@{version}"),
            license: package["license"].as_str().unwrap_or("").to_owned(),
        })
    };
    packages.iter().map(package).collect()
}

/// The name and the license of a Python package, from the file that describes it.
pub fn python_package(description: &str) -> Package {
    // The fields end at the first empty line. The text for people comes after it.
    let fields = description.lines().take_while(|line| !line.is_empty());
    let fields: Vec<(&str, &str)> = fields
        .filter_map(|line| line.split_once(": "))
        .map(|(name, value)| (name, value.trim()))
        .collect();
    let field = |wanted: &str| {
        let found = fields.iter().find(|(name, _)| *name == wanted);
        found.map(|(_, value)| *value)
    };
    let current = |name: &str| {
        let found = OLD_NAMES.iter().find(|(old, _)| *old == name);
        found.map(|(_, current)| *current)
    };
    let classes = fields.iter().filter(|(name, _)| *name == "Classifier");
    let class = classes
        .filter_map(|(_, value)| value.strip_prefix(CLASSIFIER))
        .map(|class| class.strip_prefix(APPROVED).unwrap_or(class))
        .next();
    let old = field("License").map(|name| current(name).unwrap_or(name));
    let license = field("License-Expression")
        .or_else(|| class.and_then(current))
        .or(old);
    Package {
        name: field("Name").unwrap_or("unknown").to_owned(),
        license: license.unwrap_or("").to_owned(),
    }
}

/// Checks the licenses of the Rust packages and of the Python packages.
///
/// # Errors
///
/// Fails when a list of packages cannot be read, or with each package that has another license.
pub fn run() -> Result<(), String> {
    let sources = [
        ("Rust", rust()?),
        ("Python", python(&files::root().join(PYTHON))?),
    ];
    let mut refused = Vec::new();
    for (source, packages) in &sources {
        let wrong = packages
            .iter()
            .filter(|package| !is_allowed(&package.license));
        let before = refused.len();
        refused.extend(wrong.map(|package| {
            format!(
                "{source}: {} has the license \"{}\"",
                package.name, package.license
            )
        }));
        if refused.len() == before {
            let count = packages.len();
            println!("Licenses of {source}: {count} packages, no problem");
        }
    }
    if refused.is_empty() {
        Ok(())
    } else {
        Err(refused.join("\n"))
    }
}

/// The packages of the lock file of Cargo, for every system.
fn rust() -> Result<Vec<Package>, String> {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--locked"])
        .current_dir(files::root())
        .output()
        .map_err(|error| format!("Cargo did not start: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    rust_packages(&String::from_utf8_lossy(&output.stdout))
}

/// The Python packages that `cargo xtask setup` installed.
fn python(environment: &Path) -> Result<Vec<Package>, String> {
    let missing = || {
        format!(
            "No Python packages in {}. Run `cargo xtask setup` first.",
            environment.display()
        )
    };
    let mut found = Vec::new();
    for folder in folders_named(environment, PACKAGES, 3) {
        for entry in entries(&folder) {
            let name = entry.file_name();
            if name.to_string_lossy().ends_with(DESCRIPTION.0) {
                let file = entry.path().join(DESCRIPTION.1);
                let description = std::fs::read_to_string(&file)
                    .map_err(|error| format!("{}: {error}", file.display()))?;
                found.push(python_package(&description));
            }
        }
    }
    if found.is_empty() {
        return Err(missing());
    }
    Ok(found)
}

/// The entries of a folder. A folder that cannot be read has none.
fn entries(folder: &Path) -> Vec<std::fs::DirEntry> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    entries.filter_map(Result::ok).collect()
}

/// The folders with a name, at most some steps under a folder.
fn folders_named(under: &Path, name: &str, steps: usize) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in entries(under) {
        let path = entry.path();
        // A link to a folder, such as `lib64`, would give the same packages again.
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        if entry.file_name().to_string_lossy() == name {
            found.push(path);
        } else if steps > 1 {
            found.extend(folders_named(&path, name, steps - 1));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_accepted_side_of_a_choice_is_enough() {
        assert!(is_allowed("MIT"));
        assert!(is_allowed("MIT OR GPL-2.0-only"));
        assert!(is_allowed("GPL-2.0-only OR MIT"));
        assert!(is_allowed("Unlicense/MIT"));
        assert!(is_allowed("Apache-2.0 WITH LLVM-exception OR MIT"));
        assert!(is_allowed("(MIT OR Apache-2.0) AND Unicode-3.0"));
    }

    #[test]
    fn a_license_that_asks_to_open_the_code_is_refused() {
        assert!(!is_allowed("GPL-3.0-or-later"));
        assert!(!is_allowed("MIT AND GPL-2.0-only"));
        assert!(!is_allowed("(MIT OR Apache-2.0) AND AGPL-3.0-only"));
        assert!(!is_allowed("GPL-2.0-only WITH Classpath-exception-2.0"));
    }

    #[test]
    fn an_expression_that_cannot_be_read_is_refused() {
        for expression in ["", "MIT OR", "(MIT", "MIT)", "MIT Apache-2.0", "OR"] {
            assert!(!is_allowed(expression), "{expression}");
        }
    }

    #[test]
    fn the_packages_of_cargo_have_their_version_and_their_license() {
        let metadata = r#"{"packages": [
            {"name": "a", "version": "1.2.3", "license": "MIT OR Apache-2.0"},
            {"name": "b", "version": "0.1.0", "license": null}
        ]}"#;
        let packages = rust_packages(metadata).unwrap();
        assert_eq!(packages[0].name, "a@1.2.3");
        assert!(is_allowed(&packages[0].license));
        assert_eq!(packages[1].license, "");
        assert!(!is_allowed(&packages[1].license));
        assert!(rust_packages("{}").is_err());
    }

    #[test]
    fn a_python_package_says_its_license_in_one_of_three_ways() {
        let package = python_package("Name: a\nLicense-Expression: MIT\n\nLicense: GPL");
        assert_eq!(package.name, "a");
        assert_eq!(package.license, "MIT");
        let package = python_package(
            "Name: b\r\nClassifier: Programming Language :: Python\r\nClassifier: License :: OSI Approved :: BSD License\r\n",
        );
        assert_eq!(package.license, "BSD-3-Clause");
        assert_eq!(
            python_package("Name: c\nLicense: MIT License\n").license,
            "MIT"
        );
        assert_eq!(
            python_package("Name: d\nLicense: GPL-3.0\n").license,
            "GPL-3.0"
        );
        assert_eq!(python_package("Name: e\n").license, "");
        // A field can go on in lines that have only spaces. The fields end at a line with nothing.
        let long = "Name: f\nLicense: Copyright of somebody\n        \n        All rights reserved.\nClassifier: License :: OSI Approved :: MIT License\n\nLicense-Expression: GPL-3.0\n";
        assert_eq!(python_package(long).license, "MIT");
    }

    #[test]
    fn a_folder_without_python_packages_is_a_problem() {
        let nowhere = files::root().join("target/no-such-folder");
        assert!(python(&nowhere).is_err());
    }
}
