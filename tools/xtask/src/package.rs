//! The packages of the app: `.deb` and `.rpm` on Linux, and an installer on Windows.
//!
//! Each package has the program, its icons and its entry in the menu of the system. The data of a person is never part of one.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

use crate::files;

/// The package of the desktop app. Its program and its system package have the same name.
const APP: &str = "federated-guild";
/// The identifier of the window. The system joins the window to the entry of the menu with this name.
const IDENTIFIER: &str = "org.opengrimoire.guild";
/// One line about the app, for the lists of packages.
const SUMMARY: &str = "Compare organizations without sharing raw data";
/// More lines about the app, for the lists of packages.
const DESCRIPTION: [&str; 3] = [
    "A group of organizations compares itself, and no organization gives its",
    "raw data to anybody. Each organization calculates on its own computer.",
    "One server adds protected numbers and learns only the totals of a group.",
];
/// Who makes the packages.
const MAKER: &str = "opengrimoire";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const LICENSE: &str = env!("CARGO_PKG_LICENSE");
const ADDRESS: &str = env!("CARGO_PKG_REPOSITORY");

/// The files that go into a package, from the folder of the repository.
const FILES: &str = "apps/desktop/package";
/// The sizes of the icon for Linux. Each one is a file `SIZExSIZE.png`.
const ICON_SIZES: [u32; 3] = [32, 128, 256];
/// The file with the hash of each package.
const SUMS: &str = "SHA256SUMS";
/// The ends of the names of the packages.
const ENDS: [&str; 3] = [".deb", ".rpm", ".exe"];

/// Libraries that the program opens while it runs, so the tools do not find them in the file.
/// The window draws with Vulkan, or with OpenGL when the computer has no driver for Vulkan.
/// The library of OpenGL brings a driver with it, so the window opens with these packages alone.
/// The libraries of Wayland are for a system with Wayland.
const DEB_OPENED: &str = "libwayland-client0, libwayland-egl1, libvulkan1, libegl1";
/// A driver for Vulkan, and the service that opens the dialogs for files.
const DEB_RECOMMENDED: &str = "mesa-vulkan-drivers | vulkan-icd, xdg-desktop-portal, xdg-desktop-portal-gtk | xdg-desktop-portal-backend";
/// The same for a system with RPM, by the name of each library file.
const RPM_OPENED: [&str; 4] = [
    "libwayland-client.so.0()(64bit)",
    "libwayland-egl.so.1()(64bit)",
    "libvulkan.so.1()(64bit)",
    "libEGL.so.1()(64bit)",
];
const RPM_RECOMMENDED: [&str; 2] = ["mesa-vulkan-drivers", "xdg-desktop-portal"];
/// The number of the package for one version of the program.
const RPM_RELEASE: &str = "1";
/// How `dpkg-deb` packs the files. Every Debian and Ubuntu reads `xz`. The usual way of the tool on Ubuntu gives a larger package that an older Debian refuses.
const DEB_PACKING: &str = "-Zxz";
/// How `rpmbuild` packs the files: `xz`, as `dpkg-deb` does. The usual way of the tool depends on the system that builds, and on Ubuntu it gives a much larger package.
const RPM_PACKING: &str = "w6.xzdio";

/// A kind of package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Deb,
    Rpm,
    Installer,
}

impl Kind {
    fn from_name(name: &str) -> Result<Self, String> {
        match name {
            "deb" => Ok(Self::Deb),
            "rpm" => Ok(Self::Rpm),
            "installer" => Ok(Self::Installer),
            _ => Err(format!(
                "`{name}` is not a kind of package. The kinds are deb, rpm and installer."
            )),
        }
    }

    /// The kinds that this system can make.
    fn usual() -> Vec<Self> {
        if cfg!(target_os = "windows") {
            vec![Self::Installer]
        } else {
            vec![Self::Deb, Self::Rpm]
        }
    }
}

