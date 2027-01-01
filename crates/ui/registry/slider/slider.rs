//! A slider for one value or a range, using Kit state and pointer primitives.
use super::theme::{
    UiTheme, apply_style,
    primitives::{disabled, focus},
};
pub use gpui_kit::base::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit::base::{Slider as BaseSlider, SliderIndicator, SliderThumb, SliderTrack};
use gpui_kit::{
    AccessibleAction, App, AppContext as _, Axis, Context, DragMoveEvent, ElementId, Empty, Entity,
    EntityId, FocusHandle, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, Orientation, ParentElement as _, Render, RenderOnce, Rgba, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, accesskit::ActionData, div,
    linear_color_stop, linear_gradient, prelude::FluentBuilder as _, relative,
};

/// A drag along a range's track, which Kit follows only for a single value.
struct DragRange(EntityId);

impl Render for DragRange {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

#[derive(IntoElement)]
/// A Nova presentation of retained Kit slider state.
///
/// A state whose value is a pair, as in `default_value((20., 80.))`, is a
/// range: it has a thumb at each end, and each is a tab stop of its own. The
/// lower value comes first.
pub struct Slider {
    state: Entity<SliderState>,
    disabled: bool,
    label: Option<SharedString>,
    start_label: Option<SharedString>,
    axis: Axis,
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
            start_label: None,
            axis: Axis::Horizontal,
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
    /// Sets the accessible name of a range's first thumb, such as "Lowest
    /// price" beside an `aria_label` of "Highest price". Without it both
    /// thumbs have the same name.
    pub fn start_aria_label(mut self, value: impl Into<SharedString>) -> Self {
        self.start_label = Some(value.into());
        self
    }
    /// Stands the slider up, with its lowest value at the bottom. It is as
    /// tall as its container, and at least 40 spacing units.
    pub fn vertical(mut self) -> Self {
        self.axis = Axis::Vertical;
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
impl super::field::FieldControl for Slider {
    fn field_label_focus(&self, _: &App) -> Option<FocusHandle> {
        None
    }

    fn into_field_control(
        self,
        label: SharedString,
        disabled: bool,
        _invalid: bool,
    ) -> gpui_kit::AnyElement {
        let disabled = self.disabled || disabled;
        // A range names its thumbs apart.
        let label = self.label.clone().unwrap_or(label);
        self.aria_label(label).disabled(disabled).into_any_element()
    }
}
impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = UiTheme::read(cx).clone();
        let colors = theme.colors;
        let state = self.state.read(cx);
        let value = state.value();
        let (min, max, step) = (state.min_value(), state.max_value(), state.step_value());
        assert!(
            min.is_finite()
                && max.is_finite()
                && min < max
                && step.is_finite()
                && step > 0.
                && value.start().is_finite()
                && value.end().is_finite()
        );
        let range = value.is_range();
        // One value fills from the track's start.
        let percent = state.percentage();
        let axis = self.axis;
        let vertical = axis == Axis::Vertical;
        let gradient = self.gradient;
        let focus = focus_handle("slider-focus", &self.state, window, cx)
            .tab_stop(!self.disabled)
            .tab_index(if range { 1 } else { 0 });
        let start_focus = range.then(|| {
            focus_handle("slider-start", &self.state, window, cx).tab_stop(!self.disabled)
        });
        let keyboard = window.last_input_was_keyboard() && !self.disabled;

        let thumb = |start: bool, handle: &FocusHandle, window: &Window| {
            let at = relative(if start { percent.start } else { percent.end });
            // Centered on the track, which is taller under a gradient.
            let across = if gradient.is_empty() {
                -theme.space(1.)
            } else {
                -theme.space(0.25)
            };
            let focused = keyboard && handle.is_focused(window);
            let handle = handle.clone();
            SliderThumb::new(&self.state)
                .axis(axis)
                .start(start)
                .disabled(self.disabled)
                .absolute()
                .map(|thumb| {
                    if vertical {
                        thumb.bottom(at).mb(-theme.space(1.5)).left(across)
                    } else {
                        thumb.left(at).ml(-theme.space(1.5)).top(across)
                    }
                })
                .size(theme.space(3.))
                .rounded_full()
                .border_1()
                .border_color(colors.primary)
                .bg(colors.background)
                .map(|thumb| focus::shown(thumb, &theme, focused))
                .when(!self.disabled, |thumb| {
                    // In the capture phase, since Kit's thumb keeps the press
                    // from everything else.
                    thumb.capture_any_mouse_down(move |event, window, cx| {
                        if event.button == MouseButton::Left {
                            handle.focus(window, cx)
                        }
                    })
                })
        };
        let end = thumb(false, &focus, window);
        let start = start_focus.as_ref().map(|handle| {
            let change = |steps: f32| {
                let state = self.state.clone();
                move |window: &mut Window, cx: &mut App| {
                    state.update(cx, |state, cx| {
                        let delta = state.accessibility_step() * steps;
                        state.step_thumb(true, delta, window, cx)
                    })
                }
            };
            let (more, less) = (change(1.), change(-1.));
            let state = self.state.clone();
            let set = self.state.clone();
            thumb(true, handle, window)
                .role(Role::Slider)
                .when_some(self.start_label.or(self.label.clone()), |thumb, label| {
                    thumb.aria_label(label)
                })
                .aria_numeric_value(f64::from(value.start()))
                .aria_min_numeric_value(f64::from(min))
                .aria_max_numeric_value(f64::from(value.end()))
                .aria_numeric_value_step(f64::from(step))
                .aria_orientation(if vertical {
                    Orientation::Vertical
                } else {
                    Orientation::Horizontal
                })
                .when(!self.disabled, |thumb| {
                    thumb
                        .track_focus(handle)
                        .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                            more(window, cx)
                        })
                        .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                            less(window, cx)
                        })
                        .on_a11y_action(AccessibleAction::SetValue, move |data, window, cx| {
                            let Some(ActionData::NumericValue(target)) = data else {
                                return;
                            };
                            set.update(cx, |state, cx| {
                                let delta = *target as f32 - state.value().start();
                                if delta.is_finite() {
                                    state.step_thumb(true, delta, window, cx)
                                }
                            });
                        })
                        .on_key_down(move |event, window, cx| {
                            let Some(steps) = key_steps(event, max - min, step) else {
                                return;
                            };
                            // Kit's keys on the slider itself move the end.
                            cx.stop_propagation();
                            state.update(cx, |state, cx| {
                                state.step_thumb(true, steps * step, window, cx)
                            });
                        })
                })
        });
        // Where the thumbs meet, the one that still has room is on top: both
        // at the highest value, only the first can move.
        let first = percent.start <= 0.5;
        let (below, above) = if first { (start, None) } else { (None, start) };

        let press = self.state.clone();
        let end_focus = focus.clone();
        let track = SliderTrack::new(&self.state)
            .axis(axis)
            .disabled(self.disabled)
            .flex()
            .items_center()
            .justify_center()
            .size_full()
            .when_some(
                start_focus.filter(|_| !self.disabled),
                |mut track, focus| {
                    // A press moves the nearer thumb, and focus goes with it. A
                    // drag from there moves the thumb that has focus.
                    let dragged = self.state.clone();
                    let start_focus = focus.clone();
                    let drag = DragRange(self.state.entity_id());
                    track.interactivity().on_drag(drag, |drag, _, _, cx| {
                        cx.stop_propagation();
                        let id = drag.0;
                        cx.new(|_| DragRange(id))
                    });
                    let track =
                        track.on_drag_move(move |event: &DragMoveEvent<DragRange>, window, cx| {
                            if event.drag(cx).0 != dragged.entity_id() {
                                return;
                            }
                            let start = start_focus.is_focused(window);
                            dragged.update(cx, |state, cx| {
                                let at = event.event.position;
                                state.update_value_by_position(axis, at, start, window, cx)
                            });
                        });
                    track.on_mouse_down(
                        MouseButton::Left,
                        move |event: &MouseDownEvent, window, cx| {
                            let state = press.read(cx);
                            let (bounds, percent) = (state.bounds(), state.percentage());
                            let at = if vertical {
                                (bounds.bottom() - event.position.y) / bounds.size.height
                            } else {
                                (event.position.x - bounds.left()) / bounds.size.width
                            };
                            let start = at < (percent.start + percent.end) / 2.;
                            let pressed = if start { &focus } else { &end_focus };
                            pressed.focus(window, cx);
                            // The slider would take focus for its last thumb.
                            window.prevent_default();
                        },
                    )
                },
            )
            .child(
                SliderIndicator::new(&self.state)
                    .relative()
                    .map(|bar| {
                        let thickness = theme.space(if gradient.is_empty() { 1. } else { 2.5 });
                        if vertical {
                            bar.h_full().w(thickness)
                        } else {
                            bar.w_full().h(thickness)
                        }
                    })
                    .child(bar(&gradient, percent.clone(), vertical, &theme))
                    .children(below)
                    .child(end)
                    .children(above),
            );
        let root = BaseSlider::new(&self.state)
            .axis(axis)
            .disabled(self.disabled)
            .when_some(self.label, |root, label| root.accessibility_label(label))
            .relative()
            .map(|root| {
                if vertical {
                    root.h_full().min_h(theme.space(40.)).w(theme.space(5.))
                } else {
                    root.w_full().h(theme.space(5.))
                }
            })
            .flex()
            .items_center()
            .when(self.disabled, disabled::style)
            .when(!self.disabled, |root| {
                root.track_focus(&focus).cursor_pointer()
            })
            .child(track);
        let root = apply_style(root, &self.style);
        if range {
            // The thumbs' tab order is between themselves.
            div()
                .when(vertical, |group| group.h_full())
                .when(!vertical, |group| group.w_full())
                .tab_group()
                .child(root)
                .into_any_element()
        } else {
            root.into_any_element()
        }
    }
}

