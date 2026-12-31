---
name: release-gpuicn
description: Prepare a gpuicn release - version, notes, registry - and follow or repair the Release workflow. Use when asked to cut a release or when one failed.
---

# Releasing gpuicn

**Merging the version bump publishes to crates.io, and a version there can never
be replaced.** Prepare the pull request; merging it is the maintainer's.

## Prepare

```sh
python3 scripts/release-version.py bump 0.19.0
```

rewrites every place the version is written, stamps `since = "next"` in
`registry.toml` and updates `Cargo.lock`. Then:

1. Fill in `docs/releases/v0.19.0.md`, which it made, and turn `## Unreleased` in `CHANGELOG.md`
   into `## 0.19.0` (write the section if there is none). Name breaking changes first, each with what to write now.
2. Run `cargo run -p gpuicn-cli --locked -- build` and commit the registry.
3. Run every check in `AGENTS.md`, the install check in the skill
   `change-component`, and Matty (skill `try-in-matty`).

A component that was renamed or changed its shape needs a minor version. Fixes
and additions are a patch.

## After the merge

The Release workflow runs the checks again, `verify.yml` and two of Matty's tests
(`first_minutes`, `new_message`), tags, publishes both crates, builds the
downloads, deploys the website and opens a draft pin pull request in Matty. With a
`Matty-Base:` trailer it only tells Matty, and that pull request is yours to make.
Follow it:

```sh
gh api 'repos/karyalabs/gpuicn/actions/workflows/release.yml/runs?per_page=3' \
  --jq '.workflow_runs[] | "\(.id) \(.status) \(.conclusion) \(.head_sha[:8])"'
```

## When it fails

- **Before the tag:** nothing is out. Fix it in a new pull request with the same
  version.
- **After the tag:** re-run the failed jobs. Every step skips what is done.
- One download build that GitHub never gave a machine is retried once by itself, if
  nothing else failed and `main` has not moved (`retry-release.yml`).
- Never delete or move a tag, and never yank a crate to run something again.