/// Builds the program for release and makes the packages. Without a name, it makes the kinds of this system.
///
/// # Errors
///
/// Fails when a kind has a wrong name, when the build fails, or when a tool of the system is missing or fails.
pub fn run(names: &[&str]) -> Result<(), String> {
    let kinds = if names.is_empty() {
        Kind::usual()
    } else {
        names
            .iter()
            .map(|name| Kind::from_name(name))
            .collect::<Result<_, _>>()?
    };
    plain_version(VERSION)?;
    let target = target()?;
    run_program(
        env!("CARGO"),
        &["build", "--release", "--locked", "--package", APP],
        &files::root(),
    )?;
    let program = target
        .join("release")
        .join(format!("{APP}{}", std::env::consts::EXE_SUFFIX));
    let output = target.join("packages");
    fs::create_dir_all(&output).map_err(|error| problem(&output, &error))?;
    for kind in kinds {
        let work = target.join("package").join(format!("{kind:?}"));
        if work.exists() {
            fs::remove_dir_all(&work).map_err(|error| problem(&work, &error))?;
        }
        let package = match kind {
            Kind::Deb => deb(&program, &work, &output)?,
            Kind::Rpm => rpm(&program, &work, &output)?,
            Kind::Installer => installer(&program, &output)?,
        };
        println!("{}", package.display());
    }
    write_sums(&output)
}

/// The folder where Cargo builds. This program is in a folder for its profile inside it.
fn target() -> Result<PathBuf, String> {
    let own = std::env::current_exe()
        .map_err(|error| format!("This program does not know its own place: {error}"))?;
    let folder = own.ancestors().nth(2);
    Ok(folder
        .ok_or("This program has no folder around it.")?
        .to_owned())
}

/// Puts the files that both packages for Linux have below `root`: the program, the entry of the menu and the icons.
fn stage(program: &Path, root: &Path) -> Result<(), String> {
    let files = files::root().join(FILES);
    copy(program, &root.join("usr/bin").join(APP))?;
    let entry = format!("{IDENTIFIER}.desktop");
    copy(
        &files.join("linux").join(&entry),
        &root.join("usr/share/applications").join(entry),
    )?;
    for size in ICON_SIZES {
        let name = format!("{size}x{size}");
        copy(
            &files.join("icons").join(format!("{name}.png")),
            &root
                .join("usr/share/icons/hicolor")
                .join(name)
                .join("apps")
                .join(format!("{APP}.png")),
        )?;
    }
    Ok(())
}

/// Gives each staged file the rights that an installed file has: everybody reads it, and only the owner changes it.
/// The rights of a copy depend on the settings of the person who builds, and a package must not.
#[cfg(unix)]
fn set_modes(folder: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt as _;

    /// The rights of a folder and of a program.
    const OPENED: u32 = 0o755;
    /// The rights of a file that is only read.
    const READ: u32 = 0o644;

    let set = |path: &Path, mode: u32| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
            .map_err(|error| problem(path, &error))
    };
    set(folder, OPENED)?;
    for entry in fs::read_dir(folder).map_err(|error| problem(folder, &error))? {
        let entry = entry.map_err(|error| problem(folder, &error))?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|error| problem(&path, &error))?;
        if kind.is_dir() {
            set_modes(&path)?;
        } else if path.parent().is_some_and(|parent| parent.ends_with("bin")) {
            set(&path, OPENED)?;
        } else {
            set(&path, READ)?;
        }
    }
    Ok(())
}

/// Makes the `.deb` with `dpkg-deb`.
fn deb(program: &Path, work: &Path, output: &Path) -> Result<PathBuf, String> {
    let architecture = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => return Err(format!("No name of Debian is known for `{other}`.")),
    };
    let root = work.join("root");
    stage(program, &root)?;
    copy(
        &files::root().join("LICENSE"),
        &root.join("usr/share/doc").join(APP).join("copyright"),
    )?;
    let linked = linked_packages(&root, work)?;
    let size = size_of(&root)?.div_ceil(1024);
    let control = control(architecture, size, &linked);
    write(&root.join("DEBIAN/control"), &control)?;
    // After the last file, because `dpkg-deb` also refuses a folder of control files with other rights.
    #[cfg(unix)]
    set_modes(&root)?;
    let package = output.join(format!("{APP}_{VERSION}_{architecture}.deb"));
    run_program(
        "dpkg-deb",
        &[
            "--build",
            "--root-owner-group",
            DEB_PACKING,
            &text(&root)?,
            &text(&package)?,
        ],
        work,
    )?;
    Ok(package)
}

