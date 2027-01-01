//! Nova radio selection with GPUI Kit controls and roving focus.
use super::theme::{
    RovingFocus, UiTheme, apply_style,
    locale::DirectionalStyled as _,
    primitives::{control, disabled, focus, text},
};
use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _,
};
use std::rc::Rc;

type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
/// One radio option with a stable ID and selected value.
pub struct RadioItem {
    id: ElementId,
    value: SharedString,
    label: SharedString,
    description: Option<SharedString>,
    disabled: bool,
    style: StyleRefinement,
}
impl RadioItem {
    /// Creates a `RadioItem` with a stable caller-owned ID.
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Self {
        let value = value.into();
        Self {
            id: id.into(),
            label: value.clone(),
            value,
            description: None,
            disabled: false,
            style: Default::default(),
        }
    }
    /// Disables interaction and applies the disabled appearance.
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
    /// Sets the visible label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }
    /// Adds muted text under the label, such as what a plan includes.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
}
impl Styled for RadioItem {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
#[derive(IntoElement)]
/// A controlled, single-choice group with roving keyboard focus.
pub struct RadioGroup {
    id: ElementId,
    value: Option<SharedString>,
    label: Option<SharedString>,
    disabled: bool,
    items: Vec<RadioItem>,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}
impl RadioGroup {
    /// Creates a `RadioGroup` with a stable caller-owned ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            label: None,
            disabled: false,
            items: Vec::new(),
            on_change: None,
            style: Default::default(),
        }
    }
    /// Sets the caller-owned value displayed by this control.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }
    /// Sets the accessible name of the control.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
    /// Disables interaction and applies the disabled appearance.
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
    /// Appends an option to the group.
    pub fn item(mut self, item: RadioItem) -> Self {
        self.items.push(item);
        self
    }
    /// Reports a requested value change; retain the next value in the owning view.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}
impl Styled for RadioGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for RadioGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = UiTheme::read(cx).clone();
        let colors = theme.colors;
        let selected = self
            .items
            .iter()
            .position(|i| Some(&i.value) == self.value.as_ref());
        let focus = RovingFocus::new(
            self.id.clone(),
            &self
                .items
                .iter()
                .map(|i| (i.id.clone(), self.disabled || i.disabled))
                .collect::<Vec<_>>(),
            selected,
            window,
            cx,
        );
        let values: Vec<_> = self.items.iter().map(|i| i.value.clone()).collect();
        let count = self.items.len();
        let children = self
            .items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let checked = Some(index) == selected;
                let disabled = self.disabled || item.disabled;
                let handle = focus.handles[index].as_ref();
                let focused = handle.is_some_and(|h| h.is_focused(window))
                    && window.last_input_was_keyboard();
                let change = self.on_change.clone();
                let circle =
                    focus::shown(control::radio_dot(div(), &theme, checked), &theme, focused);
                let radio = gpui_kit::base::Radio::new(item.id)
                    .checked(checked)
                    .disabled(disabled)
                    .accessibility_label(item.label.clone())
                    .aria_position_in_set(index)
                    .when_some(handle, |radio, h| radio.track_focus(h).tab_stop(h.tab_stop))
                    .flex_row_in(theme.direction)
                    .gap(theme.space(2.))
                    .text_color(colors.foreground)
                    .map(|radio| match item.description {
                        None => radio
                            .items_center()
                            .child(circle)
                            .child(gpui_kit::Text::new_inaccessible(item.label)),
                        // The circle stays beside the label's line.
                        Some(description) => radio
                            .items_start()
                            .aria_description(description.clone())
                            .child(div().flex_shrink_0().pt(theme.space(0.5)).child(circle))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .child(gpui_kit::Text::new_inaccessible(item.label))
                                    .child(
                                        div()
                                            .text_color(colors.muted_foreground)
                                            .child(gpui_kit::Text::new_inaccessible(description)),
                                    ),
                            ),
                    })
                    .when_some(change, |radio, handler| {
                        radio.on_change(move |_, _, window, cx| handler(&item.value, window, cx))
                    });
                let radio = disabled::interactive(text::sm(radio, &theme), disabled);
                apply_style(radio, &item.style)
            })
            .collect::<Vec<_>>();
        let on_change = self.on_change;
        // Not `gpui_kit::base::RadioGroup`: it picks a tab stop of its own once
        // the radios are laid out, and redraws the whole window for it after
        // every change. The roving focus above has already picked the same one.
        let root = div()
            .id(self.id)
            .role(Role::RadioGroup)
            .aria_orientation(gpui_kit::Orientation::Vertical)
            .aria_size_of_set(count)
            .flex()
            .flex_col()
            .gap(theme.space(2.))
            .when_some(self.label, |root, label| root.aria_label(label))
            .on_key_down(move |event, window, cx| {
                // Home on the first one, say, moves nowhere and changes nothing.
                if let Some(index) = focus.key(event, None, window, cx)
                    && Some(index) != selected
                    && let Some(change) = &on_change
                {
                    change(&values[index], window, cx);
                }
            })
            .children(children);
        apply_style(root, &self.style)
    }
}

