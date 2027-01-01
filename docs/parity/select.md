# Select parity

Visual reference: shadcn/ui 4.19.0, Neutral Nova. Implementation:
`crates/ui/registry/select/select.rs`, using GPUI Kit 0.6.4.

Select takes retained SelectState with stable option values and labels. It opens a single-choice list, skips disabled options during keyboard navigation and commits on Enter. Escape closes and returns focus. The chosen option has a check mark. Searchable and free-text presentations use the same state through Combobox and Autocomplete.
The `invalid` builder applies the destructive border directly or through
`Field::from_control`. The pinned Base Select has no accessibility-description
seam, so the control's accessible name also says “invalid value”; searchable
presentations expose the same state on their text editor.

`SelectState::set_items` replaces the items while open, for results fetched
as the person types, keeping the query, the value and the highlight when it
is still shown. `set_loading` shows a "Loading…" status row, and the trigger
keeps the picked item's label after the items change.

`SelectState::set_groups` lists options under headings, as SelectGroup and
SelectLabel do. In a searchable presentation a heading hides while the query
leaves its group empty. An option can't be drawn with an icon or a second line.

Typing at a plain select opens the list and goes to the next enabled option
whose label starts with what was typed; the same letter again goes on to the
next one. A browser's closed select changes its value at once; here Enter
commits, so a slip changes nothing.
