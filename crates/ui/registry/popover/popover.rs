//! Nova surfaces for GPUI Kit's anchored popover, and a popover that also
//! opens on hover for profile cards.
use super::{
    button::{ButtonSize, ButtonVariant, style_button},
    theme::{
        UiTheme, apply_style,
        locale::DirectionalStyled as _,
        primitives::{dismiss, focus, surface},
    },
};
use gpui_kit::base::{
    Align, Button, ElementExt as _, POPUP_PRIORITY, Placement, Positioner, TestSupportExt as _,
};
pub use gpui_kit::base::{Popover, PopoverState};
use gpui_kit::{
    AnyElement, App, Bounds, Div, ElementId, EntityId, FocusHandle, FontWeight, Global,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement as _, StyleRefinement, Styled, Task, Window,
    WindowId, div, prelude::FluentBuilder as _,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::Duration,
};

/// Create a popover and supply its trigger and content builder directly.
pub fn popover(id: impl Into<ElementId>) -> Popover {
    Popover::new(id)
}
/// Outline trigger compatible with Kit's selected-state projection.
pub fn popover_trigger(id: impl Into<ElementId>, cx: &App) -> Button {
    style_button(
        Button::new(id),
        false,
        ButtonVariant::Outline,
        ButtonSize::Default,
        UiTheme::read(cx),
    )
}
/// Named Nova content surface. Dismiss through the content builder's `PopoverState`.
pub fn popover_popup(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let t = UiTheme::read(cx);
    let popup = div()
        .id(id)
        .aria_label(label)
        .w(t.space(72.))
        .flex()
        .flex_col()
        .gap(t.space(2.5))
        .p(t.space(2.5));
    surface::popover(popup, t)
}
/// Medium-weight popover title.
pub fn popover_title(cx: &App) -> Div {
    let t = UiTheme::read(cx);
    div()
        .font_family(t.fonts.body.clone())
        .font_weight(FontWeight::MEDIUM)
        .text_size(t.text(14.))
        .text_color(t.colors.popover_foreground)
}
/// Muted popover description.
pub fn popover_description(cx: &App) -> Div {
    let t = UiTheme::read(cx);
    div()
        .font_family(t.fonts.body.clone())
        .text_size(t.text(14.))
        .text_color(t.colors.muted_foreground)
}

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type Suppress = Rc<dyn Fn(&Window, &App) -> bool>;
type ContentBuilder = Box<dyn FnOnce(&mut Window, &mut App) -> AnyElement>;
type TriggerStyle = Box<dyn FnOnce(Button) -> Button>;

/// How long the pointer rests on a hover popover's trigger before it opens.
pub const HOVER_POPOVER_OPEN_DELAY: Duration = Duration::from_millis(500);
/// How long a hover popover stays open after the pointer leaves it.
pub const HOVER_POPOVER_CLOSE_DELAY: Duration = Duration::from_millis(300);

/// A popover that opens on hover and still opens by click and keyboard, for
/// profile cards on avatars and names.
///
/// The trigger is one focusable button with the accessible name you pass.
/// Resting the pointer on it opens the popup after `open_delay` without
/// moving focus, and the pointer can travel into the popup to use it; it
/// closes `close_delay` after the pointer leaves both. A click, Enter or
/// Space opens it and moves focus into it, and then it stays open until
/// Escape, a click outside, or the trigger again; Escape gives focus back to
/// the trigger. Build the popup with [`popover_popup`] or `preview_card_popup`.
#[derive(IntoElement)]
pub struct HoverPopover {
    id: ElementId,
    label: SharedString,
    trigger: Option<AnyElement>,
    trigger_style: Option<TriggerStyle>,
    content: Option<ContentBuilder>,
    open_delay: Duration,
    close_delay: Duration,
    placement: Placement,
    align: Align,
    on_open_change: Option<OpenChange>,
    passive: bool,
    open_requested: bool,
    suppress: Option<Suppress>,
    style: StyleRefinement,
}

