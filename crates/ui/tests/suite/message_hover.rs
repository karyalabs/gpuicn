//! The hover of a transcript's rows while it scrolls.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, Modifiers, MouseButton, ParentElement as _,
    Render, ScrollDelta, ScrollEvent, Styled as _, TestAppContext, VisualTestContext, Window, div,
    point, px,
};
use gpuicn::{
    message::Message,
    message_list::{MessageList, MessageListState},
};

/// How long the message list waits for a scroll to settle.
const HOVER_SETTLE: Duration = Duration::from_millis(80);

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

/// Rows with a hover action bar, noting which rows built theirs in the
/// last frame.
struct Hovered {
    state: Entity<MessageListState>,
    bars: Rc<RefCell<Vec<usize>>>,
}
impl Render for Hovered {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let bars = self.bars.clone();
        div().w(px(600.)).h(px(400.)).child(MessageList::new(
            "transcript",
            &self.state,
            move |index, _, _| {
                let bars = bars.clone();
                Message::new(("row", index))
                    .author("Arya")
                    .child(format!("Row {index}"))
                    .actions_with(move |_, _| {
                        bars.borrow_mut().push(index);
                        div().size(px(20.)).into_any_element()
                    })
                    .into_any_element()
            },
        ))
    }
}

/// [`Hovered`] scrolled to its middle and at rest, with its bars.
fn hovered(cx: &mut TestAppContext) -> (Rc<RefCell<Vec<usize>>>, &mut VisualTestContext) {
    cx.update(gpuicn::init);
    let bars = Rc::new(RefCell::new(Vec::new()));
    let noted = bars.clone();
    let (view, cx) = cx.add_window_view(move |_, cx| Hovered {
        state: cx.new(|cx| MessageListState::new(400, cx)),
        bars: noted,
    });
    view.update(cx, |view, cx| {
        view.state
            .update(cx, |state, cx| state.scroll_to_item(400 / 2, cx));
    });
    draw(cx);
    cx.executor().advance_clock(HOVER_SETTLE);
    draw(cx);
    (bars, cx)
}

/// While the transcript scrolls, the rows passing under the pointer show
/// no hover; once it keeps still, the one under the pointer does, at
/// once and without a pointer move.
#[gpui_kit::test]
fn rows_show_no_hover_while_the_transcript_scrolls(cx: &mut TestAppContext) {
    let (bars, cx) = hovered(cx);
    let pointer = point(px(300.), px(200.));
    cx.simulate_mouse_move(pointer, None, Modifiers::none());
    bars.borrow_mut().clear();
    draw(cx);
    let before = *bars
        .borrow()
        .last()
        .expect("the row under the pointer shows its bar");

    for _ in 0..5 {
        cx.simulate_event(ScrollEvent {
            position: pointer,
            delta: ScrollDelta::Pixels(point(px(0.), px(-30.))),
            ..Default::default()
        });
        bars.borrow_mut().clear();
        draw(cx);
        assert!(bars.borrow().is_empty(), "a bar shows mid-scroll");
        cx.executor().advance_clock(HOVER_SETTLE / 4);
    }
    // A wheel notch's gap, not long enough to settle.
    cx.executor().advance_clock(HOVER_SETTLE / 2);
    draw(cx);
    assert!(bars.borrow().is_empty());
    // Nor does an event that leaves the pointer where it was.
    cx.simulate_mouse_move(pointer, None, Modifiers::none());
    draw(cx);
    assert!(bars.borrow().is_empty());

    cx.executor().advance_clock(HOVER_SETTLE);
    draw(cx);
    let after = *bars.borrow().last().expect("hover is back once still");
    assert!(
        after > before,
        "the row now under the pointer: {after} after {before}"
    );

    // Moving the pointer during a scroll's pause ends it at once.
    cx.simulate_event(ScrollEvent {
        position: pointer,
        delta: ScrollDelta::Pixels(point(px(0.), px(-30.))),
        ..Default::default()
    });
    bars.borrow_mut().clear();
    draw(cx);
    assert!(bars.borrow().is_empty());
    cx.simulate_mouse_move(pointer + point(px(5.), px(0.)), None, Modifiers::none());
    bars.borrow_mut().clear();
    draw(cx);
    assert!(!bars.borrow().is_empty(), "a pointer move shows hover");
}

/// While the scrollbar is held, the rows under the pointer show no
/// hover, however long it is held; let go, the row under the pointer
/// shows it at once, without a pointer move.
#[gpui_kit::test]
fn rows_show_no_hover_while_the_scrollbar_is_held(cx: &mut TestAppContext) {
    let (bars, cx) = hovered(cx);
    // The scrollbar runs down the rows' right edge.
    let track = point(px(595.), px(200.));
    cx.simulate_mouse_move(track, None, Modifiers::none());
    draw(cx);
    assert!(
        !bars.borrow().is_empty(),
        "the row under the pointer is hovered"
    );

    cx.simulate_mouse_down(track, MouseButton::Left, Modifiers::none());
    for step in 1..=6 {
        cx.simulate_mouse_move(
            track - point(px(0.), px(step as f32 * 15.)),
            Some(MouseButton::Left),
            Modifiers::none(),
        );
        bars.borrow_mut().clear();
        draw(cx);
        assert!(
            bars.borrow().is_empty(),
            "a bar shows while the scrollbar is held"
        );
    }
    // Held still for longer than a scroll takes to settle.
    cx.executor().advance_clock(HOVER_SETTLE * 4);
    bars.borrow_mut().clear();
    draw(cx);
    assert!(
        bars.borrow().is_empty(),
        "a bar shows while the scrollbar is held"
    );

    cx.simulate_mouse_up(
        track - point(px(0.), px(90.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    bars.borrow_mut().clear();
    draw(cx);
    assert!(!bars.borrow().is_empty(), "hover is back once let go");
}