/// The packages of Debian with the libraries that the program is linked to, as `dpkg-shlibdeps` finds them.
fn linked_packages(root: &Path, work: &Path) -> Result<String, String> {
    // The tool reads the file of a source package. An empty one is enough.
    write(&work.join("debian/control"), "")?;
    let program = text(&root.join("usr/bin").join(APP))?;
    let found = output_of("dpkg-shlibdeps", &["-O", &program], work)?;
    let packages = found
        .lines()
        .find_map(|line| line.strip_prefix("shlibs:Depends="))
        .ok_or("`dpkg-shlibdeps` did not give the packages of the libraries.")?;
    Ok(packages.trim().to_owned())
}

/// The description of the package for `dpkg`.
fn control(architecture: &str, kibibytes: u64, linked: &str) -> String {
    let mut control = format!(
        "Package: {APP}\n\
         Version: {VERSION}\n\
         Architecture: {architecture}\n\
         Maintainer: {MAKER}\n\
         Installed-Size: {kibibytes}\n\
         Depends: {linked}, {DEB_OPENED}\n\
         Recommends: {DEB_RECOMMENDED}\n\
         Section: misc\n\
         Priority: optional\n\
         Homepage: {ADDRESS}\n\
         Description: {SUMMARY}\n"
    );
    for line in DESCRIPTION {
        let _ = writeln!(control, " {line}");
    }
    control
}

/// Makes the `.rpm` with `rpmbuild`.
fn rpm(program: &Path, work: &Path, output: &Path) -> Result<PathBuf, String> {
    let root = work.join("root");
    stage(program, &root)?;
    copy(
        &files::root().join("LICENSE"),
        &root.join("usr/share/licenses").join(APP).join("LICENSE"),
    )?;
    #[cfg(unix)]
    set_modes(&root)?;
    let spec = work.join(format!("{APP}.spec"));
    write(&spec, &spec_text())?;
    let architecture = std::env::consts::ARCH;
    run_program(
        "rpmbuild",
        &[
            "-bb",
            "--target",
            architecture,
            "--define",
            &format!("_topdir {}", text(&work.join("rpmbuild"))?),
            "--define",
            &format!("_rpmdir {}", text(output)?),
            "--define",
            "_rpmfilename %%{NAME}-%%{VERSION}-%%{RELEASE}.%%{ARCH}.rpm",
            "--define",
            &format!("staged {}", text(&root)?),
            &text(&spec)?,
        ],
        work,
    )?;
    Ok(output.join(format!("{APP}-{VERSION}-{RPM_RELEASE}.{architecture}.rpm")))
}

/// The description of the package for `rpmbuild`. The folder with the files arrives as `staged`.
fn spec_text() -> String {
    let mut spec = format!(
        "Name: {APP}\n\
         Version: {VERSION}\n\
         Release: {RPM_RELEASE}\n\
         Summary: {SUMMARY}\n\
         License: {LICENSE}\n\
         URL: {ADDRESS}\n"
    );
    for library in RPM_OPENED {
        let _ = writeln!(spec, "Requires: {library}");
    }
    for package in RPM_RECOMMENDED {
        let _ = writeln!(spec, "Recommends: {package}");
    }
    let _ = writeln!(spec, "\n%global _binary_payload {RPM_PACKING}");
    // The program is complete already, so the tool does not strip it or look for its source.
    spec.push_str(
        "%global debug_package %{nil}\n\
         %global __os_install_post %{nil}\n\
         %global _build_id_links none\n\
         \n%description\n",
    );
    for line in DESCRIPTION {
        let _ = writeln!(spec, "{line}");
    }
    let _ = write!(
        spec,
        "\n%install\n\
         mkdir -p %{{buildroot}}\n\
         cp -a %{{staged}}/. %{{buildroot}}/\n\
         \n%files\n\
         %attr(0755, root, root) /usr/bin/{APP}\n\
         %attr(0644, root, root) /usr/share/applications/{IDENTIFIER}.desktop\n\
         %attr(0644, root, root) /usr/share/icons/hicolor/*/apps/{APP}.png\n\
         %dir %attr(0755, root, root) /usr/share/licenses/{APP}\n\
         %license %attr(0644, root, root) /usr/share/licenses/{APP}/LICENSE\n"
    );
    spec
}

