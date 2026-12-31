---
name: bump-gpui-kit
description: Move gpuicn to a new GPUI Kit, GPUI, gpui-icons or Rust version, in every place a pin is written, and get it past the release check against Matty. Use for any upstream version change.
---

# Moving an upstream pin

GPUI Kit, GPUI and gpui-icons share types, so they move together and are pinned
exactly (`=X`). Order: gpui-icons is released first, then gpuicn, then Matty.

## Where a pin is written

| | Files |
| --- | --- |
| GPUI Kit, GPUI, gpui-icons | `Cargo.toml`, `Cargo.lock`, `release-pins.toml` (version and commit), `crates/cli/templates/dependencies.toml`, `fixtures/registry-install/Cargo.toml` and its `Cargo.lock` |
| the same, in words | the tables and the `gpui-kit` line in `README.md` and `crates/ui/README.md`, `docs/registry.md`, `web/src/pages/introduction.astro` |
| Rust | `rust-toolchain.toml` and `release-pins.toml`; the minimum is `rust-version` in `Cargo.toml` and the fixture, the compatibility tables and `CONTRIBUTING.md` |

The CLI's tests compare the template, the fixture and the pins. Nothing compares
the prose. Find what is left with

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
