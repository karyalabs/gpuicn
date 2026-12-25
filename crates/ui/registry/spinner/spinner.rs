//! Nova-styled loading spinner.

use gpui_icons::{LucideIcon, lucide};
use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Rgba,
    Role, SharedString, StatefulInteractiveElement as _, Styled, TimedTransformation,
    Transformation, Window, div, percentage,
};

use super::theme::{LOOP_STEPS_PER_SECOND, UiTheme};

/// One full turn of the spinner, matching Tailwind's `animate-spin`.
const TURN: std::time::Duration = std::time::Duration::from_secs(1);

/// A rotating loader icon announced as a status.
#[derive(IntoElement)]
pub struct Spinner {
    style: gpui_kit::StyleRefinement,
    id: ElementId,
    label: Option<SharedString>,
    color: Option<Rgba>,
}

impl Spinner {
    /// Creates a `Spinner` with a stable caller-owned ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            style: gpui_kit::StyleRefinement::default(),
            id: id.into(),
            label: None,
            color: None,
        }
    }

    /// Sets the accessible status text. Defaults to "Loading".
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the icon color. Defaults to the muted foreground.
    pub fn color(mut self, color: impl Into<Rgba>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl RenderOnce for Spinner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = UiTheme::read(cx).clone();
        let icon = lucide(LucideIcon::LoaderCircle)
            .size_full()
            .text_color(self.color.unwrap_or(theme.colors.muted_foreground));
        // Stepped, not per frame: a spinner can show for minutes.
        let icon = if theme.motion.reduced || cx.reduce_motion() {
            icon
        } else if window.is_window_active() {
            // GPUI turns the icon in the frame it already has, without building this
            // view again, and not while the icon is clipped away.
            icon.with_timed_transformation(
                TimedTransformation::rotation(TURN, Transformation::default())
                    .with_max_fps(LOOP_STEPS_PER_SECOND as f32),
            )
        } else {
            let turn = super::theme::loop_phase(TURN, window, cx);
            icon.with_transformation(Transformation::rotate(percentage(turn)))
        };
        let root =
            div()
                .id(self.id)
                .role(Role::Status)
                .aria_label(self.label.unwrap_or_else(|| {
                    super::theme::locale::text(cx, super::theme::UiText::Loading)
                }))
                .size(theme.space(4.))
                .flex_shrink_0()
                .child(icon);
        super::theme::apply_style(root, &self.style)
    }
}

impl Styled for Spinner {
    fn style(&mut self) -> &mut gpui_kit::StyleRefinement {
        &mut self.style
    }
}