/// Makes the installer for Windows with `makensis`.
fn installer(program: &Path, output: &Path) -> Result<PathBuf, String> {
    let files = files::root().join(FILES).join("windows");
    let package = output.join(format!("{APP}_{VERSION}_x64-setup.exe"));
    run_program(
        &makensis(),
        &[
            "/V2",
            // Without it, NSIS on Windows reads the texts of the script in the code page of the system.
            "/INPUTCHARSET",
            "UTF8",
            &format!("/DVERSION={VERSION}"),
            &format!("/DPROGRAM={}", text(program)?),
            &format!("/DICON={}", text(&files.join("icon.ico"))?),
            &format!("/DOUTPUT={}", text(&package)?),
            &text(&files.join("installer.nsi"))?,
        ],
        &files,
    )?;
    Ok(package)
}

/// The program of NSIS. Its installer does not always add it to the search path.
fn makensis() -> String {
    let usual = std::env::var_os("ProgramFiles(x86)")
        .map(|folder| PathBuf::from(folder).join("NSIS").join("makensis.exe"));
    match usual {
        Some(path) if path.is_file() => path.to_string_lossy().into_owned(),
        _ => "makensis".to_owned(),
    }
}

/// Refuses a version that is not three numbers. The version of a package for `rpm` and of a program for Windows has no other form,
/// and `dpkg` puts `1.0.0-beta` after `1.0.0`.
fn plain_version(version: &str) -> Result<(), String> {
    let mut parts = version.split('.');
    let is_number = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if parts
        .by_ref()
        .take(3)
        .filter(|part| is_number(part))
        .count()
        == 3
        && parts.next().is_none()
    {
        return Ok(());
    }
    Err(format!(
        "The packages need a version of three numbers, and `{version}` is not one."
    ))
}

/// Tells whether a file of the folder of the packages is a package of this version. The folder can still have older ones.
fn is_package_of(name: &str, version: &str) -> bool {
    let starts = [format!("{APP}_{version}_"), format!("{APP}-{version}-")];
    starts.iter().any(|start| name.starts_with(start)) && ENDS.iter().any(|end| name.ends_with(end))
}

/// Writes the hash of each package of this version in the folder, in the form that `sha256sum --check` reads.
fn write_sums(output: &Path) -> Result<(), String> {
    let mut names: Vec<String> = fs::read_dir(output)
        .map_err(|error| problem(output, &error))?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| is_package_of(name, VERSION))
        .collect();
    names.sort_unstable();
    let mut sums = String::new();
    for name in names {
        let path = output.join(&name);
        let content = fs::read(&path).map_err(|error| problem(&path, &error))?;
        sums.push_str(&sum_line(&content, &name));
    }
    print!("{sums}");
    write(&output.join(SUMS), &sums)
}

/// One line of the file with the hashes: the hash, two spaces and the name.
fn sum_line(content: &[u8], name: &str) -> String {
    let mut line = String::new();
    for byte in Sha256::digest(content) {
        let _ = write!(line, "{byte:02x}");
    }
    let _ = writeln!(line, "  {name}");
    line
}

/// The size of all files below a folder, in bytes.
fn size_of(folder: &Path) -> Result<u64, String> {
    let mut size = 0;
    for entry in fs::read_dir(folder).map_err(|error| problem(folder, &error))? {
        let entry = entry.map_err(|error| problem(folder, &error))?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|error| problem(&path, &error))?;
        size += if kind.is_dir() {
            size_of(&path)?
        } else {
            entry
                .metadata()
                .map_err(|error| problem(&path, &error))?
                .len()
        };
    }
    Ok(size)
}

/// Copies one file and makes the folders above the copy.
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(|error| problem(folder, &error))?;
    }
    fs::copy(from, to).map_err(|error| problem(from, &error))?;
    Ok(())
}

/// Writes one text file and makes the folders above it.
fn write(file: &Path, content: &str) -> Result<(), String> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(|error| problem(folder, &error))?;
    }
    fs::write(file, content).map_err(|error| problem(file, &error))
}