/// Create a hover popover whose trigger and dialog share `label`, such as "Priya Nair, online".
pub fn hover_popover(id: impl Into<ElementId>, label: impl Into<SharedString>) -> HoverPopover {
    HoverPopover {
        id: id.into(),
        label: label.into(),
        trigger: None,
        trigger_style: None,
        content: None,
        open_delay: HOVER_POPOVER_OPEN_DELAY,
        close_delay: HOVER_POPOVER_CLOSE_DELAY,
        placement: Placement::Bottom,
        align: Align::Start,
        on_open_change: None,
        passive: false,
        open_requested: false,
        suppress: None,
        style: StyleRefinement::default(),
    }
}

impl HoverPopover {
    /// Sets what the trigger shows, such as an `Avatar` or a name.
    pub fn trigger(mut self, child: impl IntoElement) -> Self {
        self.trigger = Some(child.into_any_element());
        self
    }
    /// Replaces the trigger's styling while keeping its behavior. The default
    /// is a bare inline box with a focus ring; include a visible focus
    /// treatment in your own.
    pub fn trigger_style_with(mut self, style: impl FnOnce(Button) -> Button + 'static) -> Self {
        self.trigger_style = Some(Box::new(style));
        self
    }
    /// Builds the popup each frame it is open.
    pub fn content<E: IntoElement>(
        mut self,
        content: impl FnOnce(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.content = Some(Box::new(move |window, cx| {
            content(window, cx).into_any_element()
        }));
        self
    }
    /// Sets how long the pointer rests before the popup opens, and how long
    /// it stays after the pointer leaves.
    pub fn open_on_hover(mut self, open_delay: Duration, close_delay: Duration) -> Self {
        self.open_delay = open_delay;
        self.close_delay = close_delay;
        self
    }
    /// Sets the preferred side (`gpui_kit::base::Placement`); the popup flips
    /// when that side has no room. Left and Right, and Start and End
    /// alignment, mirror in right-to-left layouts.
    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }
    /// Sets the alignment along the chosen side.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }
    /// Wraps the trigger as it is instead of making it a button, for a row
    /// that already has its own click and focus, such as a sidebar channel
    /// that opens on click and shows a preview on hover. Resting the pointer
    /// still opens the popup; clicks reach the row. The row's owner opens it
    /// from the keyboard with [`HoverPopover::open_requested`], and Escape
    /// closes it while focus is in the row or the popup. The accessible name
    /// passed to [`hover_popover`] is not used: name the row itself.
    pub fn passive(mut self) -> Self {
        self.passive = true;
        self
    }
    /// Opens the popup this frame as a click would, moving focus into it,
    /// when it is not already open: pass `true` once, in the frame after the
    /// key that asks for it (Space on a focused row). Closing gives focus
    /// back to whatever held it before.
    pub fn open_requested(mut self, requested: bool) -> Self {
        self.open_requested = requested;
        self
    }
    /// Keeps hover from opening the popup while `suppressed` says so, such
    /// as while a menu is open or something is being dragged: resting the
    /// pointer starts no timer and a pending one opens nothing. Asked when
    /// the pointer moves and again when the delay ends, so it needs no
    /// redraw to take effect. An open popup stays open.
    pub fn suppress_hover_when(
        mut self,
        suppressed: impl Fn(&Window, &App) -> bool + 'static,
    ) -> Self {
        self.suppress = Some(Rc::new(suppressed));
        self
    }
    /// Reports each open and close, whatever caused it.
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for HoverPopover {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Clone, Eq, Hash, PartialEq)]
struct PopoverKey {
    window_id: WindowId,
    view_id: EntityId,
    id: ElementId,
}

struct ActivePopover {
    open: bool,
    /// Opened by click or keyboard, so leaving with the pointer keeps it.
    pinned: bool,
    over_trigger: bool,
    over_content: bool,
    trigger_focus: Option<FocusHandle>,
    content_focus: Option<FocusHandle>,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    content_bounds: Rc<Cell<Bounds<Pixels>>>,
    timer: Option<Task<()>>,
    on_open_change: Option<OpenChange>,
    /// What held focus before a keyboard open of a passive popover.
    return_focus: Option<FocusHandle>,
    suppress: Option<Suppress>,
}

