//! Native scrolling with Nova-styled GPUI Kit scrollbars.

use super::theme::UiTheme;
use gpui_kit::base::{Scrollbar, ScrollbarHandle, ScrollbarMode};
use gpui_kit::{
    Along, AnyElement, App, AvailableSpace, Axis, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, InteractiveElement as _, IntoElement, LayoutId, ParentElement, Pixels,
    RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, Style, Styled,
    Window, div, point, prelude::FluentBuilder as _, px, relative, size,
};
use std::{ops::Range, rc::Rc};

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

type RowId = Rc<dyn Fn(usize, &mut App) -> ElementId>;
type RowRender = Rc<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;

/// How many rows are drawn past each edge of the visible part, and around
/// the row with the keyboard, so the arrow keys have a next row to go to.
const OVERSCAN: usize = 3;

/// A column of rows of one height that builds only the ones in view, for
/// long lists that share a scroll viewport with other content, such as the
/// groups of a sidebar. A list with a viewport of its own is a
/// `VirtualList` instead.
///
/// It takes the height of all its rows and the full width of its parent, so
/// the scrollbar and what comes after it stay where they would be. Put it
/// anywhere in a [`ScrollArea`], a `Sidebar` or another clipping parent.
///
/// Some rows are drawn out of view too: the first and the last, the one that
/// has or last had keyboard focus and its neighbors, so Tab, the arrows, Home
/// and End still reach them, and those named by [`RowsInView::keep`]. While
/// assistive technology is reading the window every row is drawn, so it can
/// list them all.
pub struct RowsInView {
    id: ElementId,
    count: usize,
    row_height: Pixels,
    keep: Vec<usize>,
    row_id: RowId,
    render: RowRender,
}

impl RowsInView {
    /// Creates a column of `count` rows, each `row_height` tall whatever its
    /// content, rounded to whole device pixels. `row_id` names the row at an
    /// index, so the one with the keyboard is found again when rows move;
    /// `render` draws it. Both see the application as it is when the frame is
    /// laid out.
    pub fn new<E: IntoElement>(
        id: impl Into<ElementId>,
        count: usize,
        row_height: Pixels,
        row_id: impl Fn(usize, &mut App) -> ElementId + 'static,
        render: impl Fn(usize, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            count,
            row_height,
            keep: Vec::new(),
            row_id: Rc::new(row_id),
            render: Rc::new(move |index, window, cx| render(index, window, cx).into_any_element()),
        }
    }
    /// Draws these rows wherever they are, such as the selected one, which
    /// Tab goes to.
    pub fn keep(mut self, rows: impl IntoIterator<Item = usize>) -> Self {
        self.keep.extend(rows);
        self
    }

    /// Where the row last seen with the keyboard is now, if it still exists.
    fn find(&self, (index, id): (usize, ElementId), cx: &mut App) -> Option<(usize, ElementId)> {
        let mut is_row = |index: usize| (self.row_id)(index, cx) == id;
        let index = if index < self.count && is_row(index) {
            index
        } else {
            (0..self.count).find(|&index| is_row(index))?
        };
        Some((index, id))
    }
}

/// The rows from `top`, `height` each, that `view` shows some of.
fn rows_between(count: usize, height: Pixels, top: Pixels, view: Range<Pixels>) -> Range<usize> {
    if height <= px(0.) || view.end <= view.start {
        return 0..0;
    }
    let row = |y: Pixels| ((y - top) / height).clamp(0., count as f32);
    row(view.start).floor() as usize..row(view.end).ceil() as usize
}

/// The rows to draw, in order: `visible` and those around it and around
/// `focused`, the ends, and `keep`.
fn rows_to_draw(
    count: usize,
    visible: Range<usize>,
    focused: Option<usize>,
    keep: &[usize],
) -> Vec<usize> {
    let around = |rows: Range<usize>| {
        rows.start.saturating_sub(OVERSCAN)..rows.end.saturating_add(OVERSCAN).min(count)
    };
    let mut rows: Vec<usize> = Vec::new();
    if !visible.is_empty() {
        rows.extend(around(visible));
    }
    if let Some(focused) = focused {
        rows.extend(around(focused..focused + 1));
    }
    rows.extend(keep.iter().copied().filter(|&index| index < count));
    if count > 0 {
        rows.extend([0, count - 1]);
    }
    rows.sort_unstable();
    rows.dedup();
    rows
}

