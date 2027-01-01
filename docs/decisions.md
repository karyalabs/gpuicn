# Decisions that look wrong

Choices in gpuicn that a careful reader would want to undo, and why they are so.
Add one when you make or find one: what it is, why it looks wrong, why it is
right, what keeps it so.

## The crate includes files from outside `src/`

`crates/ui/src/lib.rs` names every component by `#[path]` in
`crates/ui/registry/`. A normal `src/` tree would be simpler. But that folder is
also what `gpuicn add` and `shadcn add` copy, one folder per component, and there
must be one copy of the source. The release compares what was installed with
these files, byte for byte.

## `#[doc(hidden)] pub`, never `pub(crate)`

It puts helpers in the public API that no one should call. A copied component
reaches the theme and other components through `super::`, and in crate mode one of
those can be the published crate. `pub(crate)` compiles here and fails there. The
registry lint and a step in CI refuse it.

## Generated files are committed

`registry.json` and `site/pages/r` change with every edit to a component and make
its diff longer. The CLI and the shadcn CLI read them from a release's tag as
plain files, so they have to be in the tree. CI rebuilds them and fails when they
differ.

## Apps get GPUI and GPUI Kit at an exact version

A library should accept a range. GPUI's types cross the boundary between this
crate, GPUI Kit and the app, and two versions of GPUI in one build give two
different `App` types. An exact version turns that into one clear message from
Cargo.

GPUI Kit asks for its own crates with a range, so an exact `gpui-kit` alone still
lets `gpui-base` and `gpui-component` move to a version nobody tried here. They are
pinned beside it although no code names them.

## Kit's styled widgets are mostly not used

GPUI Kit has styled buttons, menus and dialogs, and wrapping them would save most
of this code. gpuicn takes behavior from `gpui_kit::base` (focus, keys,
dismissal, roles) and draws by itself, because the source is meant to be read and
changed in an app. A wrapper leaves nothing to change. The exceptions are
large pieces with little look of their own: Markdown text, the carousel, the
message scroller, the diff view, and the native text menu and title bar.

## Handlers get a reference to a `bool`

`on_change` takes `&bool` where `bool` is shorter and as cheap. It is the shape
`cx.listener` returns, so a view can pass one straight in, and every handler can be
guessed from any other. The registry lint checks it.

## The minimum Rust isn't tested on pull requests

CI runs the tests with the pinned toolchain. On `rust-version` a pull request
builds only the CLI, and the tests run after the merge.
That lets a pull request merge and turn `main` red. It happens rarely, takes
minutes to fix forward, and would hold up every pull request
([ci.md](ci.md)). Every release runs it first.