impl ActivePopover {
    fn new(
        trigger_focus: Option<FocusHandle>,
        trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
        content_bounds: Rc<Cell<Bounds<Pixels>>>,
        on_open_change: Option<OpenChange>,
        suppress: Option<Suppress>,
    ) -> Self {
        Self {
            open: false,
            pinned: false,
            over_trigger: false,
            over_content: false,
            trigger_focus,
            content_focus: None,
            trigger_bounds,
            content_bounds,
            timer: None,
            on_open_change,
            return_focus: None,
            suppress,
        }
    }

    fn is_idle(&self) -> bool {
        !self.open && !self.over_trigger && !self.over_content && self.timer.is_none()
    }

    fn suppressed(&self, window: &Window, cx: &App) -> bool {
        self.suppress
            .as_ref()
            .is_some_and(|suppressed| suppressed(window, cx))
    }
}

#[derive(Default)]
struct ActiveHoverPopovers(RefCell<HashMap<PopoverKey, ActivePopover>>);

impl Global for ActiveHoverPopovers {}

impl ActiveHoverPopovers {
    fn ensure(cx: &mut App) -> &Self {
        if cx.try_global::<Self>().is_none() {
            cx.set_global(Self::default());
        }
        cx.global::<Self>()
    }

    fn set_open(
        key: &PopoverKey,
        open: bool,
        pinned: bool,
        passive: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (focus_target, callback, should_remove) = {
            let Some(global) = cx.try_global::<Self>() else {
                return;
            };
            let mut map = global.0.borrow_mut();
            let Some(entry) = map.get_mut(key) else {
                return;
            };
            entry.timer = None;
            entry.pinned = open && pinned;
            let mut focus_target = None;
            if open && pinned {
                let content_focus = entry
                    .content_focus
                    .get_or_insert_with(|| cx.focus_handle())
                    .clone();
                focus_target = Some(content_focus);
            }
            let callback = if entry.open != open {
                entry.open = open;
                if !open
                    && entry
                        .content_focus
                        .as_ref()
                        .is_some_and(|cf| cf.contains_focused(window, cx))
                {
                    focus_target = entry.return_focus.take().or_else(|| {
                        if passive {
                            None
                        } else {
                            entry.trigger_focus.clone()
                        }
                    });
                }
                entry.on_open_change.clone()
            } else {
                None
            };
            let should_remove = entry.is_idle();
            (focus_target, callback, should_remove)
        };
        if let Some(target) = focus_target {
            target.focus(window, cx);
        }
        if let Some(handler) = callback {
            handler(&open, window, cx);
        }
        if should_remove && let Some(global) = cx.try_global::<Self>() {
            let mut map = global.0.borrow_mut();
            if map.get(key).is_some_and(ActivePopover::is_idle) {
                map.remove(key);
            }
        }
        cx.notify(key.view_id);
    }

    fn schedule(
        key: PopoverKey,
        delay: Duration,
        passive: bool,
        window: &mut Window,
        cx: &mut App,
        then: impl FnOnce(&PopoverKey, bool, &mut Window, &mut App) + 'static,
    ) {
        let task_key = key.clone();
        let task = window.spawn(cx, async move |cx| {
            cx.background_executor().timer(delay).await;
            cx.update(|window, cx| then(&task_key, passive, window, cx))
                .ok();
        });
        if let Some(global) = cx.try_global::<Self>()
            && let Some(entry) = global.0.borrow_mut().get_mut(&key)
        {
            entry.timer = Some(task);
        }
    }