impl Element for RowsInView {
    type RequestLayoutState = ();
    type PrepaintState = Vec<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        // Not part of the rows' paths, so a row keeps its state and focus
        // when it moves to another column.
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        // As GPUI rounds a laid out height, so the rows' edges stay sharp.
        let scale = window.scale_factor();
        self.row_height = px((f32::from(self.row_height) * scale).round() / scale);
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = (self.row_height * self.count as f32).into();
        style.flex_shrink = 0.;
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        // The row that has, or last had, the keyboard.
        let last_focused = window.use_keyed_state(self.id.clone(), cx, |_, _| None);
        let rows = if window.is_a11y_active() {
            (0..self.count).collect()
        } else {
            let view = window.content_mask().bounds;
            let visible = rows_between(
                self.count,
                self.row_height,
                bounds.top(),
                view.top()..view.bottom(),
            );
            let row = last_focused.update(cx, |row, _| row.take());
            let row = row.and_then(|row| self.find(row, cx));
            let focused = row.as_ref().map(|(index, _)| *index);
            last_focused.update(cx, |last, _| *last = row);
            rows_to_draw(self.count, visible, focused, &self.keep)
        };
        let available = size(bounds.size.width, self.row_height).map(AvailableSpace::Definite);
        rows.into_iter()
            .map(|index| {
                let mut row = div()
                    .w_full()
                    .h(self.row_height)
                    .child((self.render)(index, window, cx))
                    .into_any_element();
                let origin = bounds.origin + point(px(0.), self.row_height * index as f32);
                if row
                    .prepaint_as_root(origin, available, window, cx)
                    .is_some()
                {
                    let id = (self.row_id)(index, cx);
                    last_focused.update(cx, |last, _| *last = Some((index, id)));
                }
                row
            })
            .collect()
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        rows: &mut Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for row in rows {
            row.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{Context, Entity, Render, TestAppContext, VisualTestContext};
    use std::cell::RefCell;

    #[test]
    fn rows_in_view_and_around_it_are_drawn() {
        let view = |top: f32, bottom: f32| rows_between(100, px(10.), px(50.), px(top)..px(bottom));
        assert_eq!(view(50., 100.), 0..5);
        assert_eq!(view(95., 101.), 4..6);
        // Above or below the whole column.
        assert!(view(0., 50.).is_empty());
        assert!(view(1050., 1100.).is_empty());
        assert!(rows_between(5, px(0.), px(0.), px(0.)..px(9.)).is_empty());

        assert_eq!(rows_to_draw(0, 0..0, None, &[3]), [0; 0]);
        assert_eq!(rows_to_draw(1, 0..1, Some(0), &[0]), [0]);
        assert_eq!(
            rows_to_draw(100, 40..42, None, &[41, 70, 100]),
            [0, 37, 38, 39, 40, 41, 42, 43, 44, 70, 99]
        );
        assert_eq!(
            rows_to_draw(100, 0..0, Some(98), &[]),
            [0, 95, 96, 97, 98, 99]
        );
    }

    /// A heading, a thousand 20px rows and a footer in a 200px viewport.
    #[derive(Default)]
    struct Rows {
        scroll: ScrollHandle,
        drawn: Rc<RefCell<Vec<usize>>>,
    }

    impl Render for Rows {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.drawn.borrow_mut().clear();
            let drawn = self.drawn.clone();
            ScrollArea::new("area")
                .track_scroll(&self.scroll)
                .w(px(100.))
                .h(px(200.))
                .child(div().h(px(50.)))
                .child(RowsInView::new(
                    "rows",
                    1000,
                    px(20.),
                    |index, _| ("row", index).into(),
                    move |index, _, _| {
                        drawn.borrow_mut().push(index);
                        div()
                            .id(("row", index))
                            .role(Role::ListItem)
                            .aria_label(format!("Row {index}"))
                            .size_full()
                            .debug_selector(move || format!("row-{index}"))
                    },
                ))
                .child(div().h(px(50.)))
        }
    }

    fn rows(cx: &mut TestAppContext) -> (Entity<Rows>, &mut VisualTestContext) {
        cx.update(super::super::theme::init);
        let (view, cx) = cx.add_window_view(|_, _| Rows::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        (view, cx)
    }

    fn drawn(view: &Entity<Rows>, cx: &mut VisualTestContext) -> Vec<usize> {
        view.read_with(cx, |view, _| view.drawn.borrow().clone())
    }

    #[gpui_kit::test]
    fn a_long_column_builds_the_rows_in_view_where_they_belong(cx: &mut TestAppContext) {
        let (view, cx) = rows(cx);
        let mut expected: Vec<usize> = (0..11).chain([999]).collect();
        assert_eq!(drawn(&view, cx), expected);
        view.read_with(cx, |view, _| {
            assert_eq!(view.scroll.max_offset().y, px(50. + 20_000. + 50. - 200.));
        });
        view.update(cx, |view, cx| {
            view.scroll.set_offset(point(px(0.), px(-10_050.)));
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        expected = [0].into_iter().chain(497..513).chain([999]).collect();
        assert_eq!(drawn(&view, cx), expected);
        let row = cx.debug_bounds("row-500").expect("drawn");
        assert_eq!(row.origin, point(px(0.), px(0.)));
        assert_eq!(row.size, size(px(100.), px(20.)));
    }

    #[gpui_kit::test]
    fn assistive_technology_gets_every_row(cx: &mut TestAppContext) {
        let (view, cx) = rows(cx);
        cx.simulate_accessibility_activation();
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(drawn(&view, cx).len(), 1000);
        let tree = cx.update(|window, _| window.debug_a11y_tree_json());
        assert!(tree.is_some_and(|tree| tree.contains("Row 500")));
    }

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
