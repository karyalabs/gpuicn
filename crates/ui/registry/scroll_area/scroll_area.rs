//! Native scrolling with Nova-styled GPUI Kit scrollbars.

use super::theme::UiTheme;
use gpui_kit::base::{Scrollbar, ScrollbarHandle, ScrollbarMode};
use gpui_kit::{
    Along, AnyElement, App, Axis, ElementId, InteractiveElement as _, IntoElement, ParentElement,
    RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled, Window,
    div, prelude::FluentBuilder as _, px,
};

/// Overlay on a relative container holding a list or scroll viewport.
pub fn scroll_area_scrollbar_for<H: ScrollbarHandle + Clone>(
    id: impl Into<ElementId>,
    target: &H,
    cx: &App,
) -> Scrollbar {
    let t = UiTheme::read(cx);
    Scrollbar::vertical(target)
        .id(id)
        .mode(ScrollbarMode::Scrolling)
        .styles(|styles| {
            styles
                // No rail: the thumb floats over content in every state.
                .track(|style| style.width(t.space(2.5)).bg(gpui_kit::transparent_black()))
                .track_hover(|style| style.bg(gpui_kit::transparent_black()))
                .track_active(|style| {
                    style
                        .bg(gpui_kit::transparent_black())
                        .border_color(gpui_kit::transparent_black())
                })
                .thumb(|style| {
                    style
                        .bg(t.colors.border)
                        .width(t.space(2.))
                        .inset(px(1.))
                        .radius(t.space(1.))
                })
                .thumb_hover(|style| style.bg(t.colors.muted_foreground.opacity(0.72)))
        })
}

#[derive(IntoElement)]
/// A native scroll viewport with a Nova-styled Kit scrollbar.
pub struct ScrollArea {
    id: ElementId,
    style: gpui_kit::StyleRefinement,
    label: Option<SharedString>,
    axis: Axis,
    scroll: Option<ScrollHandle>,
    children: Vec<AnyElement>,
}
impl ScrollArea {
    /// Creates a `ScrollArea` with a stable caller-owned ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: Default::default(),
            label: None,
            axis: Axis::Vertical,
            scroll: None,
            children: vec![],
        }
    }
    /// Sets the accessible name of the control.
    pub fn aria_label(mut self, value: impl Into<SharedString>) -> Self {
        self.label = Some(value.into());
        self
    }
    /// Shares the scroll position with the caller, for example to scroll a
    /// focused row into view. Without it the area keeps one per ID.
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.scroll = Some(handle.clone());
        self
    }
    /// Selects horizontal or vertical layout and keyboard navigation.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }
}
impl ParentElement for ScrollArea {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(children);
    }
}
impl Styled for ScrollArea {
    fn style(&mut self) -> &mut gpui_kit::StyleRefinement {
        &mut self.style
    }
}
impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = UiTheme::read(cx).clone();
        let handle = match self.scroll.clone() {
            Some(handle) => handle,
            None => window
                .use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone(),
        };
        let keyboard = handle.clone();
        // Repaint only the view that renders this area, so an app's other
        // cached views are reused.
        let view = window.current_view();
        let axis = self.axis;
        let viewport = div()
            .id("viewport")
            .role(Role::ScrollView)
            .focusable()
            .size_full()
            .track_scroll(&handle)
            .when(axis == Axis::Vertical, |viewport| {
                viewport.overflow_y_scroll()
            })
            .when(axis == Axis::Horizontal, |viewport| {
                // In a row the content keeps its own width; a block would
                // give it the area's, with nothing left to scroll.
                viewport.flex().items_start().overflow_x_scroll()
            })
            .when_some(self.label, |viewport, label| viewport.aria_label(label))
            .on_key_down(move |event, _, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let mut offset = keyboard.offset();
                let max = keyboard.max_offset().along(axis);
                let page = keyboard.bounds().size.along(axis);
                let value = if axis == Axis::Vertical {
                    &mut offset.y
                } else {
                    &mut offset.x
                };
                *value = match event.keystroke.key.as_str() {
                    "up" if axis == Axis::Vertical => *value + px(32.),
                    "down" if axis == Axis::Vertical => *value - px(32.),
                    "left" if axis == Axis::Horizontal => *value + px(32.),
                    "right" if axis == Axis::Horizontal => *value - px(32.),
                    "pageup" => *value + page,
                    "pagedown" => *value - page,
                    "home" => px(0.),
                    "end" => -max,
                    _ => return,
                };
                *value = (*value).clamp(-max.max(px(0.)), px(0.));
                keyboard.set_offset(offset);
                cx.notify(view);
                cx.stop_propagation();
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .min_w_full()
                    .children(self.children),
            );
        let scrollbar = scroll_area_scrollbar_for("scrollbar", &handle, cx).axis(axis);
        let root = div()
            .id(self.id)
            .relative()
            .min_h_0()
            .min_w_0()
            .font_family(t.fonts.body)
            .text_color(t.colors.foreground)
            .child(viewport)
            .child(scrollbar);
        super::theme::apply_style(root, &self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{Context, Render, TestAppContext, point, size};

    struct Albums(ScrollHandle);

    impl Render for Albums {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            ScrollArea::new("albums")
                .axis(Axis::Horizontal)
                .track_scroll(&self.0)
                .w(px(240.))
                .h(px(40.))
                .child(
                    div()
                        .flex()
                        .children((0..9).map(|_| div().flex_none().size(px(100.)))),
                )
        }
    }

    #[gpui_kit::test]
    fn a_row_wider_than_the_area_scrolls_to_its_end(cx: &mut TestAppContext) {
        cx.update(super::super::theme::init);
        let handle = ScrollHandle::new();
        let (_, cx) = cx.add_window_view(|_, _| Albums(handle.clone()));
        cx.simulate_resize(size(px(800.), px(600.)));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(handle.max_offset().x, px(660.));
        cx.simulate_event(gpui_kit::ScrollEvent {
            position: point(px(120.), px(20.)),
            delta: gpui_kit::ScrollDelta::Pixels(point(px(-900.), px(0.))),
            ..Default::default()
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(handle.offset().x, px(-660.));
    }
}
