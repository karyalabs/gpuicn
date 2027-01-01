//! Nova selection controls with Kit editor state, semantics and popup positioning.
use super::{
    field::FieldControl,
    input::{Input, InputEvent, InputState},
    tag::Tag,
    theme::{UiText, UiTheme, apply_style, locale},
};
use gpui_icons::{LucideIcon, lucide};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::base::{
    Button, ElementExt as _, Placement, Positioner, Select as BaseSelect,
    actions::{SelectDown, SelectUp},
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle,
    Focusable, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    RenderOnce, Role, ScrollStrategy, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Subscription, Task, UniformListScrollHandle, Window, div,
    prelude::FluentBuilder as _, uniform_list,
};
use std::{collections::BTreeMap, time::Duration};

/// How long a typed label prefix waits for its next key.
const TYPE_AHEAD_PAUSE: Duration = Duration::from_millis(700);

#[derive(Clone)]
/// One selectable value and its visible label.
pub struct SelectItem {
    /// The stable value emitted when selected.
    pub value: SharedString,
    /// The visible option label.
    pub label: SharedString,
    /// Whether this option is excluded from selection.
    pub disabled: bool,
}
impl SelectItem {
    /// Creates an enabled option from its stable value and visible label.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            disabled: false,
        }
    }
    /// Disables interaction and applies the disabled appearance.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}
#[derive(Clone, Debug)]
/// Notifications emitted when a selector commits a value.
pub enum SelectEvent {
    /// The newly committed value, or `None` after clearing the selection.
    ///
    /// In a multiple selection it is the value just picked or removed, or
    /// `None` after clearing them all; read the picks with
    /// `SelectState::values`.
    Change(Option<SharedString>),
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[doc(hidden)]
pub enum Mode {
    Select,
    Combobox,
    Autocomplete,
}
type VisibleCache = (SharedString, Vec<usize>);

/// A line of the open list.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Row {
    /// The heading of the group at this index.
    Heading(usize),
    /// The option at this index.
    Item(usize),
}

