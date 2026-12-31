---
name: try-in-matty
description: Build, test and look at Matty with the gpuicn of this checkout, before a release. Use after a change that Matty is waiting for, that touches a component it uses, or that alters a public item.
---

# Matty with this gpuicn

Matty is the largest app on the crate. With both repositories side by
side, and nothing uncommitted in Matty's `Cargo.toml` and `Cargo.lock` (the last
line puts them back):

```sh
cd ../matty
python3 scripts/prepare-gpui.py        # Matty patches GPUI; Cargo fails without it
p='patch.crates-io.gpuicn.path="../gpuicn/crates/ui"'
cargo check -p matty-app --all-targets --config "$p"
cargo test -p matty-app --config "$p"
cargo build -p matty --config "$p"     # then Matty's skill `run-matty` for pictures
git checkout Cargo.lock
```

- The version here must still be the one Matty pins (`gpuicn = "=X"`), or Cargo
  ignores the patch and says so in a warning. On a release branch use
  `python3 scripts/matty-consumer.py ../matty <version> --candidate`, which edits
  Matty's manifest; undo it with `git checkout Cargo.toml Cargo.lock` there.
- Two copies of GPUI in the errors ("expected `gpui::App`, found `gpui::App`")
  mean the two repositories pin different GPUI Kits. Use a Matty branch with the
  new Kit (skill `bump-gpui-kit`).
- On GitHub, the `canary` label on a pull request type-checks Matty's `master`
  against it. The same runs after every merge and opens an issue when it fails.
