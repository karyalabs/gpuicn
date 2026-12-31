//! What the built `gpuicn` does as a process.

/// `gpuicn list | head -1`: the reader goes away before the list is out.
/// That ends the command quietly, as it does `git` or `cargo`; it is not a
/// crash to report.
#[cfg(unix)]
#[test]
fn a_reader_that_goes_away_ends_the_command_quietly() {
    let temp = tempfile::tempdir().unwrap();
    let registry = concat!(env!("CARGO_MANIFEST_DIR"), "/../../site/pages/r");
    let config = temp.path().join("gpuicn.toml");
    std::fs::write(
        &config,
        format!("version = 2\nregistry = \"{registry}\"\noutput = \"src/ui\"\n"),
    )
    .unwrap();
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_gpuicn"))
        .arg("--config")
        .arg(&config)
        .arg("list")
        .stdout(writer)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(!said.contains("panicked"), "{said}");
    assert!(said.is_empty(), "{said}");
    assert_ne!(output.status.code(), Some(101), "the exit code of a panic");
}
