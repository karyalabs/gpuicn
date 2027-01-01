use crate::*;
use gpuicn::combobox::combobox;

fn countries() -> [SelectItem; 5] {
    [
        SelectItem::new("br", "Brazil"),
        SelectItem::new("in", "India"),
        SelectItem::new("jp", "Japan"),
        SelectItem::new("ke", "Kenya"),
        SelectItem::new("no", "Norway"),
    ]
}

/// Empty
///
/// With no value, the placeholder shows. Type to filter the list.
pub(crate) fn empty(
    _view: &Showcase,
    window: &mut Window,
    cx: &mut Context<Showcase>,
) -> impl IntoElement {
    let state = window.use_keyed_state("empty.state", cx, |window, cx| {
        SelectState::new(countries(), window, cx)
    });
    combobox(&state)
        .aria_label("Country")
        .placeholder("Search countries…")
        .w(px(240.))
}

/// Disabled
///
/// A disabled combobox shows its value but takes no input.
pub(crate) fn disabled(
    _view: &Showcase,
    window: &mut Window,
    cx: &mut Context<Showcase>,
) -> impl IntoElement {
    let state = window.use_keyed_state("off.state", cx, |window, cx| {
        let mut state = SelectState::new(countries(), window, cx);
        state.set_value(Some("jp".into()), window, cx);
        state
    });
    combobox(&state)
        .aria_label("Country")
        .disabled(true)
        .w(px(240.))
}

/// Multiple
///
/// With `multiple`, each pick becomes a removable chip and the list stays
/// open for the next one. Backspace in the empty search removes the last
/// pick.
pub(crate) fn multiple(
    _view: &Showcase,
    window: &mut Window,
    cx: &mut Context<Showcase>,
) -> impl IntoElement {
    let state = window.use_keyed_state("multiple.state", cx, |window, cx| {
        let mut state = SelectState::new(countries(), window, cx).multiple(true);
        state.set_values(["in".into(), "no".into()], cx);
        state
    });
    combobox(&state)
        .aria_label("Countries")
        .placeholder("Add a country…")
        .w(px(320.))
}

/// Grouped
///
/// `set_groups` lists options under headings. A heading hides while the
/// search leaves it nothing to list.
pub(crate) fn grouped(
    _view: &Showcase,
    window: &mut Window,
    cx: &mut Context<Showcase>,
) -> impl IntoElement {
    let state = window.use_keyed_state("grouped.state", cx, |window, cx| {
        let [brazil, india, japan, kenya, norway] = countries();
        let mut state = SelectState::new([], window, cx);
        state.set_groups(
            [
                ("Africa", vec![kenya]),
                ("Americas", vec![brazil]),
                ("Asia", vec![india, japan]),
                ("Europe", vec![norway]),
            ],
            cx,
        );
        state
    });
    combobox(&state)
        .aria_label("Country")
        .placeholder("Search countries…")
        .w(px(240.))
}
