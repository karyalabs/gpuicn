# Agent guide

Open-code UI components for GPUI. Matty and Bonsai use it.
`CONTRIBUTING.md` has the layout, the steps to add a component and how a
release works; `CONTEXT.md` has the terms.

## Commands

The toolchain is pinned in `rust-toolchain.toml`. Linux needs the packages
in `karyalabs/.github` `actions/gpui-deps`.

| To | Run |
| --- | --- |
| format check | `cargo fmt --all -- --check` |
| lint | `cargo clippy --workspace --all-targets --locked --features gpui_platform/runtime_shaders -- -D warnings` |
| test | `cargo test --workspace --locked --features gpui_platform/runtime_shaders` |
| design rules only | `cargo test -p gpuicn --test suite registry_lint::` |
| regenerate the registry | `cargo run -p gpuicn-cli --locked -- build` |
| sync and check previews, usage and docs (writes files) | `bun scripts/sync-catalog.mjs` |
| scaffold a component | `cargo xtask new-component <name> --category <id>` |
| website (needs the WASM preview, see `CONTRIBUTING.md`) | `cd web && bun install --frozen-lockfile && bun run build && bun run lint` |

## Rules

- A change under `crates/ui/registry/` changes `registry.json` and
  `site/pages/r`. Regenerate and commit both.
- Applications own their data, routing and persistence; components take them
  from the caller.
- A version bump on `main` is a release. Do not bump one in a feature pull
  request.
- A visible change needs before and after screenshots, light and dark, on
  the pull request (`scripts/screenshots.mjs`, see `CONTRIBUTING.md`).
