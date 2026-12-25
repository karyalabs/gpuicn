# Scroll Area parity

Visual reference: shadcn/ui 4.19.0, Neutral Nova. Implementation:
`crates/ui/registry/scroll_area/scroll_area.rs`, using GPUI Kit 0.6.4.

ScrollArea uses a native GPUI scroll viewport and a Kit scrollbar. It supports horizontal or vertical scrolling, wheel input, scrollbar dragging and keyboard arrows, Page Up/Down, Home and End. Content layout and viewport dimensions belong to the caller.

`RowsInView` is for long lists inside a scroll viewport that also holds other
content, such as the groups of a sidebar; a list with its own viewport is a
`VirtualList`. It takes the height of all its rows and builds those in view
and three more each way, the first and the last, the row that has or last had
keyboard focus with its neighbors, and the rows named by `keep`. Rows are of
one height, rounded to whole device pixels. While assistive technology reads
the window every row is built, so a screen reader can list them all, at the
cost of a long list's speed.