/// A path as text, for a tool that takes only text.
fn text(path: &Path) -> Result<String, String> {
    let text = path.to_str();
    Ok(text
        .ok_or_else(|| format!("{}: the path is not text", path.display()))?
        .to_owned())
}

fn problem(path: &Path, error: &std::io::Error) -> String {
    format!("{}: {error}", path.display())
}

/// Runs one program and shows what it writes.
fn run_program(name: &str, arguments: &[&str], folder: &Path) -> Result<(), String> {
    let status = Command::new(name)
        .args(arguments)
        .current_dir(folder)
        .status()
        .map_err(|error| format!("`{name}` did not start: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("`{name}` ended with a problem."))
    }
}

/// Runs one program and returns what it writes.
fn output_of(name: &str, arguments: &[&str], folder: &Path) -> Result<String, String> {
    let output = Command::new(name)
        .args(arguments)
        .current_dir(folder)
        .output()
        .map_err(|error| format!("`{name}` did not start: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(format!(
            "`{name}` ended with a problem: {}",
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_line_has_the_form_that_the_check_reads() {
        // The hash of an empty content is a known value of SHA-256.
        assert_eq!(
            sum_line(b"", "a.deb"),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  a.deb\n"
        );
    }

    #[test]
    fn the_package_asks_for_the_linked_and_the_opened_libraries() {
        let control = control("amd64", 12, "libc6 (>= 2.35)");
        assert!(control.contains("Depends: libc6 (>= 2.35), libwayland-client0"));
        assert!(control.contains("libvulkan1, libegl1"));
        assert!(control.contains("Installed-Size: 12\n"));
        // A line of the long description starts with one space, or `dpkg` reads it as a field.
        let description = control.split("Description: ").nth(1).unwrap_or_default();
        assert!(
            description
                .lines()
                .skip(1)
                .all(|line| line.starts_with(' '))
        );
    }

    #[test]
    fn the_package_for_rpm_asks_for_vulkan_and_opengl() {
        let spec = spec_text();
        assert!(
            spec.contains("Requires: libvulkan.so.1()(64bit)\nRequires: libEGL.so.1()(64bit)\n")
        );
        assert!(spec.contains(&format!("/usr/share/applications/{IDENTIFIER}.desktop")));
    }

    #[test]
    fn the_entry_of_the_menu_has_the_identifier_of_the_window() {
        let entry = files::read(&format!("{FILES}/linux/{IDENTIFIER}.desktop"));
        let entry = entry.unwrap_or_default();
        assert!(entry.contains(&format!("StartupWMClass={IDENTIFIER}\n")));
        assert!(entry.contains(&format!("Exec={APP}\n")));
        assert!(entry.contains(&format!("Icon={APP}\n")));
    }

    #[test]
    fn each_size_of_the_icon_has_a_file() {
        for size in ICON_SIZES {
            let file = files::root().join(format!("{FILES}/icons/{size}x{size}.png"));
            assert!(file.is_file(), "{}", file.display());
        }
    }

    #[test]
    fn only_a_version_of_three_numbers_makes_packages() {
        assert!(plain_version("0.1.0").is_ok());
        assert!(plain_version("12.0.34").is_ok());
        for wrong in ["0.2.0-beta.1", "1.0", "1.0.0.0", "1..0", "", "1.0.x"] {
            assert!(plain_version(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn the_hashes_are_only_for_the_packages_of_this_version() {
        assert!(is_package_of("federated-guild_0.1.0_amd64.deb", "0.1.0"));
        assert!(is_package_of("federated-guild-0.1.0-1.x86_64.rpm", "0.1.0"));
        assert!(is_package_of(
            "federated-guild_0.1.0_x64-setup.exe",
            "0.1.0"
        ));
        assert!(!is_package_of("federated-guild_0.1.0_amd64.deb", "0.2.0"));
        assert!(!is_package_of("federated-guild_0.1.01_amd64.deb", "0.1.0"));
        assert!(!is_package_of("SHA256SUMS", "0.1.0"));
    }

    #[test]
    fn only_a_known_kind_of_package_has_a_name() {
        assert_eq!(Kind::from_name("deb"), Ok(Kind::Deb));
        assert_eq!(Kind::from_name("installer"), Ok(Kind::Installer));
        assert!(Kind::from_name("msi").is_err());
    }
}
