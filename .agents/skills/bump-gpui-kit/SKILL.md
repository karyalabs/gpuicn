---
name: bump-gpui-kit
description: Move gpuicn to a new GPUI Kit, GPUI, gpui-icons or Rust version, in every place a pin is written, and get it past the release check against Matty. Use for any upstream version change.
---

# Moving an upstream pin

GPUI Kit, GPUI and gpui-icons share types, so they move together. What an app gets
pins all three exactly (`=X`), and with the Kit its crates `gpui-base` and
`gpui-component`, which it asks for with a range; this workspace has a range for gpui-icons only. Order: gpui-icons is released first, then gpuicn, then Matty.

## Where a pin is written

| | Files |
| --- | --- |
| GPUI Kit, GPUI, gpui-icons | `Cargo.toml`, `Cargo.lock`, `release-pins.toml` (version and commit), `crates/cli/templates/dependencies.toml`, `fixtures/registry-install/Cargo.toml` and its `Cargo.lock` |
| the same, in words | the table and the sentence under it in `README.md`, the table and the `gpui-kit` line in `crates/ui/README.md`, `docs/registry.md`, `web/src/pages/introduction.astro` |
| Lucide, with gpui-icons | `release-pins.toml`, the icon count in `scripts/sync-catalog.mjs`, `web/src/pages/icons.astro` |
| the web's nightly | `release-pins.toml` (`[wasm]`), `ci.yml`, `verify.yml`, `cloudflare.yml`, `CONTRIBUTING.md` |
| Rust | `rust-toolchain.toml` and `release-pins.toml`; the minimum is `rust-version` in `Cargo.toml` and the fixture, `toolchain` of `new-apps` in `verify.yml` (only a release runs it), and the prose: `git grep -n -F 1.100` |

The CLI's tests compare the template, the fixture, `docs/registry.md` and the
pins. CI compares `rust-toolchain.toml` with `release-pins.toml`, and
`sync-catalog.mjs` the icon count. Nothing compares the prose, the workflows or the
website. Find what is left by the old version, here the Kit's:

```sh
git grep -n -F '1.1.0' -- ':!CHANGELOG.md' ':!docs/releases' ':!*.lock'
```

## Then

1. Read the Kit's changelog for renamed items and changed defaults. Run every
   check in `AGENTS.md`.
2. Compare pictures of the whole catalog (`CONTRIBUTING.md`,
   `scripts/screenshots.mjs`). A Kit change shows up as moved pixels more often
   than as a failed test.
3. Run the install check in the skill `change-component`.

## The release would fail against Matty

Before it publishes, a release tests Matty's `master` with the new gpuicn. After
a Kit bump that can't pass: Matty still pins the old Kit.

1. Push a Matty branch with the new Kit and its patches, and the old gpuicn left
   in its lock file (Matty's skill `bump-ui-stack`).
2. End the message of the gpuicn commit that is merged with
   `Matty-Base: <that commit's full sha>`. The release then tests against it
   ([ci.md](../../../docs/ci.md)).
