//! Source lint for the component registry.
//!
//! Every file under `crates/ui/registry` is open code that applications copy,
//! so the rules that keep the catalog visually consistent are checked here
//! rather than remembered. Each rule names the shared primitive that replaces
//! the pattern it bans. `registry_lint_baseline.txt` lists the violations that
//! existed when a rule was added; a file may only move toward zero. Run with
//! `REGISTRY_LINT_WRITE_BASELINE=1` to rewrite the baseline after adding a rule.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

struct Rule {
    name: &'static str,
    /// Counted per line.
    needles_per_line: &'static [&'static str],
    /// Lines containing any of these are not counted (color alpha is not element opacity).
    skip_lines_with: &'static [&'static str],
    /// `(opener, follower, lines)`: counts an `opener` line followed by a
    /// `follower` line within `lines`, for builder chains such as `img(..).rounded(..)`.
    needles_within: Option<(&'static str, &'static str, usize)>,
    /// Files exempt from the rule, by `module/file.rs`.
    allow: &'static [&'static str],
    fix: &'static str,
}

const PRIMITIVES: &str = "theme/primitives.rs";

const RULES: &[Rule] = &[
    Rule {
        name: "raw-color",
        needles_per_line: &[
            "hsla(",
            "rgb(0x",
            "rgba(0x",
            "::white()",
            "::black()",
            " white()",
            " black()",
        ],
        skip_lines_with: &[],
        needles_within: None,
        allow: &["theme/theme.rs", "lightbox/lightbox.rs"],
        fix: "read colors from `UiTheme`; add a semantic token when none fits",
    },
    Rule {
        name: "raw-text-size",
        needles_per_line: &[
            "text_size(px(",
            "* text_scale)",
            "* theme.text_scale)",
            "* t.text_scale)",
        ],
        skip_lines_with: &[],
        needles_within: None,
        allow: &["theme/theme.rs"],
        fix: "use `text::xs/sm/base/lg` from the primitives or `theme.text(..)`",
    },
    Rule {
        name: "disabled-literal",
        needles_per_line: &["opacity(0.5)", "opacity(0.50)"],
        skip_lines_with: &["colors."],
        needles_within: None,
        allow: &["theme/theme.rs", PRIMITIVES],
        fix: "apply `disabled::style(..)` or `disabled::dim(..)` from the primitives",
    },
    Rule {
        name: "mode-branch",
        needles_per_line: &["ThemeMode::Dark"],
        skip_lines_with: &[],
        needles_within: None,
        allow: &["theme/theme.rs", PRIMITIVES],
        fix: "use the derived control tokens (`colors.control_*`) computed once in theme.rs",
    },
    Rule {
        name: "popover-surface",
        needles_per_line: &[
            ".bg(t.colors.popover)",
            ".bg(theme.colors.popover)",
            ".bg(colors.popover)",
        ],
        skip_lines_with: &[],
        needles_within: None,
        allow: &[PRIMITIVES],
        fix: "use `surface::popover(..)` or `surface::modal(..)` from the primitives",
    },
    Rule {
        name: "image-clip",
        needles_per_line: &[],
        skip_lines_with: &[],
        needles_within: Some(("img(", ".rounded", 6)),
        // Markdown pictures size their frame from the picture, so they round
        // themselves inside a plain frame.
        allow: &[PRIMITIVES, "markdown/markdown.rs"],
        fix: "use `clipped_image(..)` from the primitives; GPUI clips to rectangles",
    },
    Rule {
        name: "image-animation",
        needles_per_line: &[" img(", "(img(", "\timg("],
        skip_lines_with: &["//"],
        needles_within: None,
        allow: &[PRIMITIVES],
        fix: "use `image(..)` from the primitives; a bare `img` has no id, so GIFs stay on frame one",
    },
    Rule {
        name: "hover-state",
        needles_per_line: &["\"hovered\""],
        skip_lines_with: &[],
        needles_within: None,
        allow: &[],
        fix: "style hover with `.hover(..)`; reserve space for revealed actions instead of re-rendering",
    },
    Rule {
        name: "key-glyph",
        needles_per_line: &["⌘", "⇧", "⌥", "⌃"],
        skip_lines_with: &[],
        needles_within: None,
        allow: &["kbd/kbd.rs"],
        fix: "draw key symbols through `kbd::key_label`; the bundled fonts have no glyphs for them",
    },
    Rule {
        name: "crate-private",
        needles_per_line: &["pub(crate)", "pub(super)"],
        skip_lines_with: &[],
        needles_within: None,
        allow: &[],
        fix: "ejected files reach the crate through `super::`; use `#[doc(hidden)] pub`",
    },
    Rule {
        name: "manual-focus-style",
        needles_per_line: &[".when(focused"],
        skip_lines_with: &[],
        needles_within: None,
        allow: &[PRIMITIVES],
        fix: "use `focus::ring` through `focus_visible`, not a border swap on `is_focused`",
    },
];

