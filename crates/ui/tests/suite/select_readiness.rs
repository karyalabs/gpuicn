//! Select state synchronization checks for edit-existing-record flows.

use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, Render, SharedString, Styled, TestAppContext,
    VisualTestContext, Window, px,
};
use gpuicn::select::{Select, SelectItem, SelectState};

struct PickerView {
    state: Entity<SelectState>,
    picker: fn(&Entity<SelectState>) -> Select,
}

impl Render for PickerView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        (self.picker)(&self.state).aria_label("Fruit").w(px(240.))
    }
}

fn picker<'a>(
    cx: &'a mut TestAppContext,
    picker: fn(&Entity<SelectState>) -> Select,
    value: &'static str,
) -> (Entity<PickerView>, &'a mut VisualTestContext) {
    cx.update(gpuicn::init);
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| {
            SelectState::new(
                [
                    SelectItem::new("apple", "Apple"),
                    SelectItem::new("pear", "Pear"),
                ],
                window,
                cx,
            )
        });
        state.update(cx, |state, cx| {
            state.set_value(Some(SharedString::from(value.to_owned())), window, cx)
        });
        PickerView { state, picker }
    });
    cx.update(|window, cx| {
        window.activate_window();
        window.draw(cx).clear(cx);
    });
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (view, cx)
}

fn set(view: &Entity<PickerView>, value: Option<&'static str>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let state = view.read(cx).state.clone();
        state.update(cx, |state, cx| {
            state.set_value(value.map(SharedString::from), window, cx)
        });
    });
}

/// The closed picker holds `value` and shows `text`.
fn assert_shows(
    view: &Entity<PickerView>,
    value: Option<&str>,
    text: &str,
    cx: &mut VisualTestContext,
) {
    cx.update(|_, cx| {
        let state = view.read(cx).state.read(cx);
        assert_eq!(state.value().map(|value| value.as_ref()), value);
        assert_eq!(state.input().read(cx).value().as_ref(), text);
        assert!(!state.is_open());
    });
}

#[gpui_kit::test]
fn combobox_syncs_prefill_programmatic_changes_and_reset(cx: &mut TestAppContext) {
    let (view, cx) = picker(cx, gpuicn::combobox::combobox, "pear");
    assert_shows(&view, Some("pear"), "Pear", cx);
    for (value, text) in [(Some("apple"), "Apple"), (None, ""), (Some("pear"), "Pear")] {
        set(&view, value, cx);
        assert_shows(&view, value, text, cx);
    }
}

#[gpui_kit::test]
fn autocomplete_preserves_free_text_across_prefill_changes_and_reset(cx: &mut TestAppContext) {
    let (view, cx) = picker(cx, gpuicn::autocomplete::autocomplete, "dragonfruit");
    assert_shows(&view, Some("dragonfruit"), "dragonfruit", cx);
    for (value, text) in [
        (Some("lychee"), "lychee"),
        (None, ""),
        (Some("pear"), "Pear"),
    ] {
        set(&view, value, cx);
        cx.run_until_parked();
        assert_shows(&view, value, text, cx);
    }
}
