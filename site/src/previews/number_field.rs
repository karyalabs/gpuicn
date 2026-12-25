use crate::*;

impl Showcase {
    pub(crate) fn number_field_preview(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = window.use_keyed_state("quantity", cx, |window, cx| {
            InputState::new(window, cx)
                .default_value("3")
                .min(0.)
                .max(20.)
                .step(1.)
        });
        NumberField::new(&state).aria_label("Quantity").w(px(200.))
    }
}