fn registry_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("registry")
}

fn registry_files() -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    for module in fs::read_dir(registry_dir()).expect("registry directory") {
        let module = module.unwrap().path();
        if !module.is_dir() {
            continue;
        }
        for file in fs::read_dir(&module).unwrap() {
            let file = file.unwrap().path();
            if file.extension().is_some_and(|ext| ext == "rs") {
                let key = format!(
                    "{}/{}",
                    module.file_name().unwrap().to_string_lossy(),
                    file.file_name().unwrap().to_string_lossy()
                );
                files.insert(key, fs::read_to_string(&file).unwrap());
            }
        }
    }
    files
}

/// `source` with each `#[cfg(test)]` item blanked, so line numbers still hold;
/// tests may use literals freely.
fn non_test(source: &str) -> String {
    let mut code = String::with_capacity(source.len());
    let mut lines = source.lines();
    while let Some(line) = lines.next() {
        if line.trim_start() != "#[cfg(test)]" {
            code.push_str(line);
            code.push('\n');
            continue;
        }
        code.push('\n');
        // rustfmt closes an item at the indentation it starts at.
        let close = line.replace("#[cfg(test)]", "}");
        for (index, line) in lines.by_ref().enumerate() {
            code.push('\n');
            if line == close || (index == 0 && line.ends_with(';')) {
                break;
            }
        }
    }
    code
}

#[test]
fn code_after_a_test_item_is_still_checked() {
    let source = "a\n#[cfg(test)]\nuse x;\nb\n    #[cfg(test)]\n    fn t() {\n        if c {\n        }\n    }\nd\n";
    assert_eq!(non_test(source), "a\n\n\nb\n\n\n\n\n\nd\n");
}

fn count(rule: &Rule, source: &str) -> usize {
    let source = &non_test(source);
    if let Some((opener, follower, within)) = rule.needles_within {
        let lines: Vec<&str> = source.lines().collect();
        return lines
            .iter()
            .enumerate()
            .filter(|(index, line)| {
                line.contains(opener)
                    && lines[*index..(*index + within).min(lines.len())]
                        .iter()
                        .any(|next| next.contains(follower))
            })
            .count();
    }
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .filter(|line| !rule.skip_lines_with.iter().any(|n| line.contains(n)))
        .map(|line| {
            rule.needles_per_line
                .iter()
                .filter(|n| line.contains(*n))
                .count()
        })
        .sum()
}

fn baseline_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/suite/registry_lint_baseline.txt")
}

fn baseline() -> BTreeMap<(String, String), usize> {
    let text = fs::read_to_string(baseline_path()).unwrap_or_default();
    text.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let mut parts = line.split_whitespace();
            let rule = parts.next().unwrap().to_owned();
            let file = parts.next().unwrap().to_owned();
            let count: usize = parts.next().unwrap().parse().unwrap();
            ((rule, file), count)
        })
        .collect()
}

