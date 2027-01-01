//! One test program for the whole crate: each one links GPUI again, and macOS
//! takes about a second to check a new program before it starts.

mod base_colors;
mod catalog;
mod chat;
mod descenders;
mod direction;
mod field_composition;
mod keyboard;
mod kit;
mod kit_theme_sync;
mod loop_indicators;
mod message_hover;
mod observable;
mod registry_lint;
mod select_readiness;
mod sidebar;
mod theme;
mod theme_values;

/// Cargo builds only the files named above and says nothing about another, so
/// its tests would never run.
#[test]
fn every_test_file_is_named() {
    let named = include_str!("main.rs");
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/suite")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy();
        if (path.is_dir() || path.extension().is_some_and(|end| end == "rs")) && name != "main" {
            assert!(
                named.contains(&format!("\nmod {name};")),
                "{name} is not named in main.rs, so its tests never run"
            );
        }
    }
}
