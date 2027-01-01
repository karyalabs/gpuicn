# Toggle Group parity

Visual reference: shadcn/ui 4.19.0, Neutral Nova. Implementation:
`crates/ui/registry/toggle_group/toggle_group.rs`, using GPUI Kit 0.6.4.

The application owns selected values and handles on_change. The group supports single or multiple selection and roving keyboard focus that skips disabled items. Kit toggle primitives supply each control. `outline`, `size` and `vertical` are shadcn's `variant`, `size` and `orientation`; joined outlines share their borders. `segmented` has no shadcn counterpart.