/// A component counts as tested when its own file has a test module or an
/// integration test under `tests/suite/` names its module.
fn untested_files(files: &BTreeMap<String, String>) -> Vec<String> {
    let tests_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/suite");
    let integration: String = fs::read_dir(&tests_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        // `main.rs` names every file here, `mod theme;` among them.
        .filter(|path| !path.ends_with("main.rs"))
        .filter_map(|path| fs::read_to_string(path).ok())
        .collect();
    files
        .iter()
        .filter(|(file, source)| {
            let module = file.split('/').next().unwrap();
            !source.contains("#[cfg(test)]") && !names_module(&integration, module)
        })
        .map(|(file, _)| file.clone())
        .collect()
}

/// Whether `text` uses `module::` or `module;` as a path segment, as in
/// `gpuicn::module::Item` or the `module::{..}` entries of a `use` list.
fn names_module(text: &str, module: &str) -> bool {
    text.match_indices(module).any(|(start, _)| {
        let before = text[..start].chars().next_back();
        let after = &text[start + module.len()..];
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
            && (after.starts_with("::") || after.starts_with(';'))
    })
}

#[test]
fn registry_source_follows_the_design_rules() {
    let files = registry_files();
    assert!(
        files.len() > 50,
        "expected the component registry, found {}",
        files.len()
    );
    if std::env::var_os("REGISTRY_LINT_WRITE_BASELINE").is_some() {
        let mut lines =
            vec!["# rule file count. Counts may only go down; delete a line at zero.".to_owned()];
        for rule in RULES {
            for (file, source) in &files {
                if rule.allow.contains(&file.as_str()) {
                    continue;
                }
                let found = count(rule, source);
                if found > 0 {
                    lines.push(format!("{} {file} {found}", rule.name));
                }
            }
        }
        for file in untested_files(&files) {
            lines.push(format!("untested {file} 1"));
        }
        fs::write(baseline_path(), lines.join("\n") + "\n").unwrap();
        return;
    }
    let baseline = baseline();
    let mut failures = Vec::new();
    let mut improvements = Vec::new();
    for rule in RULES {
        for (file, source) in &files {
            if rule.allow.contains(&file.as_str()) {
                continue;
            }
            let found = count(rule, source);
            let allowed = baseline
                .get(&(rule.name.to_owned(), file.clone()))
                .copied()
                .unwrap_or(0);
            if found > allowed {
                failures.push(format!(
                    "{file}: {found} `{}` violation(s) (baseline {allowed}). Fix: {}",
                    rule.name, rule.fix
                ));
            } else if found < allowed {
                improvements.push(format!("{} {file} {found}", rule.name));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "registry lint failed:\n  {}",
        failures.join("\n  ")
    );
    assert!(
        improvements.is_empty(),
        "registry lint baseline is stale; lower these lines in tests/suite/registry_lint_baseline.txt:\n  {}",
        improvements.join("\n  ")
    );
}

/// The components `file` names through `super::`, as in `super::button::Button`
/// or `super::super::button::Button` from a test module.
fn named_siblings<'a>(source: &str, modules: &[&'a str]) -> Vec<&'a str> {
    let code: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(|line| [line, "\n"])
        .collect();
    modules
        .iter()
        .copied()
        .filter(|module| {
            code.match_indices(&format!("super::{module}"))
                .any(|(at, found)| {
                    let after = &code[at + found.len()..];
                    after.starts_with("::") || after.starts_with(';')
                })
                || code.match_indices("super::{").any(|(at, _)| {
                    let list = &code[at..at + code[at..].find(';').unwrap_or(0)];
                    names_module(list, module)
                })
        })
        .collect()
}

#[test]
fn named_siblings_finds_every_way_to_name_one() {
    let modules = ["button", "menu", "input", "theme", "dialog"];
    let source = "use super::{\n    input::Input,\n    theme::UiTheme,\n};\n\
                  /// See super::dialog::Dialog\n\
                  super::super::button::Button::new(\"a\");\nuse super::menubar::Menubar;\n";
    assert_eq!(
        named_siblings(source, &modules),
        ["button", "input", "theme"]
    );
}