impl super::field::FieldControl for RadioGroup {
    fn field_label_focus(&self, _: &App) -> Option<gpui_kit::FocusHandle> {
        None
    }

    fn into_field_control(
        self,
        label: SharedString,
        disabled: bool,
        _invalid: bool,
    ) -> gpui_kit::AnyElement {
        let disabled = self.disabled || disabled;
        self.aria_label(label).disabled(disabled).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{Context, Render, TestAppContext, VisualTestContext};
    use std::cell::Cell;

    struct Probe {
        value: SharedString,
        renders: Rc<Cell<usize>>,
        changes: Rc<Cell<usize>>,
    }
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            let view = cx.entity();
            let changes = self.changes.clone();
            RadioGroup::new("size")
                .value(self.value.clone())
                .aria_label("Size")
                .item(RadioItem::new("s", "s").label("Small"))
                .item(RadioItem::new("m", "m").label("Medium").disabled(true))
                .item(RadioItem::new("l", "l").label("Large"))
                .on_change(move |value, _, cx| {
                    let value = value.clone();
                    changes.set(changes.get() + 1);
                    view.update(cx, |this, cx| {
                        this.value = value;
                        cx.notify();
                    })
                })
        }
    }

    fn frames(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| window.simulate_next_frame(cx));
        }
        cx.run_until_parked();
    }

    /// One frame shows the group, and one frame shows a change.
    #[gpui_kit::test]
    fn a_change_draws_one_frame(cx: &mut TestAppContext) {
        cx.update(super::super::theme::init);
        let renders = Rc::new(Cell::new(0));
        let counter = renders.clone();
        let (view, cx) = cx.add_window_view(move |_, _| Probe {
            value: "s".into(),
            renders: counter,
            changes: Rc::default(),
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        let shown = renders.get();
        frames(cx);
        assert_eq!(renders.get(), shown, "nothing changed since it showed");
        cx.simulate_keystrokes("tab");
        frames(cx);
        let before = renders.get();
        cx.simulate_keystrokes("down");
        frames(cx);
        assert_eq!(view.read_with(cx, |this, _| this.value.clone()), "l");
        assert_eq!(renders.get(), before + 1);
    }

    /// A key that lands on the option already chosen is not a change.
    #[gpui_kit::test]
    fn a_key_that_stays_on_the_chosen_option_reports_nothing(cx: &mut TestAppContext) {
        cx.update(super::super::theme::init);
        let changes = Rc::new(Cell::new(0));
        let (view, cx) = cx.add_window_view({
            let changes = changes.clone();
            move |_, _| Probe {
                value: "s".into(),
                renders: Rc::default(),
                changes,
            }
        });
        cx.update(|window, _| window.activate_window());
        cx.simulate_keystrokes("tab");
        frames(cx);
        cx.simulate_keystrokes("home");
        frames(cx);
        assert_eq!(changes.get(), 0, "Home on the first, chosen option");
        cx.simulate_keystrokes("end");
        frames(cx);
        assert_eq!(view.read_with(cx, |this, _| this.value.clone()), "l");
        assert_eq!(changes.get(), 1);
        cx.simulate_keystrokes("end");
        frames(cx);
        assert_eq!(changes.get(), 1, "End on the last, chosen option");
    }

    /// A description is read after the label, which stays the name.
    #[gpui_kit::test]
    fn a_description_describes_its_option(cx: &mut TestAppContext) {
        struct Plans;
        impl Render for Plans {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().w(gpui_kit::px(200.)).child(
                    RadioGroup::new("plan").item(
                        RadioItem::new("team", "team")
                            .label("Team")
                            .description("Up to ten people."),
                    ),
                )
            }
        }
        cx.update(super::super::theme::init);
        let (_, cx) = cx.add_window_view(|_, _| Plans);
        cx.simulate_accessibility_activation();
        frames(cx);
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        let tree = cx
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on");
        for part in ["\"Team\"", "\"Up to ten people.\""] {
            assert!(tree.contains(part), "{part} in {tree}");
        }
    }

    /// The group is one Tab stop, and says how many options it holds.
    #[gpui_kit::test]
    fn the_group_is_one_stop_and_knows_its_size(cx: &mut TestAppContext) {
        cx.update(super::super::theme::init);
        let (_, cx) = cx.add_window_view(|_, _| Probe {
            value: "l".into(),
            renders: Rc::default(),
            changes: Rc::default(),
        });
        cx.simulate_accessibility_activation();
        frames(cx);
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        let tree = cx
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("accessibility is on");
        for part in [
            "\"role\": \"RadioGroup\"",
            "\"size_of_set\": 3",
            "\"position_in_set\": 2",
            "\"tab_stop_count\": 1",
        ] {
            assert!(tree.contains(part), "{part} in {tree}");
        }
    }
}