/// Own the state and subscribe to `SelectEvent::Change` for committed values.
pub struct SelectState {
    items: Vec<SelectItem>,
    /// Each group's first option and heading, in list order.
    groups: Vec<(usize, SharedString)>,
    value: Option<SharedString>,
    input: Entity<InputState>,
    focus: FocusHandle,
    bounds: gpui_kit::Bounds<gpui_kit::Pixels>,
    open: bool,
    highlighted: Option<usize>,
    scroll: UniformListScrollHandle,
    visible_cache: std::cell::RefCell<Option<VisibleCache>>,
    mode: Mode,
    presented: bool,
    editor_ready: bool,
    disabled: bool,
    invalid: bool,
    loading: bool,
    /// The committed value's label, read on every draw and kept while
    /// `set_items` lists other options.
    value_label: Option<SharedString>,
    multiple: bool,
    /// A multiple selection's picks with their labels, in pick order.
    chosen: Vec<SelectItem>,
    /// The label prefix typed at a plain select, until a pause ends it.
    typed: Option<(String, Task<()>)>,
    label: SharedString,
    placeholder: SharedString,
    style: StyleRefinement,
    _subscriptions: [Subscription; 2],
}
impl SelectState {
    /// Creates selector state and its Kit editor in the current window.
    pub fn new(
        items: impl IntoIterator<Item = SelectItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let focus = cx.focus_handle();
        let subscriptions = [
            // Tab out of a plain select closes its list.
            cx.on_blur(&focus, window, |this, window, cx| {
                this.set_open(false, window, cx)
            }),
            cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
                InputEvent::Change if !this.disabled => {
                    this.open = true;
                    let visible = this.visible(cx);
                    this.highlighted = visible.into_iter().find(|&i| !this.items[i].disabled);
                    cx.notify();
                }
                InputEvent::Blur => this.set_open(false, window, cx),
                _ => {}
            }),
        ];
        Self {
            items: items.into_iter().collect(),
            groups: Vec::new(),
            value: None,
            input,
            focus,
            bounds: Default::default(),
            open: false,
            highlighted: None,
            scroll: UniformListScrollHandle::new(),
            visible_cache: std::cell::RefCell::new(None),
            mode: Mode::Select,
            presented: false,
            editor_ready: false,
            disabled: false,
            invalid: false,
            loading: false,
            value_label: None,
            multiple: false,
            chosen: Vec::new(),
            typed: None,
            label: "Selection".into(),
            placeholder: "Select…".into(),
            style: Default::default(),
            _subscriptions: subscriptions,
        }
    }
    /// Lets the reader pick any number of options. Picks show as removable
    /// chips, a pick keeps the list open, and Backspace in an empty search
    /// removes the last pick. Read them with `values`; each pick and
    /// removal emits `SelectEvent::Change`.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }
    /// Returns a multiple selection's values, in the order they were picked.
    pub fn values(&self) -> Vec<SharedString> {
        self.chosen.iter().map(|item| item.value.clone()).collect()
    }
    /// Returns a multiple selection's picks with their labels.
    pub fn chosen(&self) -> &[SelectItem] {
        &self.chosen
    }
    /// Replaces a multiple selection's picks. Values that are not among the
    /// options keep the value as their label.
    pub fn set_values(
        &mut self,
        values: impl IntoIterator<Item = SharedString>,
        cx: &mut Context<Self>,
    ) {
        let mut chosen: Vec<SelectItem> = Vec::new();
        // The picks that still need a label, by value.
        let mut unlabeled = BTreeMap::new();
        for value in values {
            unlabeled.entry(value).or_insert_with_key(|value| {
                chosen.push(SelectItem::new(value.clone(), value.clone()));
                chosen.len() - 1
            });
        }
        for item in self.items.iter().chain(&self.chosen) {
            if unlabeled.is_empty() {
                break;
            }
            if let Some(pick) = unlabeled.remove(&item.value) {
                chosen[pick].label = item.label.clone();
            }
        }
        self.chosen = chosen;
        cx.notify();
    }
    fn is_chosen(&self, value: &SharedString) -> bool {
        if self.multiple {
            self.chosen.iter().any(|item| &item.value == value)
        } else {
            self.value.as_ref() == Some(value)
        }
    }
    fn remove(&mut self, value: &SharedString, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        self.chosen.retain(|item| &item.value != value);
        cx.emit(SelectEvent::Change(Some(value.clone())));
        cx.notify();
    }
    /// Returns the currently committed value.
    pub fn value(&self) -> Option<&SharedString> {
        self.value.as_ref()
    }
    /// Returns the retained Kit text editor used by searchable presentations.
    pub fn input(&self) -> &Entity<InputState> {
        &self.input
    }
    /// Returns whether the popup is open.
    pub fn is_open(&self) -> bool {
        self.open
    }
    /// Updates the committed selection and synchronizes the editor text.
    pub fn set_value(
        &mut self,
        value: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.value != value {
            self.value_label = None;
        }
        self.value = value;
        self.normalize_value();
        self.remember_value_label();
        self.sync_editor(window, cx);
        cx.notify();
    }
    /// Replaces the options in place, for options loaded as the reader types.
    ///
    /// The query, focus, open state and committed value stay as they are; the
    /// committed value keeps its label even when the new options leave it
    /// out. The highlighted row stays on the same value when it is still
    /// listed, and otherwise moves to the first enabled match.
    pub fn set_items(
        &mut self,
        items: impl IntoIterator<Item = SelectItem>,
        cx: &mut Context<Self>,
    ) {
        self.replace_items(items.into_iter().collect(), Vec::new(), cx);
    }
    /// Replaces the options with groups of them, each listed under its
    /// heading, and otherwise as `set_items` does.
    ///
    /// A group with an empty heading is listed without one. While a search
    /// leaves a group without options, its heading is hidden.
    pub fn set_groups(
        &mut self,
        groups: impl IntoIterator<
            Item = (
                impl Into<SharedString>,
                impl IntoIterator<Item = SelectItem>,
            ),
        >,
        cx: &mut Context<Self>,
    ) {
        let mut items = Vec::new();
        let mut headings = Vec::new();
        for (heading, options) in groups {
            headings.push((items.len(), heading.into()));
            items.extend(options);
        }
        self.replace_items(items, headings, cx);
    }
    fn replace_items(
        &mut self,
        items: Vec<SelectItem>,
        groups: Vec<(usize, SharedString)>,
        cx: &mut Context<Self>,
    ) {
        let highlighted = self
            .highlighted
            .and_then(|index| self.items.get(index))
            .map(|item| item.value.clone());
        self.items = items;
        self.groups = groups;
        *self.visible_cache.borrow_mut() = None;
        let visible = self.visible(cx);
        self.highlighted = highlighted
            .and_then(|value| {
                visible
                    .iter()
                    .copied()
                    .find(|&i| !self.items[i].disabled && self.items[i].value == value)
            })
            .or_else(|| visible.into_iter().find(|&i| !self.items[i].disabled));
        self.remember_value_label();
        cx.notify();
    }
    /// Returns the options.
    pub fn items(&self) -> &[SelectItem] {
        &self.items
    }
    /// Shows that options are being looked up: the list reads "Loading…"
    /// until `set_loading(false)`, usually right after `set_items`.
    pub fn set_loading(&mut self, loading: bool, cx: &mut Context<Self>) {
        if self.loading != loading {
            self.loading = loading;
            cx.notify();
        }
    }
    /// Returns whether options are being looked up.
    pub fn is_loading(&self) -> bool {
        self.loading
    }
    fn remember_value_label(&mut self) {
        match &self.value {
            None => self.value_label = None,
            Some(value) => {
                if let Some(item) = self.items.iter().find(|item| &item.value == value) {
                    self.value_label = Some(item.label.clone());
                }
            }
        }
    }
    fn committed_label(&self) -> Option<SharedString> {
        self.value.as_ref().and(self.value_label.clone())
    }
    fn normalize_value(&mut self) {
        if self.presented
            && self.mode != Mode::Autocomplete
            && self
                .value
                .as_ref()
                .is_some_and(|value| !self.items.iter().any(|item| &item.value == value))
        {
            self.value = None;
        }
    }
    fn sync_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Plain selects have no rendered editor or initialized editor font.
        if self.mode == Mode::Select || !self.editor_ready {
            return;
        }
        let text = if self.multiple {
            None
        } else {
            self.committed_label()
        };
        let text = text
            .or_else(|| {
                (self.mode == Mode::Autocomplete)
                    .then(|| self.value.clone())
                    .flatten()
            })
            .unwrap_or_default();
        if self.input.read(cx).value() != text {
            self.input
                .update(cx, |input, cx| input.set_value(text, window, cx));
        }
    }
    fn visible(&self, cx: &App) -> Vec<usize> {
        if self.mode == Mode::Select {
            return (0..self.items.len()).collect();
        }
        let raw_query = self.input.read(cx).value();
        if raw_query.is_empty() {
            return (0..self.items.len()).collect();
        }
        if let Some((cached_query, indices)) = self.visible_cache.borrow().as_ref()
            && *cached_query == raw_query
        {
            return indices.clone();
        }
        // Bytes compared ignoring ASCII case when the query and the label are
        // both ASCII; otherwise both lowercased, so folds such as the Kelvin
        // sign to `k` still match.
        let query = raw_query.to_lowercase();
        let query_ascii = raw_query.is_ascii();
        let needle = raw_query.as_bytes();
        let indices: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                let found = if query_ascii && item.label.is_ascii() {
                    item.label.len() >= needle.len()
                        && item
                            .label
                            .as_bytes()
                            .windows(needle.len())
                            .any(|w| w.eq_ignore_ascii_case(needle))
                } else {
                    item.label.to_lowercase().contains(&query)
                };
                found.then_some(i)
            })
            .collect();
        *self.visible_cache.borrow_mut() = Some((raw_query, indices.clone()));
        indices
    }
    /// The open list's lines: the visible options, each group's under its
    /// heading.
    fn rows(&self, visible: &[usize]) -> Vec<Row> {
        let mut rows = Vec::with_capacity(visible.len() + self.groups.len());
        let mut next_group = 0;
        for &item in visible {
            let mut heading = None;
            while self
                .groups
                .get(next_group)
                .is_some_and(|(start, _)| *start <= item)
            {
                heading = Some(next_group);
                next_group += 1;
            }
            rows.extend(
                heading
                    .filter(|&group| !self.groups[group].1.is_empty())
                    .map(Row::Heading),
            );
            rows.push(Row::Item(item));
        }
        rows
    }
    /// Scrolls the highlighted option into view, with the heading above it
    /// when it is the first of its group.
    fn reveal(&self, visible: &[usize]) {
        let Some(target) = self.highlighted else {
            return;
        };
        let rows = self.rows(visible);
        if let Some(row) = rows.iter().position(|row| *row == Row::Item(target)) {
            let under_heading = row > 0 && matches!(rows[row - 1], Row::Heading(_));
            self.scroll
                .scroll_to_item(row - usize::from(under_heading), ScrollStrategy::Nearest);
        }
    }
    /// Moves to the next option whose label starts with what was typed,
    /// opening the list first. The same letter again goes on to the next
    /// option with it. Returns whether `key` was used.
    fn type_ahead(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.disabled || key.chars().count() != 1 || key.chars().any(char::is_control) {
            return false;
        }
        let mut typed = self
            .typed
            .take()
            .map(|(typed, _)| typed)
            .unwrap_or_default();
        typed.push_str(&key.to_lowercase());
        let first = typed.chars().next().unwrap_or_default();
        let repeated = typed.chars().all(|typed| typed == first);
        let committed = || {
            self.items
                .iter()
                .position(|item| Some(&item.value) == self.value.as_ref())
        };
        let current = if self.open {
            self.highlighted
        } else {
            committed()
        };
        let find = |prefix: &str, from: usize| {
            (from..self.items.len())
                .chain(0..from.min(self.items.len()))
                .find(|&index| {
                    let item = &self.items[index];
                    !item.disabled && item.label.to_lowercase().starts_with(prefix)
                })
        };
        // A first letter moves on from the current option; more of the word
        // may still mean the one it found.
        let found = if repeated {
            find(
                first.encode_utf8(&mut [0; 4]),
                current.map_or(0, |index| index + 1),
            )
        } else {
            find(&typed, current.unwrap_or(0))
        };
        let used = found.is_some() || typed.chars().count() > 1;
        if let Some(index) = found {
            self.set_open(true, window, cx);
            self.highlighted = Some(index);
            self.reveal(&self.visible(cx));
        }
        if used {
            let pause = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(TYPE_AHEAD_PAUSE).await;
                _ = this.update(cx, |this, cx| {
                    this.typed = None;
                    cx.notify();
                });
            });
            self.typed = Some((typed, pause));
            cx.notify();
        }
        used
    }
    fn set_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled && open {
            return;
        }
        if self.open == open {
            return;
        }
        self.open = open;
        self.typed = None;
        if open {
            if self.mode != Mode::Select {
                self.input
                    .update(cx, |input, cx| input.set_value("", window, cx));
            }
            let visible = self.visible(cx);
            self.highlighted = visible
                .iter()
                .copied()
                .find(|&i| {
                    !self.items[i].disabled
                        && (self.multiple || Some(&self.items[i].value) == self.value.as_ref())
                })
                .or_else(|| visible.iter().copied().find(|&i| !self.items[i].disabled));
            self.reveal(&visible);
        } else {
            self.sync_editor(window, cx);
        }
        cx.notify();
    }
    fn navigate(&mut self, direction: isize, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        if !self.open {
            self.set_open(true, window, cx);
            return;
        }
        let visible = self.visible(cx);
        let enabled: Vec<_> = visible
            .iter()
            .copied()
            .filter(|&i| !self.items[i].disabled)
            .collect();
        if enabled.is_empty() {
            return;
        }
        let current = enabled
            .iter()
            .position(|i| Some(*i) == self.highlighted)
            .unwrap_or(0);
        let next = match direction {
            -2 => 0,
            2 => enabled.len() - 1,
            _ => (current as isize + direction).rem_euclid(enabled.len() as isize) as usize,
        };
        self.highlighted = Some(enabled[next]);
        self.reveal(&visible);
        cx.notify();
    }
    /// Highlights the row under the pointer.
    fn point_at(&mut self, index: usize, cx: &mut Context<Self>) {
        // As in `choose`: the row may be from before the list got shorter.
        if self.items.get(index).is_some_and(|item| !item.disabled)
            && self.highlighted != Some(index)
        {
            self.highlighted = Some(index);
            cx.notify();
        }
    }
    fn choose(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        // A row's index is from the render it was clicked in; `set_items` may
        // have shortened the list since.
        let Some(item) = self.items.get(index).cloned() else {
            return;
        };
        if self.disabled || item.disabled {
            return;
        }
        if self.multiple {
            let value = item.value.clone();
            if self.is_chosen(&item.value) {
                self.chosen.retain(|chosen| chosen.value != item.value);
            } else {
                self.chosen.push(item);
            }
            if self.mode != Mode::Select && !self.input.read(cx).value().is_empty() {
                self.input
                    .update(cx, |input, cx| input.set_value("", window, cx));
            }
            self.focus_handle(cx).focus(window, cx);
            cx.emit(SelectEvent::Change(Some(value)));
            cx.notify();
            return;
        }
        self.set_value(Some(item.value), window, cx);
        self.open = false;
        self.typed = None;
        self.focus_handle(cx).focus(window, cx);
        cx.emit(SelectEvent::Change(self.value.clone()));
    }
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.highlighted {
            self.choose(index, window, cx);
        } else if self.mode == Mode::Autocomplete {
            let text = self.input.read(cx).value();
            self.set_value(Some(text), window, cx);
            self.open = false;
            cx.emit(SelectEvent::Change(self.value.clone()));
        }
    }
    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.chosen.clear();
        self.set_value(None, window, cx);
        self.set_open(true, window, cx);
        self.input.read(cx).focus_handle(cx).focus(window, cx);
        cx.emit(SelectEvent::Change(None));
    }
    /// The search shows the placeholder until a multiple selection has a
    /// pick, whose chip then says what the field holds.
    fn sync_placeholder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = if self.multiple && !self.chosen.is_empty() {
            SharedString::default()
        } else {
            self.placeholder.clone()
        };
        if self.input.read(cx).presentation().placeholder() != &placeholder {
            self.input.update(cx, |input, cx| {
                input.set_placeholder(placeholder, window, cx)
            });
        }
    }
    fn chosen_text(&self) -> Option<SharedString> {
        (!self.chosen.is_empty()).then(|| {
            self.chosen
                .iter()
                .map(|item| item.label.as_ref())
                .collect::<Vec<_>>()
                .join(", ")
                .into()
        })
    }
}
impl EventEmitter<SelectEvent> for SelectState {}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::*;

    struct Field {
        state: Entity<SelectState>,
    }

    impl Render for Field {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().p(gpui_kit::px(20.)).w(gpui_kit::px(240.)).child(
                div()
                    .debug_selector(|| "field".into())
                    .child(Select::new(&self.state)),
            )
        }
    }

    fn options<const N: usize>(
        labels: [&'static str; N],
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<SelectState> {
        let items = labels.map(|label| SelectItem::new(label.to_lowercase(), label));
        cx.new(|cx| SelectState::new(items, window, cx))
    }

    #[gpui_kit::test]
    fn pressing_the_trigger_again_closes_the_list(cx: &mut gpui_kit::TestAppContext) {
        cx.update(super::super::theme::init);
        let (view, cx) = cx.add_window_view(|window, cx| Field {
            state: options(["Pear", "Fig"], window, cx),
        });
        let state = view.read_with(cx, |field, _| field.state.clone());
        cx.update(|window, cx| {
            window.activate_window();
            window.draw(cx).clear(cx);
        });
        let field = cx.debug_bounds("field").unwrap();
        cx.simulate_click(field.center(), gpui_kit::Modifiers::none());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            state.read_with(cx, |state, _| state.is_open()),
            "a press opens it"
        );
        // The press lands outside the open list, on the trigger: it closes
        // the list once, and is not undone by the trigger's own click.
        cx.simulate_click(field.center(), gpui_kit::Modifiers::none());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            !state.read_with(cx, |state, _| state.is_open()),
            "a second press closes it"
        );
    }
    #[gpui_kit::test]
    fn groups_list_their_options_under_a_heading(cx: &mut gpui_kit::TestAppContext) {
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            super::super::theme::init(cx);
            let state = options([], window, cx);
            state.update(cx, |state, cx| {
                state.mode = Mode::Combobox;
                state.editor_ready = true;
                state.set_groups(
                    [
                        ("", vec![SelectItem::new("any", "Any")]),
                        ("Empty", vec![]),
                        (
                            "Fruit",
                            vec![
                                SelectItem::new("fig", "Fig"),
                                SelectItem::new("pear", "Pear"),
                            ],
                        ),
                        ("Roots", vec![SelectItem::new("beet", "Beet")]),
                    ],
                    cx,
                );
                assert!(
                    state.rows(&state.visible(cx))
                        == [
                            Row::Item(0),
                            Row::Heading(2),
                            Row::Item(1),
                            Row::Item(2),
                            Row::Heading(3),
                            Row::Item(3)
                        ]
                );
                state.set_open(true, window, cx);
                state.navigate(1, window, cx);
                assert_eq!(state.highlighted, Some(1), "headings are passed over");
                state
                    .input
                    .update(cx, |input, cx| input.set_value("pea", window, cx));
                assert!(
                    state.rows(&state.visible(cx)) == [Row::Heading(2), Row::Item(2)],
                    "a group without a match loses its heading"
                );
                state.set_items([SelectItem::new("pea", "Pea")], cx);
                assert!(state.rows(&state.visible(cx)) == [Row::Item(0)]);
            });
        });
    }

    /// The check stays in the list beside a label that is too long for it, and
    /// the cut label keeps the tails of g, p and y.
    #[gpui_kit::test]
    fn a_long_label_leaves_room_for_the_check(cx: &mut gpui_kit::TestAppContext) {
        cx.update(super::super::theme::init);
        let long = "Typography, a group of glyphs and every space between them";
        let (view, cx) = cx.add_window_view(|window, cx| Field {
            state: options([long, "Fig"], window, cx),
        });
        cx.update(|window, cx| {
            window.activate_window();
            window.draw(cx).clear(cx);
            view.read(cx).state.clone().update(cx, |state, cx| {
                state.set_value(Some(long.to_lowercase().into()), window, cx);
                state.set_open(true, window, cx);
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let chosen = cx.debug_bounds("select-label-0").expect("the long label");
        let other = cx.debug_bounds("select-label-1").expect("the short label");
        let check = other.right() - chosen.right();
        assert!(check >= gpui_kit::px(16.), "{check:?} left for the check");
        assert!(chosen.size.height >= gpui_kit::px(14. * 1.3));
    }

    #[gpui_kit::test]
    fn typing_at_a_select_goes_to_the_label(cx: &mut gpui_kit::TestAppContext) {
        cx.update(super::super::theme::init);
        let (view, cx) = cx.add_window_view(|window, cx| Field {
            state: options(["Fig", "Apple", "Pear", "Plum", "Peach"], window, cx),
        });
        let state = view.read_with(cx, |field, _| field.state.clone());
        state.update(cx, |state, _| state.items[3].disabled = true);
        cx.update(|window, cx| {
            window.activate_window();
            window.draw(cx).clear(cx);
            window.focus(&state.focus_handle(cx), cx);
        });
        let highlighted = |cx: &mut gpui_kit::VisualTestContext| {
            state.read_with(cx, |state, _| {
                state.highlighted.map(|i| state.items[i].label.clone())
            })
        };
        cx.simulate_keystrokes("z");
        assert!(
            !state.read_with(cx, |state, _| state.is_open()),
            "no such label"
        );
        cx.simulate_keystrokes("p");
        assert!(state.read_with(cx, |state, _| state.is_open()));
        assert_eq!(highlighted(cx).as_deref(), Some("Pear"));
        cx.simulate_keystrokes("p");
        assert_eq!(
            highlighted(cx).as_deref(),
            Some("Peach"),
            "past the disabled one"
        );
        // After a pause a letter starts a new word.
        cx.executor().advance_clock(TYPE_AHEAD_PAUSE);
        cx.run_until_parked();
        cx.simulate_keystrokes("p e a r");
        assert_eq!(highlighted(cx).as_deref(), Some("Pear"));
        cx.simulate_keystrokes("enter");
        assert_eq!(
            state
                .read_with(cx, |state, _| state.value().cloned())
                .as_deref(),
            Some("pear")
        );
    }

    #[gpui_kit::test]
    fn typing_takes_spaces_capitals_and_other_scripts(cx: &mut gpui_kit::TestAppContext) {
        cx.update(super::super::theme::init);
        let (view, cx) = cx.add_window_view(|window, cx| Field {
            state: options(["Newark", "New York", "Gleb", "Пётр"], window, cx),
        });
        let state = view.read_with(cx, |field, _| field.state.clone());
        cx.update(|window, cx| {
            window.activate_window();
            window.draw(cx).clear(cx);
            window.focus(&state.focus_handle(cx), cx);
        });
        let highlighted = |cx: &mut gpui_kit::VisualTestContext| {
            state.read_with(cx, |state, _| state.highlighted)
        };
        cx.simulate_keystrokes("shift-n e w space y");
        assert_eq!(state.read_with(cx, |state, _| state.value().cloned()), None);
        assert_eq!(highlighted(cx), Some(1));
        // After a pause Space picks again.
        cx.executor().advance_clock(TYPE_AHEAD_PAUSE);
        cx.run_until_parked();
        cx.simulate_keystrokes("space");
        assert_eq!(
            state
                .read_with(cx, |state, _| state.value().cloned())
                .as_deref(),
            Some("new york")
        );
        cx.update(|window, cx| {
            let key = gpui_kit::Keystroke {
                key: "g".into(),
                key_char: Some("п".into()),
                ..Default::default()
            };
            window.dispatch_keystroke(key, cx);
        });
        assert_eq!(highlighted(cx), Some(3));
    }

    #[gpui_kit::test]
    fn free_text_replaces_the_label_of_an_earlier_pick(cx: &mut gpui_kit::TestAppContext) {
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            super::super::theme::init(cx);
            let state =
                cx.new(|cx| SelectState::new([SelectItem::new("pear", "Pear")], window, cx));
            state.update(cx, |state, cx| {
                state.mode = Mode::Autocomplete;
                state.editor_ready = true;
                state.set_open(true, window, cx);
                state.choose(0, window, cx);
                state.set_open(true, window, cx);
                state
                    .input
                    .update(cx, |input, cx| input.set_value("quince", window, cx));
                state.highlighted = None;
                state.confirm(window, cx);
                assert_eq!(state.value().map(|v| v.as_ref()), Some("quince"));
                state.set_open(true, window, cx);
                state.set_open(false, window, cx);
                assert_eq!(state.input.read(cx).value().as_ref(), "quince");
            });
        });
    }

    #[gpui_kit::test]
    fn tab_out_of_a_plain_select_closes_its_list(cx: &mut gpui_kit::TestAppContext) {
        cx.update(super::super::theme::init);
        struct Form([Entity<SelectState>; 2]);
        impl Render for Form {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().children(self.0.iter().map(Select::new))
            }
        }
        let (form, cx) = cx.add_window_view(|window, cx| {
            Form([(); 2].map(|_| {
                cx.new(|cx| SelectState::new([SelectItem::new("fig", "Fig")], window, cx))
            }))
        });
        let [first, second] = form.read_with(cx, |form, _| form.0.clone());
        cx.update(|window, cx| {
            window.activate_window();
            window.draw(cx).clear(cx);
            window.focus(&first.focus_handle(cx), cx);
        });
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(first.read_with(cx, |state, _| state.is_open()));
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(second.focus_handle(cx).is_focused(window));
        });
        assert!(!first.read_with(cx, |state, _| state.is_open()));
    }

    #[gpui_kit::test]
    fn choosing_an_option_without_a_rendered_editor(cx: &mut gpui_kit::TestAppContext) {
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            super::super::theme::init(cx);
            let state =
                cx.new(|cx| SelectState::new([SelectItem::new("pear", "Pear")], window, cx));
            state.update(cx, |state, cx| state.choose(0, window, cx));
            assert_eq!(state.read(cx).value().map(|v| v.as_ref()), Some("pear"));
            assert!(state.read(cx).input.read(cx).value().is_empty());
        });
    }

    #[gpui_kit::test]
    fn a_row_from_before_the_items_shrank_does_nothing(cx: &mut gpui_kit::TestAppContext) {
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            super::super::theme::init(cx);
            let state = options(["Apple", "Pear", "Plum"], window, cx);
            state.update(cx, |state, cx| {
                state.set_items([SelectItem::new("fig", "Fig")], cx);
                state.choose(2, window, cx);
            });
            assert_eq!(state.read(cx).value(), None);
        });
    }

    #[gpui_kit::test]
    fn the_pointer_on_a_row_from_before_the_items_shrank_does_nothing(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            super::super::theme::init(cx);
            let state = options(["Apple", "Pear", "Plum"], window, cx);
            state.update(cx, |state, cx| {
                state.point_at(2, cx);
                assert_eq!(state.highlighted, Some(2));
                state.set_items([SelectItem::new("fig", "Fig")], cx);
                let before = state.highlighted;
                state.point_at(2, cx);
                assert_eq!(state.highlighted, before);
            });
        });
    }

    #[gpui_kit::test]
    fn replacing_items_keeps_the_query_highlight_and_selection(cx: &mut gpui_kit::TestAppContext) {
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            super::super::theme::init(cx);
            let state = options(["Ann", "Anna"], window, cx);
            state.update(cx, |state, cx| {
                state.mode = Mode::Combobox;
                state.editor_ready = true;
                state.presented = true;
                state.set_value(Some("ann".into()), window, cx);
                state.set_open(true, window, cx);
                state
                    .input
                    .update(cx, |input, cx| input.set_value("an", window, cx));
                state.highlighted = Some(1);
                state.set_loading(true, cx);
                state.set_items(
                    [
                        SelectItem::new("andy", "Andy"),
                        SelectItem::new("anna", "Anna"),
                    ],
                    cx,
                );
                state.set_loading(false, cx);
                assert_eq!(state.input.read(cx).value().as_ref(), "an");
                assert!(state.is_open());
                assert_eq!(state.highlighted, Some(1), "Anna stays highlighted");
                assert_eq!(state.value().map(|v| v.as_ref()), Some("ann"));
                state.set_open(false, window, cx);
                assert_eq!(
                    state.input.read(cx).value().as_ref(),
                    "Ann",
                    "the committed value keeps its label"
                );
                state.set_items([SelectItem::new("bob", "Bob")], cx);
                assert_eq!(state.highlighted, None);
            });
        });
    }

    #[gpui_kit::test]
    fn a_multiple_selection_toggles_picks_and_keeps_their_labels(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            super::super::theme::init(cx);
            let state = options(["Apple", "Pear", "Plum"], window, cx);
            state.update(cx, |state, cx| {
                state.multiple = true;
                state.mode = Mode::Combobox;
                state.editor_ready = true;
                state.set_open(true, window, cx);
                state.choose(2, window, cx);
                state.choose(0, window, cx);
                assert!(state.is_open(), "a pick keeps the list open");
                assert_eq!(state.values(), vec!["plum", "apple"]);
                assert_eq!(state.value(), None);
                state.choose(2, window, cx);
                assert_eq!(state.values(), vec!["apple"], "picking again removes it");
                state.set_values(["pear".into(), "kiwi".into(), "pear".into()], cx);
                state.set_items([SelectItem::new("fig", "Fig")], cx);
                let labels: Vec<_> = state
                    .chosen()
                    .iter()
                    .map(|item| item.label.clone())
                    .collect();
                assert_eq!(labels, vec!["Pear", "kiwi"], "labels outlive the options");
                assert!(state.input.read(cx).value().is_empty());
            });
        });
    }

    #[gpui_kit::test]
    fn set_values_keeps_the_order_and_finds_each_label(cx: &mut gpui_kit::TestAppContext) {
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            super::super::theme::init(cx);
            let state = cx.new(|cx| {
                SelectState::new(
                    [
                        SelectItem::new("fig", "Fig"),
                        SelectItem::new("pear", "Pear"),
                        SelectItem::new("pear", "Second pear"),
                    ],
                    window,
                    cx,
                )
                .multiple(true)
            });
            state.update(cx, |state, cx| {
                state.set_values(["fig".into(), "pear".into()], cx);
                state.set_items([SelectItem::new("fig", "Green fig")], cx);
                state.set_values(
                    ["pear", "kiwi", "fig", "pear", "kiwi"].map(SharedString::from),
                    cx,
                );
                let chosen: Vec<_> = state
                    .chosen()
                    .iter()
                    .map(|item| (item.value.as_ref(), item.label.as_ref()))
                    .collect();
                assert_eq!(
                    chosen,
                    [("pear", "Pear"), ("kiwi", "kiwi"), ("fig", "Green fig")],
                    "from the options, else the earlier picks, else the value itself"
                );
            });
        });
    }

    #[gpui_kit::test]
    fn the_shown_label_follows_the_value_and_the_options(cx: &mut gpui_kit::TestAppContext) {
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            super::super::theme::init(cx);
            let state = cx.new(|cx| SelectState::new([], window, cx));
            state.update(cx, |state, cx| {
                state.mode = Mode::Autocomplete;
                let shown = |state: &SelectState| state.committed_label().map(String::from);
                state.set_value(Some("p1".into()), window, cx);
                assert_eq!(shown(state), None, "no option has it yet");
                for label in ["Pear", "Green pear"] {
                    state.set_items([SelectItem::new("p1", label)], cx);
                    assert_eq!(shown(state).as_deref(), Some(label));
                }
                state.set_items([SelectItem::new("fig", "Fig")], cx);
                state.set_value(Some("p1".into()), window, cx);
                assert_eq!(shown(state).as_deref(), Some("Green pear"), "it is kept");
                state.set_value(Some("fig".into()), window, cx);
                assert_eq!(shown(state).as_deref(), Some("Fig"));
                state.set_value(Some("p1".into()), window, cx);
                assert_eq!(shown(state), None, "the earlier value's label is gone");

                state.set_open(true, window, cx);
                state
                    .input
                    .update(cx, |input, cx| input.set_value("fig", window, cx));
                state.highlighted = None;
                state.confirm(window, cx);
                assert_eq!(state.value().map(|v| v.as_ref()), Some("fig"));
                assert_eq!(shown(state).as_deref(), Some("Fig"), "typed in full");
                state.clear(window, cx);
                assert_eq!(shown(state), None);
            });
        });
    }

    #[gpui_kit::test]
    fn reopening_combobox_starts_with_all_options(cx: &mut gpui_kit::TestAppContext) {
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            super::super::theme::init(cx);
            let state = options(["Apple", "Pear"], window, cx);
            state.update(cx, |state, cx| {
                state.mode = Mode::Combobox;
                state.editor_ready = true;
                state.set_value(Some("pear".into()), window, cx);
                assert_eq!(state.input.read(cx).value().as_ref(), "Pear");

                state.set_open(true, window, cx);
                assert_eq!(state.visible(cx), vec![0, 1]);
                state
                    .input
                    .update(cx, |input, cx| input.set_value("app", window, cx));
                assert_eq!(state.visible(cx), vec![0]);

                state.set_open(false, window, cx);
                assert_eq!(state.input.read(cx).value().as_ref(), "Pear");
                state.set_open(true, window, cx);
                assert_eq!(state.visible(cx), vec![0, 1]);
            });
        });
    }

    #[gpui_kit::test]
    fn filtering_ignores_case_whichever_side_is_ascii(cx: &mut gpui_kit::TestAppContext) {
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            super::super::theme::init(cx);
            let state = options(["Café", "\u{212A}elvin", "General"], window, cx);
            state.update(cx, |state, cx| {
                state.mode = Mode::Combobox;
                state.editor_ready = true;
                state.set_open(true, window, cx);
                for (query, expected) in [
                    ("CAF", vec![0]),
                    ("CAFÉ", vec![0]),
                    ("kel", vec![1]),
                    ("GEN", vec![2]),
                    ("É", vec![0]),
                    ("\u{212A}", vec![1]),
                ] {
                    state
                        .input
                        .update(cx, |input, cx| input.set_value(query, window, cx));
                    assert_eq!(state.visible(cx), expected, "query {query:?}");
                }
            });
        });
    }

    #[gpui_kit::test]
    fn large_select_virtualizes_and_navigates(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestQueryExt as _;
        cx.update(super::super::theme::init);
        let (host, cx) = cx.add_window_view(|window, cx| {
            let state = cx.new(|cx| {
                SelectState::new(
                    (0..5000).map(|i| SelectItem::new(format!("v-{i}"), format!("Option {i}"))),
                    window,
                    cx,
                )
            });
            Field { state }
        });
        host.read_with(cx, |host, _| host.state.clone())
            .update(cx, |state, cx| {
                state.highlighted = None;
                state.open = true;
                cx.notify();
            });
        cx.run_until_parked();
        cx.update(|window, _| {
            assert_eq!(window.find_all_by_label("Option 0").len(), 1);
            assert_eq!(window.find_all_by_label("Option 4999").len(), 0);
        });
        let state = host.read_with(cx, |host, _| host.state.clone());

        // Opening with a value far down the list scrolls it into view.
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.set_open(false, window, cx);
                state.set_value(Some("v-4000".into()), window, cx);
                state.set_open(true, window, cx);
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            assert_eq!(state.read(cx).highlighted, Some(4000));
            let row = window.find_by_label("Option 4000");
            let list = &window.find_all_by_role(Role::ListBox)[0];
            assert!(
                list.bounds().top() <= row.bounds().top()
                    && row.bounds().bottom() <= list.bounds().bottom(),
                "the chosen row is in view: {:?} in {:?}",
                row.bounds(),
                list.bounds()
            );
            assert!(window.find_all_by_label("Option 0").is_empty());
        });

        // Up from the first row, pressed with focus on the select, wraps to
        // the last row and scrolls to it.
        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.set_open(false, window, cx);
                state.set_value(None, window, cx);
                state.set_open(true, window, cx);
            });
            window.focus(&state.focus_handle(cx), cx);
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            assert_eq!(state.read(cx).highlighted, Some(0));
            assert_eq!(window.find_all_by_label("Option 0").len(), 1);
        });
        cx.simulate_keystrokes("up");
        cx.run_until_parked();
        cx.update(|window, cx| {
            assert_eq!(state.read(cx).highlighted, Some(4999));
            let row = window.find_by_label("Option 4999");
            let list = &window.find_all_by_role(Role::ListBox)[0];
            assert!(
                row.bounds().bottom() <= list.bounds().bottom(),
                "the last row is in view: {:?} in {:?}",
                row.bounds(),
                list.bounds()
            );
        });

        // While loading, the status row and the rows together stay inside
        // the popup: End scrolls the last row to the bottom of the rows,
        // which end inside the popup.
        cx.update(|_, cx| state.update(cx, |state, cx| state.set_loading(true, cx)));
        cx.run_until_parked();
        cx.simulate_keystrokes("home");
        cx.run_until_parked();
        cx.simulate_keystrokes("end");
        cx.run_until_parked();
        cx.update(|window, cx| {
            assert_eq!(state.read(cx).highlighted, Some(4999));
            let list = &window.find_all_by_role(Role::ListBox)[0];
            let lowest = window
                .find_all_by_role(Role::ListBoxOption)
                .iter()
                .map(|row| row.bounds().bottom())
                .fold(gpui_kit::px(0.), gpui_kit::Pixels::max);
            assert!(
                lowest <= list.bounds().bottom(),
                "rows end at {lowest:?}, below the popup {:?}",
                list.bounds()
            );
        });
    }
}
impl Focusable for SelectState {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.mode == Mode::Select {
            self.focus.clone()
        } else {
            self.input.read(cx).focus_handle(cx)
        }
    }
}
impl Render for SelectState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = UiTheme::read(cx).clone();
        let colors = theme.colors;
        let id = ElementId::from(("select", cx.entity_id()));
        let editing = self.mode != Mode::Select;
        if editing && self.multiple {
            self.sync_placeholder(window, cx);
        }
        let focused = self.focus_handle(cx).is_focused(window) && !self.disabled;
        let accessibility_label = if self.invalid {
            locale::text(cx, UiText::InvalidSelection(self.label.clone()))
        } else {
            self.label.clone()
        };
        let picked = if self.multiple {
            self.chosen_text()
        } else {
            self.committed_label()
        };
        let state = cx.entity();
        let open_state = state.clone();
        let measured = state.clone();
        let border = if self.invalid {
            colors.destructive
        } else if focused {
            colors.ring
        } else {
            colors.input
        };
        let trigger = if editing {
            let clear = Button::new((id.clone(), "clear"))
                .focusable(false)
                .disabled(self.disabled)
                .accessibility_label(locale::text(cx, UiText::ClearSelection))
                .size(theme.space(6.))
                .on_click(cx.listener(|this, _, window, cx| this.clear(window, cx)))
                .child(
                    lucide(LucideIcon::X)
                        .size(theme.space(3.5))
                        .text_color(colors.muted_foreground),
                );
            let toggle = Button::new((id.clone(), "toggle"))
                .focusable(false)
                .disabled(self.disabled)
                .accessibility_label(locale::text(cx, UiText::ShowOptions))
                .size(theme.space(6.))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.input.read(cx).focus_handle(cx).focus(window, cx);
                    this.set_open(!this.open, window, cx);
                }))
                .child(
                    lucide(LucideIcon::ChevronDown)
                        .size(theme.space(4.))
                        .text_color(colors.muted_foreground),
                );
            div()
                .flex()
                .items_center()
                .w_full()
                .rounded(theme.radius.lg)
                .border_1()
                .border_color(border)
                .bg(colors.background)
                .pr(theme.space(1.))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .flex_wrap()
                        .items_center()
                        .min_w_0()
                        .when(self.multiple && !self.chosen.is_empty(), |chips| {
                            chips
                                .gap(theme.space(1.))
                                .pl(theme.space(1.))
                                .py(theme.space(1.))
                        })
                        .children(
                            self.multiple
                                .then(|| {
                                    self.chosen.iter().map(|item| {
                                        let value = item.value.clone();
                                        Tag::new(
                                            (
                                                ElementId::from((id.clone(), "chip")),
                                                item.value.clone(),
                                            ),
                                            item.label.clone(),
                                        )
                                        .on_remove(
                                            cx.listener(move |this, _, _, cx| {
                                                this.remove(&value, cx)
                                            }),
                                        )
                                    })
                                })
                                .into_iter()
                                .flatten(),
                        )
                        .child(
                            div().flex_1().min_w(theme.space(20.)).child(
                                Input::new(&self.input)
                                    .aria_label(self.label.clone())
                                    .disabled(self.disabled)
                                    .invalid(self.invalid)
                                    .bordered(false),
                            ),
                        ),
                )
                .child(clear)
                .child(toggle)
                .into_any_element()
        } else {
            let has_value = picked.is_some();
            let text = picked.clone().unwrap_or_else(|| self.placeholder.clone());
            div()
                .id((id.clone(), "trigger"))
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .h(theme.space(8.))
                .rounded(theme.radius.lg)
                .border_1()
                .border_color(border)
                .px(theme.space(2.5))
                .bg(colors.background)
                .text_color(if has_value {
                    colors.foreground
                } else {
                    colors.muted_foreground
                })
                .when(!self.disabled, |d| {
                    d.cursor_pointer()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.focus.focus(window, cx);
                            this.set_open(!this.open, window, cx);
                        }))
                })
                .child(div().flex_1().min_w_0().truncate().child(text))
                .child(
                    lucide(LucideIcon::ChevronDown)
                        .size(theme.space(4.))
                        .text_color(colors.muted_foreground),
                )
                .into_any_element()
        };
        let mut content = div().w_full().child(trigger);
        if self.open && !self.disabled {
            let visible = self.visible(cx);
            let rows = self.rows(&visible);
            let row_count = rows.len();
            let row_h = theme.space(8.);
            let max_rows_h = theme.space(60.) - theme.space(2.) - gpui_kit::px(2.);
            let mut list = div()
                .id((id.clone(), "list"))
                .test_support()
                .role(Role::ListBox)
                .aria_label(self.label.clone())
                .w(self.bounds.size.width.max(theme.space(48.)))
                .max_h(theme.space(60.))
                .flex()
                .flex_col()
                .rounded(theme.radius.lg)
                .border_1()
                .border_color(colors.border)
                .bg(colors.popover)
                .text_color(colors.popover_foreground)
                .p(theme.space(1.))
                .shadow(theme.shadows.md.to_vec())
                // A press on the trigger is left to its click, which closes
                // the list; closing here too would have that click open it again.
                .on_mouse_down_out(cx.listener(
                    |this, event: &gpui_kit::MouseDownEvent, window, cx| {
                        if !this.bounds.contains(&event.position) {
                            this.set_open(false, window, cx);
                        }
                    },
                ));
            if visible.is_empty() || self.loading {
                list = list.child(
                    div()
                        .id((id.clone(), "status"))
                        .role(Role::Status)
                        .flex_shrink_0()
                        .p(theme.space(3.))
                        .text_color(colors.muted_foreground)
                        .child(if self.loading {
                            format!("{}…", locale::text(cx, UiText::Loading)).into()
                        } else {
                            locale::text(cx, UiText::NoResults)
                        }),
                );
            }
            if row_count > 0 {
                let row_id = id.clone();
                let row_theme = theme.clone();
                let lines = uniform_list(
                    (id.clone(), "rows"),
                    row_count,
                    cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|row_ix| {
                                let i = match rows[row_ix] {
                                    Row::Item(i) => i,
                                    Row::Heading(group) => {
                                        return div()
                                            .id((row_id.clone(), format!("heading-{group}")))
                                            .role(Role::Heading)
                                            .w_full()
                                            .h(row_h)
                                            .px(row_theme.space(1.5))
                                            .pt(row_theme.space(2.5))
                                            .text_size(row_theme.text(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(row_theme.colors.muted_foreground)
                                            .truncate()
                                            .child(this.groups[group].1.clone())
                                            .into_any_element();
                                    }
                                };
                                let item = &this.items[i];
                                let chosen = this.is_chosen(&item.value);
                                Button::new((row_id.clone(), item.value.clone()))
                                    .role(Role::ListBoxOption)
                                    .focusable(false)
                                    .disabled(item.disabled)
                                    .accessibility_label(item.label.clone())
                                    .aria_selected(chosen)
                                    .w_full()
                                    .justify_start()
                                    .h(row_h)
                                    .px(row_theme.space(1.5))
                                    .rounded(row_theme.radius.sm)
                                    .when(Some(i) == this.highlighted, |b| {
                                        b.bg(row_theme.colors.muted)
                                    })
                                    .when(item.disabled, |b| b.opacity(0.5).cursor_not_allowed())
                                    .on_hover(cx.listener(move |this, hovered, _, cx| {
                                        if *hovered {
                                            this.point_at(i, cx);
                                        }
                                    }))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.choose(i, window, cx)
                                    }))
                                    .gap(row_theme.space(2.))
                                    .child(
                                        // A long label gives way to the check. The line box is
                                        // the Kit button's otherwise, which cuts off descenders.
                                        div()
                                            .line_height(gpui_kit::relative(1.5))
                                            .debug_selector(move || format!("select-label-{i}"))
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .child(item.label.clone()),
                                    )
                                    .when(chosen, |row| {
                                        row.child(
                                            lucide(LucideIcon::Check)
                                                .flex_shrink_0()
                                                .size(row_theme.space(4.))
                                                .text_color(row_theme.colors.foreground),
                                        )
                                    })
                                    .into_any_element()
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.scroll)
                .w_full()
                .h((row_h * row_count as f32).min(max_rows_h));
                list = list.child(lines);
            }
            content = content.child(
                gpui_kit::deferred(
                    Positioner::side(self.bounds)
                        .placement(Placement::Bottom)
                        .offset(theme.space(1.))
                        .occlude()
                        .child(list),
                )
                .with_priority(gpui_kit::base::layer_priority(
                    gpui_kit::base::POPUP_PRIORITY,
                )),
            );
        }
        let root = BaseSelect::new(id.clone())
            .key_context(match (editing, self.typed.is_some()) {
                (true, _) => "Combobox",
                // Kit's Space confirms except in an input, and a label being
                // typed can have a space in it.
                (false, true) => "Select Input",
                (false, false) => "Select",
            })
            .open(self.open)
            .disabled(self.disabled)
            .accessibility_label(accessibility_label)
            .accessibility_value(picked.unwrap_or_default())
            .when(!editing, |s| s.focus_handle(&self.focus))
            .on_open_change(move |open, window, cx| {
                open_state.update(cx, |state, cx| state.set_open(open, window, cx))
            })
            .on_confirm(move |window, cx| {
                state.update(cx, |this, cx| this.confirm(window, cx));
                cx.stop_propagation();
            })
            .child(content);
        apply_style(
            div()
                .id((id, "keyboard"))
                .relative()
                .font_family(theme.fonts.body.clone())
                .text_size(theme.text(14.))
                .when(self.disabled, |d| d.opacity(0.5))
                .on_prepaint(move |bounds, window, cx| {
                    measured.update(cx, |this, _| {
                        if this.bounds != bounds {
                            this.bounds = bounds;
                            window.request_animation_frame();
                        }
                    })
                })
                .capture_action(cx.listener(|this, _: &SelectUp, window, cx| {
                    this.navigate(-1, window, cx);
                    cx.stop_propagation();
                }))
                .capture_action(cx.listener(|this, _: &SelectDown, window, cx| {
                    this.navigate(1, window, cx);
                    cx.stop_propagation();
                }))
                .capture_key_down(cx.listener(|this, event: &gpui_kit::KeyDownEvent, _, cx| {
                    if this.multiple
                        && this.mode != Mode::Select
                        && event.keystroke.key == "backspace"
                        && !event.keystroke.modifiers.modified()
                        && this.input.read(cx).value().is_empty()
                        && let Some(last) = this.chosen.last().map(|item| item.value.clone())
                    {
                        this.remove(&last, cx);
                        cx.stop_propagation();
                    }
                }))
                .on_key_down(cx.listener(
                    move |this, event: &gpui_kit::KeyDownEvent, window, cx| {
                        let keystroke = &event.keystroke;
                        let held = keystroke.modifiers;
                        if !editing && !(held.control || held.alt || held.platform || held.function)
                        {
                            // What the key writes: `key` is its Latin letter
                            // on a layout for another script.
                            let typed = match (&keystroke.key_char, keystroke.key.as_str()) {
                                (Some(typed), _) => typed,
                                (None, "space") => " ",
                                (None, key) => key,
                            };
                            match keystroke.key.as_str() {
                                "home" if !held.shift => this.navigate(-2, window, cx),
                                "end" if !held.shift => this.navigate(2, window, cx),
                                "space" if this.typed.is_none() => return,
                                _ if this.type_ahead(typed, window, cx) => {}
                                _ => return,
                            }
                            cx.stop_propagation();
                        }
                    },
                ))
                .child(root),
            &self.style,
        )
    }
}