/// `gpuicn add` installs a component with the ones `registry.toml` says it
/// needs. Its tests come along, so what they name has to be there too.
#[test]
fn a_component_names_only_what_is_installed_with_it() {
    fn needs<'a>(name: &'a str, list: &'a toml::Table, found: &mut BTreeSet<&'a str>) {
        if found.insert(name) {
            let needed = list[name].get("dependencies");
            for other in needed.and_then(toml::Value::as_array).into_iter().flatten() {
                needs(other.as_str().unwrap(), list, found);
            }
        }
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../registry.toml");
    let registry: toml::Table = fs::read_to_string(path).unwrap().parse().unwrap();
    let list = registry["components"].as_table().unwrap();
    let modules: Vec<&str> = list.keys().map(String::as_str).collect();
    let mut missing = Vec::new();
    for (file, source) in &registry_files() {
        let component = file.split('/').next().unwrap();
        let mut installed = BTreeSet::from(["theme"]);
        needs(component, list, &mut installed);
        for named in named_siblings(source, &modules) {
            if !installed.contains(named) {
                missing.push(format!("{file} names {named}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "an app that adds one of these alone can't build it or its tests. Add the dependency \
         to registry.toml, or move the test to tests/suite:\n  {}",
        missing.join("\n  ")
    );
}

#[test]
fn every_component_file_is_named_in_a_test() {
    let files = registry_files();
    let untested = untested_files(&files);
    let allowed: Vec<_> = baseline()
        .into_keys()
        .filter(|(rule, _)| rule == "untested")
        .map(|(_, file)| file)
        .collect();
    let new: Vec<_> = untested.iter().filter(|f| !allowed.contains(f)).collect();
    assert!(new.is_empty(), "components without any test: {new:?}");
    let fixed: Vec<_> = allowed.iter().filter(|f| !untested.contains(f)).collect();
    assert!(
        fixed.is_empty(),
        "remove these `untested` baseline lines: {fixed:?}"
    );
}

/// Splits `text` (the inside of a parenthesised list) at top-level commas.
fn top_level_args(text: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    for ch in text.chars() {
        match ch {
            '(' | '<' | '[' => depth += 1,
            ')' | '>' | ']' => depth -= 1,
            ',' if depth == 0 => {
                args.push(current.trim().to_string());
                current.clear();
                continue;
            }
            _ => {}
        }
        current.push(ch);
    }
    if !current.trim().is_empty() {
        args.push(current.trim().to_string());
    }
    args
}

/// The one-value handler signatures in `source` that take the value by value,
/// or pass a click event beside a `bool`.
fn by_value_handlers(source: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut rest = source;
    while let Some(start) = rest.find("Fn(") {
        let after = &rest[start + 3..];
        let mut depth = 1;
        let end = after
            .char_indices()
            .find(|(_, ch)| {
                match ch {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                depth == 0
            })
            .map(|(index, _)| index)
            .unwrap_or(after.len());
        let args = top_level_args(&after[..end]);
        let returns = after[end..]
            .get(1..)
            .is_some_and(|tail| tail.trim_start().starts_with("->"));
        rest = &after[end..];
        let ends_with_window = args.len() >= 2
            && args[args.len() - 2] == "&mut Window"
            && args[args.len() - 1].ends_with("App");
        if returns || !ends_with_window {
            continue;
        }
        let values = &args[..args.len() - 2];
        let by_value = values.len() == 1 && !values[0].starts_with('&');
        let event_beside_value = values.len() == 2 && values[1] == "&ClickEvent";
        if by_value || event_beside_value {
            wrong.push(format!("Fn({})", args.join(", ")));
        }
    }
    wrong
}

#[test]
fn by_value_handler_scan_finds_the_old_shapes() {
    let source = "type A = Rc<dyn Fn(bool, &ClickEvent, &mut Window, &mut App)>;
        type B = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;
        type C = Rc<dyn Fn(Vec<SharedString>, &mut Window, &mut App)>;
        type D = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
        type E = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;
        type F = Rc<dyn Fn(usize, usize, &mut Window, &mut App)>;
        type G = Box<dyn FnMut(usize, &mut Window, &mut App) -> AnyElement>;
        type H = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;";
    assert_eq!(
        by_value_handlers(source),
        [
            "Fn(bool, &ClickEvent, &mut Window, &mut App)",
            "Fn(SharedString, &mut Window, &mut App)",
            "Fn(Vec<SharedString>, &mut Window, &mut App)",
        ]
    );
}

/// Every one-value event handler is `Fn(&T, &mut Window, &mut App)`: the value
/// by reference, whether or not it is `Copy`, and no click event beside it.
/// That is the shape `cx.listener` returns, so a view can pass
/// `cx.listener(|this, value: &T, window, cx| ..)` to any component.
#[test]
fn one_value_handlers_take_the_value_by_reference() {
    let wrong: Vec<String> = registry_files()
        .into_iter()
        .flat_map(|(file, source)| {
            by_value_handlers(&non_test(&source))
                .into_iter()
                .map(move |handler| format!("{file}: {handler}"))
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "one-value handlers take `&T` (see docs/design.md, Handlers):\n  {}",
        wrong.join("\n  ")
    );
}

/// Line boxes shorter than their glyphs, which `truncate()` and
/// `overflow_hidden()` clip: `relative(x)` under `text::INK`, or a
/// `line_height(…text(b))` beside a `text_size(…text(a))` with `b < 1.3a`.
fn tight_line_heights(source: &str) -> Vec<String> {
    const INK: f32 = 1.3;
    let source = non_test(source);
    let lines: Vec<&str> = source.lines().collect();
    let number_in = |line: &str, call: &str| -> Option<f32> {
        let start = line.find(call)? + call.len();
        let rest = &line[start..];
        let end = rest.find(')')?;
        rest[..end].trim().trim_end_matches('.').parse().ok()
    };
    let mut found = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.trim_start().starts_with("//")
            || !line.contains("line_height(")
            || line.contains("text::line_height(")
        {
            continue;
        }
        if let Some(ratio) = number_in(line, "relative(")
            && ratio < INK
        {
            found.push(format!("line {}: {}", index + 1, line.trim()));
            continue;
        }
        let Some(line_height) = number_in(line, ".text(") else {
            continue;
        };
        let near = lines[index.saturating_sub(3)..(index + 4).min(lines.len())].iter();
        // A 1px run is invisible copy text (the message copy markers).
        if let Some(size) = near
            .filter(|near| near.contains("text_size("))
            .find_map(|near| number_in(near, ".text("))
            && size > 1.
            && line_height < size * INK
        {
            found.push(format!("line {}: {}", index + 1, line.trim()));
        }
    }
    found
}

#[test]
fn tight_line_height_scan_finds_the_old_shapes() {
    let old = "div()\n    .text_size(theme.text(12.))\n    .line_height(relative(1.))\n\
               .text_size(t.text(10.))\n.line_height(t.text(10.))\n\
               .text_size(t.text(14.))\n.line_height(t.text(20.))\n.line_height(relative(1.45))";
    assert_eq!(
        tight_line_heights(old).len(),
        2,
        "{:?}",
        tight_line_heights(old)
    );
}

/// GPUI Kit's base `Button`, `Toggle` and `Tab` set `line_height(relative(1.))`,
/// a box the size of the font, so a truncated label inside one loses the
/// bottoms of g, p and y. Every component that builds on one sets its text's
/// line height again, and no component sets a line box under the glyphs.
#[test]
fn line_boxes_fit_their_glyphs() {
    const BASE_CONTROLS: &[&str] = &[
        "BaseButton::new",
        "BaseToggle::new",
        "base::Button::new",
        "base::Toggle::new",
        "base::Tab::new",
    ];
    const SETS_LINE_HEIGHT: &[&str] = &["line_height(", "text::control(", "control::toggle("];
    // Color swatches carry no text; a popover's custom trigger is styled by
    // the caller, and its default goes through `style_button`; a select's options
    // don't clip their labels.
    const ALLOW: &[&str] = &[
        "color_picker/color_picker.rs",
        "popover/popover.rs",
        "select/select.rs",
    ];
    let mut failures = Vec::new();
    for (file, source) in registry_files() {
        let code = non_test(&source);
        let imports_base_button = code.match_indices("gpui_kit::base::{").any(|(start, _)| {
            let list = &code[start..];
            let list = &list[..list.find('}').unwrap_or(list.len())];
            list.split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|name| name == "Button")
        });
        let base_control = BASE_CONTROLS.iter().any(|n| code.contains(n))
            || (imports_base_button && code.contains("Button::new("));
        if base_control
            && !ALLOW.contains(&file.as_str())
            && !SETS_LINE_HEIGHT.iter().any(|n| code.contains(n))
        {
            failures.push(format!(
                "{file}: builds on a GPUI Kit base control without setting a line height; \
                 use `text::control(..)` or `text::line_height(..)`"
            ));
        }
        for line in tight_line_heights(&source) {
            failures.push(format!(
                "{file} {line}: the line box is shorter than the glyphs (1.3em); \
                 use `text::line_height(..)`"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
