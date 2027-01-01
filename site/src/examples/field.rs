use crate::*;

/// Required
///
/// `required` marks the label. The field wires the label and the description to the control.
pub(crate) fn required(
    _view: &Showcase,
    window: &mut Window,
    cx: &mut Context<Showcase>,
) -> impl IntoElement {
    let name = demo_input("required.name", "", "Ada Lovelace", window, cx);
    div().w_full().max_w(px(300.)).child(
        Field::new("required.field", &name)
            .label("Full name")
            .description("As it appears on your passport.")
            .required(true),
    )
}

/// With an error
///
/// An error replaces the description and marks the control invalid.
pub(crate) fn with_an_error(
    _view: &Showcase,
    window: &mut Window,
    cx: &mut Context<Showcase>,
) -> impl IntoElement {
    let handle = demo_input("error.handle", "ada lovelace", "", window, cx);
    div().w_full().max_w(px(300.)).child(
        Field::new("error.field", &handle)
            .label("Username")
            .error("Usernames cannot contain spaces."),
    )
}

/// Horizontal
///
/// The label sits beside the control, which suits a checkbox.
pub(crate) fn horizontal(
    view: &Showcase,
    _window: &mut Window,
    cx: &mut Context<Showcase>,
) -> impl IntoElement {
    div().w_full().max_w(px(340.)).child(
        Field::from_control(
            "horizontal.field",
            Checkbox::new("horizontal.box")
                .checked(view.checked)
                .on_change(cx.listener(|view, checked: &bool, _, cx| {
                    view.checked = *checked;
                    cx.notify();
                })),
        )
        .orientation(FieldOrientation::Horizontal)
        .label("Share usage data")
        .description("Anonymous, and only crash counts."),
    )
}

/// Switch and code
///
/// A switch sits before its label, and a press on the label turns it over. A code takes the error's border.
pub(crate) fn switch_and_code(
    view: &Showcase,
    window: &mut Window,
    cx: &mut Context<Showcase>,
) -> impl IntoElement {
    let code = window.use_keyed_state("switch.code", cx, |window, cx| {
        let mut code = OtpState::new(6, window, cx);
        code.set_value("204815", window, cx);
        code
    });
    div()
        .w_full()
        .max_w(px(300.))
        .flex()
        .flex_col()
        .gap(px(20.))
        .child(
            Field::from_control(
                "switch.field",
                Switch::new("switch.box")
                    .checked(view.checked)
                    .on_change(cx.listener(|view, checked: &bool, _, cx| {
                        view.checked = *checked;
                        cx.notify();
                    })),
            )
            .label("Two-step sign-in")
            .description("Ask for a code on a new computer."),
        )
        .child(
            Field::from_control("code.field", OtpField::new(&code))
                .label("Code")
                .error("That code has expired."),
        )
}
