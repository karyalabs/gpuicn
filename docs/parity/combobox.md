# Combobox parity

Visual reference: shadcn/ui 4.19.0, Neutral Nova. Implementation:
`crates/ui/registry/combobox/combobox.rs`, using GPUI Kit 0.6.4.

A retained SelectState owns a Kit text editor and the selection. The query filters choices. Arrow keys skip disabled options, Enter commits and Escape closes and restores focus. `SelectState::multiple` turns picks into removable chips and keeps the list open; `SelectState::set_groups` lists options under headings.
