---
name: change-component
description: Add a gpuicn component or change one under crates/ui/registry, regenerate the registry, look at it, and check that copied source still builds in an app. Use for any edit under crates/ui/registry.
---

# Changing a component

## A new one

```sh
cargo xtask new-component rating --category forms --title "Rating" \
  --description "Picks a number of stars."
```

It writes the module, its line in `crates/ui/src/lib.rs`, the entry in
`registry.toml`, a usage example, a preview and a platform note
(`docs/parity/<name>.md`). Then raise the number of components in `README.md` and
`crates/ui/README.md`: `sync-catalog.mjs` fails until both are right. Categories are the `[[categories]]` ids in `registry.toml`.

## Any change

1. Read `docs/design.md`. Look at a similar component before inventing anything.
2. Edit `crates/ui/registry/<name>/<name>.rs`. Document every public item: the
   website's API page is made from these comments.
3. Look at it in the gallery: `cargo run -p gpuicn-showcase -- --catalog`.
4. Test what a person does: `crates/ui/tests/suite/keyboard.rs` and `catalog.rs`
   have the patterns.
5. Regenerate and check:

```sh
cargo test -p gpuicn --test suite
cargo run -p gpuicn-cli --locked -- build
bun scripts/sync-catalog.mjs
git status --short registry.json site/pages/r    # commit what changed
```

If the lint says a count went down, lower that line of
`crates/ui/tests/suite/registry_lint_baseline.txt`. At zero, delete it. Never raise one.

## Does the copied source build in an app?

Only a release checks this, so do it when a file gained a dependency, an import
from another component, or tests of its own:

```sh
git clean -fdX fixtures/registry-install    # an older copy would be kept and tested
cli() { cargo run -q -p gpuicn-cli --locked -- --config fixtures/registry-install/gpuicn.toml "$@"; }
GPUICN_RELEASE="$PWD" cli --registry ../../site/pages/r init
cli add --all
cargo check --manifest-path fixtures/registry-install/Cargo.toml --bins --locked
cargo test --manifest-path fixtures/registry-install/Cargo.toml --bin registry-install-fixture --locked
git clean -fdX fixtures/registry-install
git checkout fixtures/registry-install/src/ui/mod.rs
```

On macOS add `--features gpui_platform/runtime_shaders` to the last two Cargo
commands. Git ignores what this writes into the fixture, except
the list in `mod.rs`. The last two lines remove all of it, the fixture's build and
`gpuicn.toml` included. The `registry-install`
job in `.github/workflows/verify.yml` does more: the stock shadcn CLI, byte for
byte.

## Breaking changes

Apps have their own copy of the old source. Renaming a public item, changing a
handler's shape or needing something new from another component's file breaks
them at the next `gpuicn add`. Say so in `CHANGELOG.md`, with what to write
instead, and expect a new minor version.
