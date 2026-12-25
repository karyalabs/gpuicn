# Checkbox parity

Visual reference: shadcn/ui 4.19.0, Neutral Nova. Implementation:
`crates/ui/registry/checkbox/checkbox.rs`, using GPUI Kit 0.6.4.

The application passes checked state and handles on_change. Kit supplies the checkbox primitive; gpuicn adds the Nova indicator, focus border and disabled styling.
