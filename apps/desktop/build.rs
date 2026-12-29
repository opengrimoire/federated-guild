//! Collects the licenses of the packages inside the program, because each one asks to stay with its copies.
//!
//! The result is a file with constants, which the settings show.

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use serde_json::Value;

/// Starts of the names of the files that a package must keep with its copies.
const NAMES: [&str; 7] = [
    "license",
    "licence",
    "copying",
    "copyright",
    "notice",
    "unlicense",
    "ofl",
];

/// A package inside the program.
struct Package {
    name: String,
    version: String,
    license: String,
    address: String,
    /// Where its texts are in the list of all texts.
    texts: Vec<usize>,
}

/// Every text once. Many packages have the same one with other line breaks.
#[derive(Default)]
struct Texts {
    all: Vec<String>,
    known: HashMap<String, usize>,
}

impl Texts {
    fn add(&mut self, text: &str) -> usize {
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        *self.known.entry(words).or_insert_with(|| {
            self.all.push(text.trim().replace("\r\n", "\n"));
            self.all.len() - 1
        })
    }

    fn add_files(&mut self, files: Vec<PathBuf>) -> Result<Vec<usize>, Box<dyn Error>> {
        let mut places = Vec::new();
        for file in files {
            let place = self.add(&String::from_utf8_lossy(&fs::read(file)?));
            if !places.contains(&place) {
                places.push(place);
            }
        }
        Ok(places)
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let here = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    for file in ["build.rs", "../../Cargo.lock", "Cargo.toml", "assets"] {
        println!("cargo::rerun-if-changed={file}");
    }
    let mut texts = Texts::default();
    let mut packages = crates(&here, &mut texts)?;
    packages.push(Package {
        name: "Source Sans 3".into(),
        version: String::new(),
        license: "OFL-1.1".into(),
        address: "https://github.com/adobe-fonts/source-sans".into(),
        texts: texts.add_files(vec![here.join("assets/fonts/OFL.md")])?,
    });
    packages.push(Package {
        name: "Lucide".into(),
        version: String::new(),
        license: "ISC".into(),
        address: "https://lucide.dev".into(),
        texts: texts.add_files(vec![here.join("assets/icons/LICENSE.md")])?,
    });
    packages.sort_by_cached_key(|package| (package.name.to_lowercase(), package.version.clone()));
    let target = Path::new(&env::var("OUT_DIR")?).join("licenses.rs");
    fs::write(target, written(&packages, &texts.all)?)?;
    #[cfg(windows)]
    add_icon(&here)?;
    Ok(())
}

/// Puts the icon and the description of the file into the program for Windows.
#[cfg(windows)]
fn add_icon(here: &Path) -> Result<(), Box<dyn Error>> {
    let folder = here.join("package/windows");
    println!("cargo::rerun-if-changed={}", folder.display());
    let part = |name: &str| env::var(format!("CARGO_PKG_VERSION_{name}"));
    let numbers = format!("{},{},{},0", part("MAJOR")?, part("MINOR")?, part("PATCH")?);
    let macros = [
        format!("VERSION_NUMBERS={numbers}"),
        format!("VERSION_TEXT=\"{}\"", env::var("CARGO_PKG_VERSION")?),
    ];
    let parameters = embed_resource::ParamsMacrosAndIncludeDirs(macros, [folder.clone()]);
    embed_resource::compile(folder.join("app.rc"), parameters).manifest_required()?;
    Ok(())
}

/// The packages that are linked into the program for this system. Tools, macros and tests are not part of it.
fn crates(here: &Path, texts: &mut Texts) -> Result<Vec<Package>, Box<dyn Error>> {
    let (itself, target) = (env::var("CARGO_PKG_NAME")?, env::var("TARGET")?);
    // Only this command knows the packages of one program. The other one joins what the whole project and its tests need.
    let tree = cargo(
        here,
        &[
            "tree",
            "--locked",
            "--package",
            &itself,
            "--target",
            &target,
            "--edges",
            "normal,no-proc-macro",
            "--prefix",
            "none",
            "--format",
            "{p}",
        ],
    )?;
    let linked: HashSet<(&str, &str)> = tree
        .lines()
        .filter_map(|line| line.split_once(" v"))
        .map(|(name, rest)| (name, rest.split_whitespace().next().unwrap_or_default()))
        .collect();
    let metadata = cargo(
        here,
        &[
            "metadata",
            "--format-version",
            "1",
            "--locked",
            "--filter-platform",
            &target,
        ],
    )?;
    let metadata: Value = serde_json::from_str(&metadata)?;
    let mut packages = Vec::new();
    for package in metadata["packages"].as_array().into_iter().flatten() {
        let text = |name: &str| package[name].as_str().unwrap_or_default().to_owned();
        let (name, version) = (text("name"), text("version"));
        // A package without a source is a part of this project.
        if !linked.contains(&(name.as_str(), version.as_str())) || package["source"].is_null() {
            continue;
        }
        let manifest = PathBuf::from(text("manifest_path"));
        let folder = manifest.parent().ok_or("a package has no folder")?;
        packages.push(Package {
            name,
            version,
            license: text("license"),
            address: text("repository"),
            texts: texts.add_files(license_files(folder, true)?)?,
        });
    }
    Ok(packages)
}

/// The answer of a command of Cargo.
fn cargo(here: &Path, arguments: &[&str]) -> Result<String, Box<dyn Error>> {
    let output = Command::new(env::var("CARGO")?)
        .args(arguments)
        .current_dir(here)
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

/// The license files of a package. A package can also keep those of its parts one folder deeper.
fn license_files(folder: &Path, looks_deeper: bool) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut entries = fs::read_dir(folder)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    let mut files = Vec::new();
    for entry in entries {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let kind = entry.file_type()?;
        if kind.is_dir() && looks_deeper {
            files.extend(license_files(&entry.path(), false)?);
        } else if kind.is_file() && is_license(&name) {
            files.push(entry.path());
        }
    }
    Ok(files)
}

/// Whether a file with this name, in small letters, has a license. `license.rs` is code.
fn is_license(name: &str) -> bool {
    let is_code = Path::new(name)
        .extension()
        .is_some_and(|end| end == "rs" || end == "toml" || end == "json" || end == "py");
    let is_named = NAMES.iter().any(|start| {
        name.strip_prefix(start).is_some_and(|rest| {
            let rest = rest.strip_prefix('s').unwrap_or(rest);
            rest.is_empty() || rest.starts_with(['.', '-', '_'])
        })
    });
    is_named && !is_code
}

/// The lists as constants.
fn written(packages: &[Package], texts: &[String]) -> Result<String, Box<dyn Error>> {
    let mut code = String::from("pub const PACKAGES: &[Package] = &[\n");
    for package in packages {
        let Package {
            name,
            version,
            license,
            address,
            texts,
        } = package;
        writeln!(
            code,
            "Package {{ name: {name:?}, version: {version:?}, license: {license:?}, address: {address:?}, texts: &{texts:?} }},"
        )?;
    }
    code.push_str("];\npub const TEXTS: &[&str] = &[\n");
    for text in texts {
        writeln!(code, "{text:?},")?;
    }
    code.push_str("];\n");
    Ok(code)
}
