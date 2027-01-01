# Agent guide

gpuicn is a set of UI components for GPUI that look like shadcn/ui and behave
like a desktop app. People use it in two ways: they depend on the `gpuicn`
crate, or they copy a component's source into their app with the `gpuicn` CLI
and own it from then on. Most rules here come from the second way.

## Set up

Rust comes from `rust-toolchain.toml` through rustup, and `bun` runs the catalog
scripts. On Debian or Ubuntu:

```sh
sudo apt-get install -y clang pkg-config libfontconfig1-dev libxcb1-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev
```

## Commands

| To | Run |
| --- | --- |
| see every component, natively | `cargo run -p gpuicn-showcase -- --catalog` |
| run one file of tests | `cargo test -p gpuicn --test suite keyboard::` |
| check the design rules | `cargo test -p gpuicn --test suite registry_lint::` |
| add a component everywhere it is named | `cargo xtask new-component <name> --category <id>` |
| rebuild the registry | `cargo run -p gpuicn-cli --locked -- build` |
| check previews, usage, API docs and platform notes | `bun scripts/sync-catalog.mjs` |

Most of what a pull request checks (the feature is for macOS and harmless
elsewhere):

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --features gpui_platform/runtime_shaders -- -D warnings
cargo test --workspace --locked --features gpui_platform/runtime_shaders
cargo run -p gpuicn-cli --locked -- build
bun scripts/sync-catalog.mjs
git diff --exit-code -- registry.json site/pages/r
python3 scripts/release-version.py check
```

It also compiles the previews for the web and builds the website
([CONTRIBUTING.md](CONTRIBUTING.md) has those commands). While you work, run
only the test file you touch.

## Map

| Path | What it is |
| --- | --- |
| `crates/ui/registry/<name>/<name>.rs` | a component's source, the one copy of it |
| `crates/ui` | the `gpuicn` crate: includes the registry by `#[path]`, plus tests and `examples/usage.rs` |
| `crates/ui/registry/theme` | tokens and the shared primitives: text, surfaces, focus, motion |
| `registry.toml` | the list of components. `registry.json`, `site/pages/r`, the website's pages and the gallery's table are generated from it |
| `crates/cli` | the `gpuicn` command |
| `site/` | previews and the gallery app, native and WASM; `web/` is the website (Astro) |
| `fixtures/registry-install` | an app that a release installs every component into |
| `release-pins.toml` | every upstream version and hash |

Karya's own chat app, [Matty](https://github.com/karyalabs/matty), uses the crate
and is built against every merge here (`canary.yml`; a newer merge cancels the
run before it).

## Invariants

- **Component source must work outside this crate.** An app gets the file and
  reaches the rest through `super::`, which in crate mode (`gpuicn eject`) is the
  published crate. So: no `pub(crate)` or `pub(super)` (use
  `#[doc(hidden)] pub`), no dependency that isn't in
  `crates/cli/templates/dependencies.toml`, and no dev-dependency in a file's own
  tests.
- **Don't make one component need something new in another's file.**
  `gpuicn add` keeps a file the app already has, so the old copy meets the new
  caller. Put shared code in a new file, or accept it as a breaking change and
  say so in the changelog.
- **Tokens, not literals.** Colors, sizes, radii, shadows and durations come from
  `UiTheme`; a component never asks for the theme's mode. The registry lint
  finds raw colors, `text_size(px(` and `ThemeMode::Dark`, not other mode checks, radii, shadows,
  spacing or durations. Its baseline only goes down. [design.md](docs/design.md)
  has the table.
- **Behavior comes from GPUI Kit**: focus, keys, dismissal, accessibility.
  Style and compose it, don't rewrite it.
- **Handlers have fixed shapes** ([design.md](docs/design.md), "Handlers").
- **Components mirror** in right-to-left layouts, except what
  [theming.md](docs/theming.md) lists. Lay rows out with `DirectionalStyled`
  (`flex_row_in`, `padding_start`) and read arrow keys through
  `Direction::logical_key`.
- **Application data stays with the app**: no fetching, routing or persistence
  ([CONTEXT.md](CONTEXT.md)).
- **Commit what is generated** (`registry.json`, `site/pages/r`) with the change
  that caused it. Never edit it by hand.
- **Stock GPUI only.** Matty patches its GPUI; nothing here may need that.
- **Upstream versions move together**, and what an app gets is exact (skill `bump-gpui-kit`).

[docs/decisions.md](docs/decisions.md) says why some of these are so.

## Gotchas

- A new test file does nothing until it is named in `crates/ui/tests/suite/main.rs`;
  `every_test_file_is_named` says so.
- `registry-install` and the WASM size check run only nightly and for a release
  (`verify.yml`). A file whose tests need something an app doesn't have passes
  every pull request and turns the nightly run red: run the check in the skill
  `change-component`.
- The minimum Rust (`rust-version`) is older than the toolchain. Pull requests
  build only the CLI with it; the component tests run on it after the merge. A newly stable library function can turn `main` red.
- Trunk uses a `wasm-opt` it finds on `PATH`. With binaryen 132 the site builds
  without an error and Chrome refuses to load it ("Invalid import kind 127"). Take
  it off `PATH`, and Trunk fetches version 123, which works.
- A press on the backdrop of a dialog or of the sidebar's sheet sends `Cancel`
  from the focused control when that is inside it, so that an open list or the
  app's own guard answers first, and from the popup when it is not
  (`dialog.rs`; not `dismiss_backdrop`, which has only the first half). Popovers,
  menus and drawers close in their own ways.
- What fades out still takes presses. An action on it must run once.
- A line height of 1.0 with truncated text cuts the tails off g, p and y.
  `tests/suite/descenders.rs` checks the components that truncate.

## Working rules

- A visible change comes with before and after pictures in light and dark
  ([design.md](docs/design.md), "Evidence").
- A new component needs evidence of native interaction and performance, then
  people trying it, before it is published ([CONTEXT.md](CONTEXT.md)).
- Notes for the changelog go under `## Unreleased` at the top of `CHANGELOG.md`.
  Add the heading when it is not there.
- **Merging a version bump to `main` publishes to crates.io**, for good. Merging,
  releasing and changing secrets need the maintainer's yes.
- Never weaken a lint, raise its baseline or skip a test to get a green check.
- This repository is public. Use made-up data in previews and pictures.

## Skills

They live in `.agents/skills/`; `.claude/skills/` links to them.

| Skill | For |
| --- | --- |
| `change-component` | adding or changing a component, and what to check |
| `try-in-matty` | building Matty against this tree |
| `bump-gpui-kit` | moving GPUI Kit, GPUI, gpui-icons or Rust |
| `release-gpuicn` | cutting a release |