    fn pointer_moved(
        key: &PopoverKey,
        open_delay: Duration,
        close_delay: Duration,
        passive: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        enum Action {
            None,
            CancelTimer,
            Open,
            Close,
            Remove,
        }
        let action = {
            let Some(global) = cx.try_global::<Self>() else {
                return;
            };
            let mut map = global.0.borrow_mut();
            let Some(entry) = map.get_mut(key) else {
                return;
            };
            if entry.pinned {
                Action::None
            } else if entry.over_trigger || entry.over_content {
                if entry.open || entry.suppressed(window, cx) {
                    Action::CancelTimer
                } else {
                    Action::Open
                }
            } else if entry.open {
                Action::Close
            } else {
                entry.timer = None;
                if entry.is_idle() {
                    Action::Remove
                } else {
                    Action::None
                }
            }
        };
        match action {
            Action::None => {}
            Action::CancelTimer => {
                if let Some(global) = cx.try_global::<Self>()
                    && let Some(entry) = global.0.borrow_mut().get_mut(key)
                {
                    entry.timer = None;
                }
            }
            Action::Remove => {
                if let Some(global) = cx.try_global::<Self>() {
                    let mut map = global.0.borrow_mut();
                    if map.get(key).is_some_and(ActivePopover::is_idle) {
                        map.remove(key);
                    }
                }
            }
            Action::Open => {
                Self::schedule(
                    key.clone(),
                    open_delay,
                    passive,
                    window,
                    cx,
                    |key, passive, window, cx| {
                        let should_open = cx.try_global::<Self>().is_some_and(|global| {
                            let map = global.0.borrow();
                            map.get(key).is_some_and(|entry| {
                                entry.over_trigger && !entry.suppressed(window, cx)
                            })
                        });
                        if should_open {
                            Self::set_open(key, true, false, passive, window, cx);
                        }
                    },
                );
            }
            Action::Close => {
                Self::schedule(
                    key.clone(),
                    close_delay,
                    passive,
                    window,
                    cx,
                    |key, passive, window, cx| {
                        let should_close = cx.try_global::<Self>().is_some_and(|global| {
                            let map = global.0.borrow();
                            map.get(key).is_some_and(|entry| {
                                !entry.over_trigger && !entry.over_content && !entry.pinned
                            })
                        });
                        if should_close {
                            Self::set_open(key, false, false, passive, window, cx);
                        }
                    },
                );
            }
        }
    }
}

/// Open state, pointer tracking and focus for one [`HoverPopover`].
#[doc(hidden)]
pub struct HoverPopoverState {
    open: bool,
}

impl HoverPopoverState {
    /// Returns whether the popup is showing.
    pub fn is_open(&self) -> bool {
        self.open
    }
}