fn focus_handle(
    key: &'static str,
    state: &Entity<SliderState>,
    window: &mut Window,
    cx: &mut App,
) -> FocusHandle {
    let id = ElementId::from((key, state.entity_id()));
    let handle = window.use_keyed_state(id, cx, |_, cx| cx.focus_handle());
    handle.read(cx).clone()
}

/// How many steps a key moves a range's first thumb: the keys Kit's slider
/// has for the last one.
fn key_steps(event: &KeyDownEvent, range: f32, step: f32) -> Option<f32> {
    if event.keystroke.modifiers.modified() {
        return None;
    }
    Some(match event.keystroke.key.as_str() {
        "right" | "up" => 1.,
        "left" | "down" => -1.,
        "pageup" => 10.,
        "pagedown" => -10.,
        "home" => -range / step,
        "end" => range / step,
        _ => return None,
    })
}

/// The track: muted with its filled part, or the gradient.
fn bar(
    gradient: &[Rgba],
    percent: std::ops::Range<f32>,
    vertical: bool,
    theme: &UiTheme,
) -> gpui_kit::Div {
    let colors = theme.colors;
    let bar = div().relative().size_full().rounded_full();
    if gradient.is_empty() {
        let (from, length) = (
            relative(percent.start),
            relative(percent.end - percent.start),
        );
        let filled = div().absolute().rounded_full().bg(colors.primary);
        return bar.bg(colors.muted).child(if vertical {
            filled.w_full().bottom(from).h(length)
        } else {
            filled.h_full().left(from).w(length)
        });
    }
    let last = gradient.len() - 2;
    bar.flex()
        .when(vertical, |bar| bar.flex_col_reverse())
        .overflow_hidden()
        .border_1()
        .border_color(colors.border)
        .children(gradient.windows(2).enumerate().map(|(index, pair)| {
            // A clip is square, so the end segments round themselves.
            div()
                .flex_1()
                .map(|part| match vertical {
                    true => part
                        .w_full()
                        .when(index == 0, |part| part.rounded_b_full())
                        .when(index == last, |part| part.rounded_t_full()),
                    false => part
                        .h_full()
                        .when(index == 0, |part| part.rounded_l_full())
                        .when(index == last, |part| part.rounded_r_full()),
                })
                .bg(linear_gradient(
                    if vertical { 0. } else { 90. },
                    linear_color_stop(pair[0], 0.),
                    linear_color_stop(pair[1], 1.),
                ))
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{Modifiers, TestAppContext, VisualTestContext, point, px};

    struct Probe(Entity<SliderState>);
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(300.)).child(Slider::new(&self.0))
        }
    }

    fn open(
        value: impl Into<SliderValue>,
        cx: &mut TestAppContext,
    ) -> (Entity<SliderState>, &mut VisualTestContext) {
        cx.update(super::super::theme::init);
        let value = value.into();
        let (view, cx) = cx.add_window_view(|_, cx| {
            Probe(cx.new(|_| SliderState::new().step(10.).default_value(value)))
        });
        let state = view.read_with(cx, |probe, _| probe.0.clone());
        for _ in 0..2 {
            cx.update(|window, cx| {
                window.activate_window();
                window.draw(cx).clear(cx);
            });
        }
        (state, cx)
    }

    #[gpui_kit::test]
    fn a_pressed_thumb_takes_the_next_key(cx: &mut TestAppContext) {
        let (state, cx) = open((20., 80.), cx);
        cx.simulate_keystrokes("tab tab");
        cx.simulate_click(point(px(60.), px(10.)), Modifiers::default());
        cx.simulate_keystrokes("right");
        state.read_with(cx, |state, _| {
            assert_eq!(state.value(), SliderValue::Range(30., 80.))
        });
    }

    #[gpui_kit::test]
    fn a_single_thumb_takes_focus_from_a_press(cx: &mut TestAppContext) {
        let (state, cx) = open(20., cx);
        cx.simulate_click(point(px(60.), px(10.)), Modifiers::default());
        cx.simulate_keystrokes("right");
        state.read_with(cx, |state, _| {
            assert_eq!(state.value(), SliderValue::Single(30.))
        });
    }

    #[gpui_kit::test]
    fn a_press_on_a_range_keeps_dragging(cx: &mut TestAppContext) {
        let (state, cx) = open((20., 80.), cx);
        for (from, to, expected) in [(180., 210., (20., 70.)), (90., 30., (10., 70.))] {
            let at = |x: f32| point(px(x), px(10.));
            cx.simulate_mouse_down(at(from), MouseButton::Left, Modifiers::default());
            for x in [(from + to) / 2., to] {
                cx.simulate_mouse_move(at(x), MouseButton::Left, Modifiers::default());
            }
            cx.simulate_mouse_up(at(to), MouseButton::Left, Modifiers::default());
            state.read_with(cx, |state, _| {
                assert_eq!(state.value(), SliderValue::Range(expected.0, expected.1))
            });
        }
    }
}
