//! The licenses of the parts inside the program, which the build collects.

use gpui::SharedString;

/// A package, a font or a set of icons inside the program.
#[derive(Clone, Copy, Debug)]
pub struct Package {
    pub name: &'static str,
    /// Empty for a part without versions.
    pub version: &'static str,
    /// The names of its licenses, as the package says them.
    pub license: &'static str,
    /// Where the project is. The app never opens it.
    pub address: &'static str,
    /// Where its texts are in [`TEXTS`].
    texts: &'static [usize],
}

include!(concat!(env!("OUT_DIR"), "/licenses.rs"));

impl Package {
    /// The name with the version, because two versions of a package can be inside.
    pub fn label(&self) -> SharedString {
        if self.version.is_empty() {
            self.name.into()
        } else {
            format!("{} {}", self.name, self.version).into()
        }
    }

    /// The texts that ask to stay with each copy.
    pub fn texts(&self) -> impl Iterator<Item = &'static str> + use<> {
        self.texts.iter().filter_map(|&at| TEXTS.get(at).copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_has_its_license() {
        let names: Vec<String> = PACKAGES
            .iter()
            .map(|package| package.name.to_lowercase())
            .collect();
        assert!(names.is_sorted());
        for expected in ["gpui", "source sans 3", "lucide", "tokio"] {
            assert!(names.iter().any(|name| name == expected), "{expected}");
        }
        for package in PACKAGES {
            let has_text = package.texts().any(|text| text.len() > 100);
            assert!(!package.license.is_empty() || has_text, "{package:?}");
            assert_eq!(package.texts().count(), package.texts.len());
        }
        for own in ["Source Sans 3", "Lucide", "gpui"] {
            let package = PACKAGES.iter().find(|package| package.name == own).unwrap();
            assert!(package.texts().count() > 0, "{own} has no text");
        }
    }

    #[test]
    fn the_parts_of_this_project_and_the_tools_are_not_in_the_list() {
        let is_strange = |package: &&Package| {
            package.name.starts_with("guild-") || ["proptest", "rcgen"].contains(&package.name)
        };
        assert!(PACKAGES.iter().find(is_strange).is_none());
    }
}
