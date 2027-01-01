# Tabs parity

Visual reference: shadcn/ui 4.19.0, Neutral Nova. Implementation:
`crates/ui/registry/tabs/tabs.rs`, using GPUI Kit 0.6.4.

The application passes the selected value and renders its matching panel. The tab list keeps one Tab stop; arrows and Home/End select enabled tabs. Kit tab primitives supply roles and control interaction. Nova supports filled and line variants. `Tabs::vertical` is shadcn's `orientation="vertical"`: the tabs stack, the line is on the side of the panel, and Up and Down move between them.
