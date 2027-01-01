//! What a computer needs before it can build a GPUI app. Without it, the
//! first `cargo run` stops in a build script, minutes in, and names a library
//! but not the package that brings it.
use std::process::{Command, Stdio};

/// GPUI's system libraries on Linux, as pkg-config calls them.
const LIBRARIES: [&str; 5] = [
    "fontconfig",
    "xcb",
    "xkbcommon",
    "xkbcommon-x11",
    "wayland-client",
];

/// A package manager and its command that installs what GPUI needs.
const PACKAGES: [(&str, &str); 3] = [
    (
        "apt-get",
        "sudo apt-get install build-essential pkg-config libfontconfig1-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev",
    ),
    (
        "dnf",
        "sudo dnf install gcc pkgconf-pkg-config fontconfig-devel libxcb-devel libxkbcommon-devel libxkbcommon-x11-devel wayland-devel",
    ),
    (
        "pacman",
        "sudo pacman -S --needed base-devel fontconfig libxcb libxkbcommon libxkbcommon-x11 wayland",
    ),
];

pub(super) struct Missing {
    pub(super) what: String,
    pub(super) fix: String,
}

/// What this computer lacks to build the app, and how to get it.
pub(super) fn missing() -> Option<Missing> {
    match std::env::consts::OS {
        "linux" => linux(runs),
        "macos" => (!runs("xcrun", &["metal", "--version"])).then(|| Missing {
            what: "Xcode's Metal toolchain".into(),
            fix: "install Xcode, then run `xcodebuild -downloadComponent MetalToolchain`".into(),
        }),
        _ => None,
    }
}

fn linux(runs: impl Fn(&str, &[&str]) -> bool) -> Option<Missing> {
    let mut what = Vec::new();
    if !runs("cc", &["--version"]) {
        what.push("a C compiler");
    }
    if runs("pkg-config", &["--version"]) {
        what.extend(
            LIBRARIES
                .into_iter()
                .filter(|library| !runs("pkg-config", &["--exists", library])),
        );
    } else {
        what.push("pkg-config");
    }
    if what.is_empty() {
        return None;
    }
    let install = PACKAGES
        .into_iter()
        .find(|(manager, _)| runs(manager, &["--version"]));
    Some(Missing {
        what: what.join(", "),
        fix: match install {
            Some((_, command)) => format!("run `{command}`"),
            None => format!(
                "install a C compiler, pkg-config and the development packages of {}",
                LIBRARIES.join(", ")
            ),
        },
    })
}

fn runs(program: &str, arguments: &[&str]) -> bool {
    Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_linux_without_the_libraries_gets_its_own_install_command() {
        let fedora = |program: &str, arguments: &[&str]| match program {
            "cc" | "dnf" => true,
            "pkg-config" => arguments != ["--exists", "xcb"],
            _ => false,
        };
        let found = linux(fedora).unwrap();
        assert_eq!(found.what, "xcb");
        assert!(found.fix.contains("dnf install"), "{}", found.fix);

        let bare = linux(|_, _| false).unwrap();
        assert_eq!(bare.what, "a C compiler, pkg-config");
        assert!(bare.fix.contains("fontconfig"), "{}", bare.fix);

        assert!(linux(|program, _| program != "apt-get").is_none());
    }
}
