//! Single-value slider using Kit state and pointer primitives.
use super::theme::{
    UiTheme, apply_style,
    primitives::{disabled, focus},
};
pub use gpui_kit::base::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit::base::{Slider as BaseSlider, SliderIndicator, SliderThumb, SliderTrack};
use gpui_kit::{
    App, ElementId, Entity, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    RenderOnce, Rgba, SharedString, StyleRefinement, Styled, Window, div, linear_color_stop,
    linear_gradient, prelude::FluentBuilder as _, relative,
};

#[derive(IntoElement)]
/// A Nova presentation of retained Kit slider state.
pub struct Slider {
    state: Entity<SliderState>,
    disabled: bool,
    label: Option<SharedString>,
    gradient: Vec<Rgba>,
    style: StyleRefinement,
}
impl Slider {
    /// Creates a Nova slider using the caller's retained Kit state.
    pub fn new(state: &Entity<SliderState>) -> Self {
        Self {
            state: state.clone(),
            disabled: false,
            label: None,
            gradient: Vec::new(),
            style: Default::default(),
        }
    }
    /// Disables interaction and applies the disabled appearance.
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
    /// Sets the accessible name of the control.
    pub fn aria_label(mut self, value: impl Into<SharedString>) -> Self {
        self.label = Some(value.into());
        self
    }
    /// Paints the whole track with `stops`, evenly spaced from the start to
    /// the end, in place of the filled range, and makes it taller to show
    /// them: a color slider, such as the Color Picker's hue. Needs at least
    /// two stops.
    pub fn gradient(mut self, stops: impl IntoIterator<Item = Rgba>) -> Self {
        self.gradient = stops.into_iter().collect();
        assert!(
            self.gradient.is_empty() || self.gradient.len() >= 2,
            "a slider gradient needs at least two stops"
        );
        self
    }
}
impl Styled for Slider {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = UiTheme::read(cx).clone();
        let colors = theme.colors;
        let state = self.state.read(cx);
        assert!(
            state.value().is_single(),
            "Slider expects single-value state"
        );
        let (min, max, step, value) = (
            state.min_value(),
            state.max_value(),
            state.step_value(),
            state.value().end(),
        );
        assert!(
            min.is_finite()
                && max.is_finite()
                && min < max
                && step.is_finite()
                && step > 0.
                && value.is_finite()
        );
        let percent = state.percentage().end;
        let gradient = self.gradient;
        let focus = window
            .use_keyed_state(
                ElementId::from(("slider-focus", self.state.entity_id())),
                cx,
                |_, cx| cx.focus_handle(),
            )
            .read(cx)
            .clone()
            .tab_stop(!self.disabled);
        let focused = focus.is_focused(window) && window.last_input_was_keyboard();
        let thumb_focus = focus.clone();
        let thumb = SliderThumb::new(&self.state)
            .disabled(self.disabled)
            .absolute()
            .left(relative(percent))
            .ml(-theme.space(1.5))
            .top(if gradient.is_empty() {
                -theme.space(1.)
            } else {
                -theme.space(0.25)
            })
            .size(theme.space(3.))
            .rounded_full()
            .border_1()
            .border_color(colors.primary)
            .bg(colors.background)
            .map(|thumb| focus::shown(thumb, &theme, focused && !self.disabled))
            .when(!self.disabled, |t| {
                t.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    thumb_focus.focus(window, cx)
                })
            });
        let root = BaseSlider::new(&self.state)
            .disabled(self.disabled)
            .when_some(self.label, |root, label| root.accessibility_label(label))
            .relative()
            .w_full()
            .h(theme.space(5.))
            .flex()
            .items_center()
            .when(self.disabled, disabled::style)
            .when(!self.disabled, |root| {
                root.track_focus(&focus).cursor_pointer()
            })
            .child(
                SliderTrack::new(&self.state)
                    .disabled(self.disabled)
                    .relative()
                    .w_full()
                    .h(theme.space(if gradient.is_empty() { 1. } else { 2.5 }))
                    .child(
                        SliderIndicator::new(&self.state)
                            .relative()
                            .w_full()
                            .h_full()
                            .rounded_full()
                            .when(gradient.is_empty(), |bar| {
                                bar.bg(colors.muted).child(
                                    div()
                                        .h_full()
                                        .w(relative(percent))
                                        .rounded_full()
                                        .bg(colors.primary),
                                )
                            })
                            .when(!gradient.is_empty(), |bar| {
                                bar.flex()
                                    .overflow_hidden()
                                    .border_1()
                                    .border_color(colors.border)
                                    .children(gradient.windows(2).enumerate().map(
                                        |(index, pair)| {
                                            // A clip is square, so the end
                                            // segments round themselves.
                                            div()
                                                .h_full()
                                                .flex_1()
                                                .when(index == 0, |d| d.rounded_l_full())
                                                .when(index + 2 == gradient.len(), |d| {
                                                    d.rounded_r_full()
                                                })
                                                .bg(linear_gradient(
                                                    90.,
                                                    linear_color_stop(pair[0], 0.),
                                                    linear_color_stop(pair[1], 1.),
                                                ))
                                        },
                                    ))
                            }),
                    )
                    .child(thumb),
            );
        apply_style(root, &self.style)
    }
}