impl RenderOnce for HoverPopover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = UiTheme::read(cx).clone();
        let key = PopoverKey {
            window_id: window.window_handle().window_id(),
            view_id: window.current_view(),
            id: self.id.clone(),
        };
        let passive = self.passive;
        let trigger_focus = (!passive).then(|| {
            window.with_global_id((self.id.clone(), "trigger-focus").into(), |gid, window| {
                window.with_element_state::<FocusHandle, _>(gid, |prev, _| {
                    let handle = prev.unwrap_or_else(|| cx.focus_handle().tab_stop(true));
                    (handle.clone(), handle)
                })
            })
        });
        let trigger_bounds =
            window.with_global_id((self.id.clone(), "trigger-bounds").into(), |gid, window| {
                window.with_element_state::<Rc<Cell<Bounds<Pixels>>>, _>(gid, |prev, _| {
                    let bounds = prev.unwrap_or_default();
                    (bounds.clone(), bounds)
                })
            });
        let content_bounds =
            window.with_global_id((self.id.clone(), "content-bounds").into(), |gid, window| {
                window.with_element_state::<Rc<Cell<Bounds<Pixels>>>, _>(gid, |prev, _| {
                    let bounds = prev.unwrap_or_default();
                    (bounds.clone(), bounds)
                })
            });

        let on_open_change = self.on_open_change;
        let suppress = self.suppress;
        if let Some(global) = cx.try_global::<ActiveHoverPopovers>()
            && let Some(entry) = global.0.borrow_mut().get_mut(&key)
        {
            entry.on_open_change = on_open_change.clone();
            entry.suppress = suppress.clone();
            entry.trigger_focus = trigger_focus.clone();
            entry.trigger_bounds = trigger_bounds.clone();
            entry.content_bounds = content_bounds.clone();
        }

        let already_open = cx
            .try_global::<ActiveHoverPopovers>()
            .is_some_and(|g| g.0.borrow().get(&key).is_some_and(|e| e.open));
        if self.open_requested && !already_open {
            let focused = window.focused(cx);
            {
                let global = ActiveHoverPopovers::ensure(cx);
                let mut map = global.0.borrow_mut();
                let entry = map.entry(key.clone()).or_insert_with(|| {
                    ActivePopover::new(
                        trigger_focus.clone(),
                        trigger_bounds.clone(),
                        content_bounds.clone(),
                        on_open_change.clone(),
                        suppress.clone(),
                    )
                });
                entry.return_focus = focused;
            }
            ActiveHoverPopovers::set_open(&key, true, true, passive, window, cx);
        }

        let (open, content_focus) = cx
            .try_global::<ActiveHoverPopovers>()
            .and_then(|g| {
                let mut map = g.0.borrow_mut();
                let entry = map.get_mut(&key)?;
                let cf = entry.open.then(|| {
                    entry
                        .content_focus
                        .get_or_insert_with(|| cx.focus_handle())
                        .clone()
                });
                Some((entry.open, cf))
            })
            .unwrap_or((false, None));
        let (open_delay, close_delay) = (self.open_delay, self.close_delay);

        let focus_theme = t.clone();
        let hover_key = key.clone();
        let hover_tf = trigger_focus.clone();
        let hover_tb = trigger_bounds.clone();
        let hover_cb = content_bounds.clone();
        let hover_oc = on_open_change.clone();
        let hover_sup = suppress.clone();
        let escape_key = key.clone();
        let trigger: AnyElement = if passive {
            let trigger = div()
                .id((self.id.clone(), "trigger"))
                .flex_1()
                .min_w_0()
                .on_hover(move |over, window, cx| {
                    {
                        let global = ActiveHoverPopovers::ensure(cx);
                        let mut map = global.0.borrow_mut();
                        if *over {
                            let entry = map.entry(hover_key.clone()).or_insert_with(|| {
                                ActivePopover::new(
                                    hover_tf.clone(),
                                    hover_tb.clone(),
                                    hover_cb.clone(),
                                    hover_oc.clone(),
                                    hover_sup.clone(),
                                )
                            });
                            entry.over_trigger = true;
                        } else if let Some(entry) = map.get_mut(&hover_key) {
                            entry.over_trigger = false;
                        }
                    }
                    ActiveHoverPopovers::pointer_moved(
                        &hover_key,
                        open_delay,
                        close_delay,
                        true,
                        window,
                        cx,
                    );
                })
                .children(self.trigger);
            dismiss::on_escape(trigger, move |window, cx| {
                let is_open = cx
                    .try_global::<ActiveHoverPopovers>()
                    .is_some_and(|g| g.0.borrow().get(&escape_key).is_some_and(|e| e.open));
                if !is_open {
                    return false;
                }
                ActiveHoverPopovers::set_open(&escape_key, false, false, true, window, cx);
                true
            })
            .into_any_element()
        } else {
            let focus = trigger_focus.clone().unwrap_or_else(|| cx.focus_handle());
            let click_key = key.clone();
            let click_tf = trigger_focus.clone();
            let click_tb = trigger_bounds.clone();
            let click_cb = content_bounds.clone();
            let click_oc = on_open_change.clone();
            let click_sup = suppress.clone();
            let trigger = Button::new((self.id.clone(), "trigger"))
                .track_focus(&focus)
                .tab_stop(true)
                .accessibility_label(self.label.clone())
                .aria_expanded(open)
                .map(|button| match self.trigger_style {
                    Some(style) => style(button),
                    None => button
                        .flex_row_in(t.direction)
                        .items_center()
                        .rounded(t.radius.sm)
                        .cursor_pointer()
                        .focus_visible(move |style| focus::ring(style, &focus_theme)),
                })
                .on_hover(move |over, window, cx| {
                    {
                        let global = ActiveHoverPopovers::ensure(cx);
                        let mut map = global.0.borrow_mut();
                        if *over {
                            let entry = map.entry(hover_key.clone()).or_insert_with(|| {
                                ActivePopover::new(
                                    hover_tf.clone(),
                                    hover_tb.clone(),
                                    hover_cb.clone(),
                                    hover_oc.clone(),
                                    hover_sup.clone(),
                                )
                            });
                            entry.over_trigger = true;
                        } else if let Some(entry) = map.get_mut(&hover_key) {
                            entry.over_trigger = false;
                        }
                    }
                    ActiveHoverPopovers::pointer_moved(
                        &hover_key,
                        open_delay,
                        close_delay,
                        false,
                        window,
                        cx,
                    );
                })
                .on_click(move |_, window, cx| {
                    let close = {
                        let global = ActiveHoverPopovers::ensure(cx);
                        let mut map = global.0.borrow_mut();
                        let entry = map.entry(click_key.clone()).or_insert_with(|| {
                            ActivePopover::new(
                                click_tf.clone(),
                                click_tb.clone(),
                                click_cb.clone(),
                                click_oc.clone(),
                                click_sup.clone(),
                            )
                        });
                        entry.open && entry.pinned
                    };
                    ActiveHoverPopovers::set_open(&click_key, !close, true, false, window, cx);
                })
                .children(self.trigger);
            let trigger = dismiss::on_escape(trigger, move |window, cx| {
                let is_open = cx
                    .try_global::<ActiveHoverPopovers>()
                    .is_some_and(|g| g.0.borrow().get(&escape_key).is_some_and(|e| e.open));
                if !is_open {
                    return false;
                }
                ActiveHoverPopovers::set_open(&escape_key, false, false, false, window, cx);
                true
            });
            trigger.into_any_element()
        };

        let prepaint_trigger_bounds = trigger_bounds.clone();
        let mut root = div()
            .id(self.id.clone())
            .relative()
            .flex()
            .on_prepaint(move |bounds, _, _| prepaint_trigger_bounds.set(bounds))
            .child(trigger);
        if open && let (Some(content), Some(content_focus)) = (self.content, content_focus) {
            let anchor = trigger_bounds.get();
            let hover_key = key.clone();
            let outside_key = key.clone();
            let escape_key = key.clone();
            let outside_tb = trigger_bounds;
            let outside_cb = content_bounds.clone();
            let prepaint_cb = content_bounds;
            let esc_tf = trigger_focus;
            let popup = dismiss::on_escape(div(), move |window, cx| {
                ActiveHoverPopovers::set_open(&escape_key, false, false, passive, window, cx);
                if !passive && let Some(focus) = &esc_tf {
                    focus.focus(window, cx);
                }
                true
            })
            .id((self.id.clone(), "content"))
            .test_support()
            .role(Role::Dialog)
            .when(!passive, |popup| popup.aria_label(self.label))
            .tab_group()
            .track_focus(&content_focus)
            .font_family(t.fonts.body.clone())
            .on_prepaint(move |bounds, _, _| prepaint_cb.set(bounds))
            .on_hover(move |over, window, cx| {
                if let Some(global) = cx.try_global::<ActiveHoverPopovers>()
                    && let Some(entry) = global.0.borrow_mut().get_mut(&hover_key)
                {
                    entry.over_content = *over;
                }
                ActiveHoverPopovers::pointer_moved(
                    &hover_key,
                    open_delay,
                    close_delay,
                    passive,
                    window,
                    cx,
                );
            })
            .on_mouse_down_out(move |event, window, cx| {
                let inside = outside_tb.get().contains(&event.position)
                    || outside_cb.get().contains(&event.position);
                if !inside {
                    ActiveHoverPopovers::set_open(&outside_key, false, false, passive, window, cx);
                }
            })
            .child(content(window, cx));
            root = root.child(
                gpui_kit::deferred(
                    Positioner::side(anchor)
                        .placement(t.direction.placement(self.placement))
                        .align(t.direction.align(self.align))
                        .offset(t.space(1.))
                        .occlude()
                        .child(popup),
                )
                .with_priority(POPUP_PRIORITY),
            );
        }
        apply_style(root, &self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{
        Context, Modifiers, Render, TestAppContext, VisualTestContext, point, px,
        test::TestQueryExt as _,
    };

    struct Profile;
    impl Render for Profile {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .p(px(20.))
                .flex()
                .flex_col()
                .gap(px(200.))
                .child(
                    hover_popover("priya", "Priya Nair, online")
                        .trigger(div().debug_selector(|| "trigger".into()).size(px(32.)))
                        .content(|_, cx| {
                            popover_popup("priya.card", "Priya Nair", cx)
                                .debug_selector(|| "card".into())
                                .h(px(80.))
                                .child(
                                    super::super::button::Button::new("priya.message")
                                        .label("Message"),
                                )
                        }),
                )
                .child(div().debug_selector(|| "elsewhere".into()).size(px(10.)))
                .when(false, |root| root.child(popover_title(cx)))
        }
    }

    /// A row with its own click and focus, previewed by a passive popover.
    struct Row {
        clicks: usize,
        request: bool,
        focus: FocusHandle,
        busy: Rc<std::cell::Cell<bool>>,
    }
    impl Render for Row {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let request = std::mem::take(&mut self.request);
            let busy = self.busy.clone();
            div()
                .p(px(20.))
                .flex()
                .flex_col()
                .gap(px(200.))
                .child(
                    hover_popover("row", "unused")
                        .passive()
                        .open_requested(request)
                        .suppress_hover_when(move |_, _| busy.get())
                        .trigger(
                            div()
                                .id("row.button")
                                .track_focus(&self.focus)
                                .debug_selector(|| "row".into())
                                .size(px(32.))
                                .on_click(cx.listener(|this, _, _, _| this.clicks += 1)),
                        )
                        .content(|_, cx| {
                            popover_popup("row.card", "Preview", cx)
                                .debug_selector(|| "card".into())
                                .h(px(80.))
                        }),
                )
                .child(div().debug_selector(|| "elsewhere".into()).size(px(10.)))
        }
    }

    #[gpui_kit::test]
    fn a_passive_popover_leaves_clicks_to_the_row(cx: &mut TestAppContext) {
        cx.update(super::super::theme::init);
        let busy = Rc::new(std::cell::Cell::new(false));
        let (view, cx) = cx.add_window_view({
            let busy = busy.clone();
            move |_, cx| Row {
                clicks: 0,
                request: false,
                focus: cx.focus_handle(),
                busy,
            }
        });
        cx.update(|window, cx| {
            window.activate_window();
            window.draw(cx).clear(cx);
        });
        let row = cx.debug_bounds("row").unwrap();
        cx.simulate_click(row.center(), Modifiers::none());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(view.read_with(cx, |row, _| row.clicks), 1);
        assert!(
            cx.debug_bounds("card").is_none(),
            "a click does not open it"
        );

        // Hover still opens it.
        cx.simulate_mouse_move(row.center(), None, Modifiers::none());
        cx.executor().advance_clock(HOVER_POPOVER_OPEN_DELAY);
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("card").is_some(), "hover opens it");
        let elsewhere = cx.debug_bounds("elsewhere").unwrap();
        cx.simulate_mouse_move(elsewhere.center(), None, Modifiers::none());
        cx.executor().advance_clock(HOVER_POPOVER_CLOSE_DELAY * 2);
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("card").is_none());

        // While suppressed, resting opens nothing, and a timer already
        // running when it starts opens nothing either.
        busy.set(true);
        cx.simulate_mouse_move(row.center(), None, Modifiers::none());
        cx.executor().advance_clock(HOVER_POPOVER_OPEN_DELAY * 2);
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            cx.debug_bounds("card").is_none(),
            "suppressed hover opens nothing"
        );
        busy.set(false);
        cx.simulate_mouse_move(elsewhere.center(), None, Modifiers::none());
        cx.simulate_mouse_move(row.center(), None, Modifiers::none());
        busy.set(true);
        cx.executor().advance_clock(HOVER_POPOVER_OPEN_DELAY * 2);
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            cx.debug_bounds("card").is_none(),
            "a pending open is dropped"
        );
        busy.set(false);
        cx.simulate_mouse_move(elsewhere.center(), None, Modifiers::none());
        cx.run_until_parked();

        // The row's owner opens it from the keyboard; Escape gives focus back.
        let focus = view.read_with(cx, |row, _| row.focus.clone());
        cx.update(|window, cx| focus.focus(window, cx));
        view.update(cx, |row, cx| {
            row.request = true;
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("card").is_some(), "the request opens it");
        cx.update(|window, _| assert!(!focus.is_focused(window), "focus moved into it"));
        cx.simulate_keystrokes("escape");
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("card").is_none(), "Escape closes it");
        cx.update(|window, _| assert!(focus.is_focused(window), "focus is back on the row"));
    }

    fn profile(cx: &mut TestAppContext) -> &mut VisualTestContext {
        cx.update(super::super::theme::init);
        let (_, cx) = cx.add_window_view(|_, _| Profile);
        cx.update(|window, cx| {
            window.activate_window();
            window.draw(cx).clear(cx);
        });
        cx
    }

    // The test window does not track the pointer between frames, so a frame
    // drawn after a move reports the trigger as left. These checks draw only
    // where a frame's hover change is harmless, as GPUI Kit's own do.
    #[gpui_kit::test]
    fn hover_opens_after_a_delay_without_taking_focus(cx: &mut TestAppContext) {
        let cx = profile(cx);
        let trigger = cx.debug_bounds("trigger").unwrap();
        cx.simulate_mouse_move(trigger.center(), None, Modifiers::none());
        cx.executor()
            .advance_clock(HOVER_POPOVER_OPEN_DELAY - Duration::from_millis(10));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("card").is_none(), "not before the delay");
        cx.simulate_mouse_move(trigger.center(), None, Modifiers::none());
        cx.executor().advance_clock(HOVER_POPOVER_OPEN_DELAY);
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let card = cx.debug_bounds("card").expect("open after the delay");
        cx.update(|window, cx| {
            assert!(
                window.focused(cx).is_none(),
                "hover keeps focus where it was"
            )
        });

        // The pointer can travel into the card without closing it.
        cx.simulate_mouse_move(card.center(), None, Modifiers::none());
        cx.executor().advance_clock(HOVER_POPOVER_CLOSE_DELAY * 2);
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            cx.debug_bounds("card").is_some(),
            "still open over the card"
        );

        let elsewhere = cx.debug_bounds("elsewhere").unwrap();
        cx.simulate_mouse_move(elsewhere.center(), None, Modifiers::none());
        cx.executor().advance_clock(HOVER_POPOVER_CLOSE_DELAY * 2);
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            cx.debug_bounds("card").is_none(),
            "closed after the pointer left"
        );
    }

    #[gpui_kit::test]
    fn a_quick_pass_over_the_trigger_opens_nothing(cx: &mut TestAppContext) {
        let cx = profile(cx);
        let trigger = cx.debug_bounds("trigger").unwrap();
        let elsewhere = cx.debug_bounds("elsewhere").unwrap();
        cx.simulate_mouse_move(trigger.center(), None, Modifiers::none());
        cx.simulate_mouse_move(elsewhere.center(), None, Modifiers::none());
        cx.executor().advance_clock(HOVER_POPOVER_OPEN_DELAY * 2);
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("card").is_none());
    }

    #[gpui_kit::test]
    fn the_keyboard_opens_it_into_focus_and_escape_returns(cx: &mut TestAppContext) {
        let cx = profile(cx);
        cx.update(|window, cx| {
            let trigger = window.find_by_label("Priya Nair, online");
            assert_eq!(trigger.role(), Some(Role::Button));
            window.focus_next(cx);
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, _| {
            assert_eq!(
                window.find_by_label("Priya Nair, online").focused(),
                Some(true)
            );
        });
        let enter = gpui_kit::Keystroke::parse("enter").unwrap();
        cx.simulate_event(gpui_kit::KeyDownEvent {
            keystroke: enter.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(gpui_kit::KeyUpEvent { keystroke: enter });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("card").is_some(), "Enter opens it");
        cx.update(|window, _| {
            let dialogs = window.find_all_by_role(Role::Dialog);
            assert_eq!(dialogs.len(), 1);
            assert_eq!(dialogs[0].label(), Some("Priya Nair, online"));
            assert_eq!(dialogs[0].focused(), Some(true));
        });
        // Opened by the keyboard, it stays open when the pointer moves away.
        let elsewhere = cx.debug_bounds("elsewhere").unwrap();
        cx.simulate_mouse_move(elsewhere.center(), None, Modifiers::none());
        cx.executor().advance_clock(HOVER_POPOVER_CLOSE_DELAY * 2);
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("card").is_some());

        cx.simulate_keystrokes("escape");
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("card").is_none(), "Escape closes it");
        cx.update(|window, _| {
            assert_eq!(
                window.find_by_label("Priya Nair, online").focused(),
                Some(true)
            );
        });
    }

    #[gpui_kit::test]
    fn a_click_opens_it_and_a_click_outside_closes_it(cx: &mut TestAppContext) {
        let cx = profile(cx);
        let trigger = cx.debug_bounds("trigger").unwrap();
        cx.simulate_click(trigger.center(), Modifiers::none());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("card").is_some());
        cx.simulate_click(point(px(500.), px(500.)), Modifiers::none());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("card").is_none());
    }
}
