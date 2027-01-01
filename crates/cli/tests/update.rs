//! `gpuicn update` as a process: which release it moves to comes from
//! `GPUICN_RELEASE`, so nothing here needs the network.
use std::{path::Path, process::Output};

const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const RELEASES: &str = "https://raw.githubusercontent.com/karyalabs/gpuicn";

fn app() -> tempfile::TempDir {
    let app = tempfile::tempdir().unwrap();
    std::fs::write(
        app.path().join("gpuicn.toml"),
        format!(
            "version = 2\nregistry = \"{RELEASES}/v0.1.0/site/pages/r\"\noutput = \"src/ui\"\n"
        ),
    )
    .unwrap();
    app
}

fn gpuicn(app: &Path, release: &Path, args: &[&str]) -> Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_gpuicn"))
        .arg("--config")
        .arg(app.join("gpuicn.toml"))
        .args(args)
        .env("GPUICN_RELEASE", release)
        .output()
        .unwrap()
}

/// `--registry` says where this run's components come from. What is saved is
/// the release the app moved to.
#[test]
fn a_registry_override_is_not_saved_by_update() {
    let app = app();
    let registry = format!("{REPOSITORY}/site/pages/r");
    let output = gpuicn(
        app.path(),
        Path::new(REPOSITORY),
        &["--registry", &registry, "update", "--to", "0.2.0"],
    );
    assert!(output.status.success(), "{output:?}");
    let saved = std::fs::read_to_string(app.path().join("gpuicn.toml")).unwrap();
    assert!(
        saved.contains(&format!("\"{RELEASES}/v0.2.0/site/pages/r\"")),
        "{saved}"
    );
}

/// A version that does not exist stops the command before it says that it
/// writes anything.
#[test]
fn updating_to_a_missing_version_writes_and_reports_nothing() {
    let app = app();
    let before = std::fs::read_to_string(app.path().join("gpuicn.toml")).unwrap();
    let output = gpuicn(
        app.path(),
        &app.path().join("no-such-release"),
        &["update", "--to", "9.9.9"],
    );
    assert!(!output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("gpuicn v9.9.9"), "{said}");
    let after = std::fs::read_to_string(app.path().join("gpuicn.toml")).unwrap();
    assert_eq!(after, before);
}

/// On the latest release already, the components still come from the registry
/// that was asked for.
#[test]
fn a_registry_override_updates_the_components_of_an_app_on_the_latest_release() {
    let app = app();
    let version = env!("CARGO_PKG_VERSION");
    std::fs::write(
        app.path().join("gpuicn.toml"),
        format!(
            "version = 2\nregistry = \"{RELEASES}/v{version}/site/pages/r\"\noutput = \"src/ui\"\n"
        ),
    )
    .unwrap();
    std::fs::create_dir_all(app.path().join("src/ui")).unwrap();
    let button = app.path().join("src/ui/button.rs");
    std::fs::write(&button, "// old\n").unwrap();
    let registry = format!("{REPOSITORY}/site/pages/r");
    let output = gpuicn(
        app.path(),
        Path::new(REPOSITORY),
        &["--registry", &registry, "update", "--overwrite"],
    );
    assert!(output.status.success(), "{output:?}");
    assert_ne!(std::fs::read_to_string(&button).unwrap(), "// old\n");
}

/// A mistyped `--registry` stops the command before it writes the release's files.
#[test]
fn updating_from_a_missing_registry_writes_nothing() {
    let app = app();
    let before = std::fs::read_to_string(app.path().join("gpuicn.toml")).unwrap();
    let output = gpuicn(
        app.path(),
        Path::new(REPOSITORY),
        &["--registry", "no-such-registry", "update"],
    );
    assert!(!output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("no-such-registry"), "{said}");
    let after = std::fs::read_to_string(app.path().join("gpuicn.toml")).unwrap();
    assert_eq!(after, before);
    assert!(!app.path().join("assets").exists());
}

/// A CSS file named on the command line is read from where the command runs,
/// and beside gpuicn.toml when it is not there.
#[test]
fn a_theme_file_is_found_from_the_current_directory_or_beside_the_config() {
    let app = app();
    let set = ["theme", "set", "--base-color", "zinc"];
    let output = gpuicn(app.path(), Path::new(REPOSITORY), &set);
    assert!(output.status.success(), "{output:?}");
    let css = std::fs::read_to_string(app.path().join("assets/theme.css")).unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::write(elsewhere.path().join("here.css"), &css).unwrap();
    std::fs::write(app.path().join("beside.css"), &css).unwrap();
    for file in ["here.css", "beside.css"] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_gpuicn"))
            .arg("--config")
            .arg(app.path().join("gpuicn.toml"))
            .args(["theme", "import", file])
            .current_dir(elsewhere.path())
            .output()
            .unwrap();
        assert!(output.status.success(), "{file}: {output:?}");
    }
}
