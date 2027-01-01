//! Shared Field configuration checks for mixed control composition.

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, IntoElement,
    ParentElement as _, Render, Role, SharedString, Styled as _, TestAppContext, Window, div, px,
    test::TestQueryExt as _,
};
use gpuicn::{
    checkbox::Checkbox,
    checkbox_group::{CheckboxGroup, CheckboxGroupItem},
    field::{Field, FieldControl},
    otp_field::OtpField,
    radio_group::{RadioGroup, RadioItem},
    slider::Slider,
    switch::Switch,
};

type AppliedField = (String, bool, bool);

struct ProbeControl {
    focus: FocusHandle,
    applied: Rc<RefCell<Option<AppliedField>>>,
}

impl FieldControl for ProbeControl {
    fn field_focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }

    fn into_field_control(self, label: SharedString, disabled: bool, invalid: bool) -> AnyElement {
        *self.applied.borrow_mut() = Some((label.to_string(), disabled, invalid));
        div().into_any_element()
    }
}

struct ProbeView {
    focus: FocusHandle,
    applied: Rc<RefCell<Option<AppliedField>>>,
}

impl Render for ProbeView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Field::from_control(
            "mixed-field",
            ProbeControl {
                focus: self.focus.clone(),
                applied: self.applied.clone(),
            },
        )
        .label("Quantity")
        .required(true)
        .disabled(true)
        .error("Enter a quantity.")
    }
}

#[gpui_kit::test]
fn field_applies_shared_state_to_composed_controls(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let applied = Rc::new(RefCell::new(None));
    let captured = applied.clone();
    let (_, visual) = cx.add_window_view(move |_, cx| ProbeView {
        focus: cx.focus_handle(),
        applied,
    });
    visual.update(|window, cx| window.draw(cx).clear(cx));

    assert_eq!(
        captured.borrow().as_ref(),
        Some(&("Quantity (required)".into(), true, true))
    );
}

struct Choices {
    on: bool,
    code: Entity<gpuicn::otp_field::OtpState>,
    volume: Entity<gpuicn::slider::SliderState>,
}

impl Render for Choices {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let switch = Switch::new("sync").checked(self.on);
        div()
            .child(
                Field::from_control(
                    "sync-field",
                    switch.on_change(cx.listener(|this, on: &bool, _, cx| {
                        this.on = *on;
                        cx.notify();
                    })),
                )
                .label("Sync theme")
                .description("Follow the system."),
            )
            .child(
                Field::from_control("code-field", OtpField::new(&self.code))
                    .label("Code")
                    .error("That code has expired."),
            )
            .child(
                Field::from_control("volume-field", Slider::new(&self.volume))
                    .label("Volume")
                    .disabled(true),
            )
            .child(
                Field::from_control(
                    "days-field",
                    CheckboxGroup::new("days")
                        .item(CheckboxGroupItem::new("mon", "mon").label("Mon")),
                )
                .label("Days"),
            )
    }
}

/// A switch, a code, a slider and a checkbox group take a field's label,
/// error and disabled state; a press on the label turns a switch over and
/// puts the caret in a code.
#[gpui_kit::test]
fn field_names_choice_controls_and_forwards_presses_on_its_label(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let (view, cx) = cx.add_window_view(|window, cx| Choices {
        on: false,
        code: cx.new(|cx| gpuicn::otp_field::OtpState::new(6, window, cx)),
        volume: cx.new(|_| gpuicn::slider::SliderState::new()),
    });
    cx.update(|window, cx| {
        window.activate_window();
        window.draw(cx).clear(cx);
    });
    cx.update(|window, _| {
        let nodes = gpui_kit::base::test_support::snapshots(window);
        let slider = nodes.iter().find(|node| node.role() == Some(Role::Slider));
        assert_eq!(slider.unwrap().label(), Some("Volume"));
        assert_eq!(slider.unwrap().disabled(), Some(true));
        let code = nodes.iter().find(|node| node.label() == Some("Code"));
        assert_eq!(code.unwrap().description(), Some("Invalid value"));
        assert!(nodes.iter().any(|node| node.role() == Some(Role::Switch) && node.label() == Some("Sync theme")));
    });
    // The switch is 32px wide and its label starts 12px after it.
    cx.simulate_click(gpui_kit::point(px(70.), px(8.)), Default::default());
    view.update(cx, |this, _| assert!(this.on));
    let code_label = cx.update(|window, _| {
        let code = window.find_by_label("Code").bounds();
        gpui_kit::point(code.origin.x + px(4.), code.origin.y - px(14.))
    });
    cx.simulate_click(code_label, Default::default());
    cx.update(|window, cx| {
        let code = view.read(cx).code.clone();
        assert!(code.read(cx).focus_handle(cx).is_focused(window));
    });
}

struct Form {
    checked: bool,
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        div()
            .flex()
            .flex_col()
            .child(
                Field::from_control(
                    "notify",
                    Checkbox::new("notify-box").checked(self.checked).on_change(
                        move |next, _, cx| {
                            view.update(cx, |form, cx| {
                                form.checked = *next;
                                cx.notify()
                            })
                        },
                    ),
                )
                .label("Notify the channel")
                .error("Pick at least one option."),
            )
            .child(
                Field::from_control(
                    "size",
                    RadioGroup::new("size-group")
                        .item(RadioItem::new("s", "s").label("Small"))
                        .item(RadioItem::new("l", "l").label("Large")),
                )
                .label("Size")
                .description("Applies to new posts."),
            )
    }
}

#[gpui_kit::test]
fn checkboxes_and_radio_groups_take_the_field_label_and_note(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let (view, cx) = cx.add_window_view(|_, _| Form { checked: false });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let checkbox = cx.update(|window, _| {
        window.find_by_label("Small");
        window.find_by_label("Notify the channel")
    });
    let bounds = checkbox.bounds();
    // The label sits on the checkbox's row, after it.
    let on_label = gpui_kit::point(bounds.right() + px(40.), bounds.center().y);
    cx.simulate_click(on_label, gpui_kit::Modifiers::default());
    cx.update(|_, cx| {
        assert!(
            view.read(cx).checked,
            "a click on the label toggles the box"
        )
    });
}
