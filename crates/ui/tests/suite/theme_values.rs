//! The CLI checks theme CSS before an app loads it. Both read these samples, so a
//! value `gpuicn theme import` and `gpuicn doctor` accept is one the app can parse.

use gpuicn::{ThemeMode, UiTheme};

#[test]
fn the_cli_and_the_app_agree_on_theme_values() {
    let samples = include_str!("../../../cli/src/theme_values.txt");
    let mut checked = 0;
    for line in samples.lines() {
        let Some((expected, declaration)) = line.split_once(' ') else {
            continue;
        };
        if expected == "#" {
            continue;
        }
        let css = format!(":root {{ --radius: 0.625rem; --{declaration}; }}\n.dark {{ }}");
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            assert_eq!(
                UiTheme::from_shadcn_css(&css, mode).is_ok(),
                expected == "ok",
                "{declaration} ({mode:?})"
            );
        }
        checked += 1;
    }
    assert!(checked > 20);
}