#[derive(IntoElement)]
/// A single-choice popup backed by retained selector state.
pub struct Select {
    state: Entity<SelectState>,
    #[doc(hidden)]
    pub mode: Mode,
    label: Option<SharedString>,
    placeholder: Option<SharedString>,
    disabled: bool,
    invalid: bool,
    style: StyleRefinement,
}
impl Select {
    /// Creates a single-choice trigger for retained selector state.
    pub fn new(state: &Entity<SelectState>) -> Self {
        Self {
            state: state.clone(),
            mode: Mode::Select,
            label: None,
            placeholder: None,
            disabled: false,
            invalid: false,
            style: Default::default(),
        }
    }
    /// Sets the accessible name of the control.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// Sets the text shown when no value is selected.
    pub fn placeholder(mut self, value: impl Into<SharedString>) -> Self {
        self.placeholder = Some(value.into());
        self
    }
    /// Disables interaction and applies the disabled appearance.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Applies validation error colors and announces invalidity in the accessible name.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
}
impl Styled for Select {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = self
            .label
            .unwrap_or_else(|| locale::text(cx, UiText::Selection));
        let placeholder = self
            .placeholder
            .unwrap_or_else(|| locale::text(cx, UiText::SelectPlaceholder));
        self.state.update(cx, |state, cx| {
            let mode_changed = !state.presented || state.mode != self.mode;
            state.mode = self.mode;
            state.presented = true;
            if mode_changed {
                state.normalize_value();
                if state.mode != Mode::Select && !state.editor_ready {
                    // Kit resolves the inherited editor font during first paint; sync after it.
                    cx.on_next_frame(window, |state, window, cx| {
                        state.editor_ready = true;
                        state.sync_editor(window, cx);
                        cx.notify();
                    });
                } else {
                    state.sync_editor(window, cx);
                }
            }
            state.disabled = self.disabled;
            state.invalid = self.invalid;
            state.label = label;
            state.placeholder = placeholder;
            state.style = self.style;
            state.sync_placeholder(window, cx);
        });
        self.state
    }
}

impl FieldControl for Select {
    fn field_focus_handle(&self, cx: &App) -> FocusHandle {
        let state = self.state.read(cx);
        if self.mode == Mode::Select {
            state.focus.clone()
        } else {
            state.input.read(cx).focus_handle(cx)
        }
    }

    fn into_field_control(self, label: SharedString, disabled: bool, invalid: bool) -> AnyElement {
        let disabled = self.disabled || disabled;
        let invalid = self.invalid || invalid;
        self.aria_label(label)
            .disabled(disabled)
            .invalid(invalid)
            .into_any_element()
    }
}
