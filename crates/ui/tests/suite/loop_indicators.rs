//! Looping indicators cost as little as they can: spinners turn without their view
//! drawing again, skeletons step a dozen times a second, both rest while their
//! window is in the background, and none asks for frames while scrolled away.

use std::time::Duration;

use gpui_kit::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px,
};
use gpuicn::{progress::Progress, skeleton::Skeleton, spinner::Spinner};

/// An indicator at the top of a small clipped area, or scrolled below it.
struct Loading {
    indicator: fn() -> AnyElement,
    scrolled_away: bool,
}

impl Render for Loading {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let top = px(if self.scrolled_away { 500. } else { 0. });
        div()
            .relative()
            .size(px(200.))
            .overflow_hidden()
            .child(div().absolute().top(top).w_full().child((self.indicator)()))
    }
}

fn skeleton() -> AnyElement {
    Skeleton::new("skeleton").w(px(80.)).into_any_element()
}

fn spinner() -> AnyElement {
    Spinner::new("spin").into_any_element()
}

fn progress() -> AnyElement {
    Progress::new("progress").into_any_element()
}

fn open(
    cx: &mut TestAppContext,
    indicator: fn() -> AnyElement,
    scrolled_away: bool,
) -> (Entity<Loading>, &mut VisualTestContext) {
    cx.update(gpuicn::init);
    let (view, cx) = cx.add_window_view(|_, _| Loading {
        indicator,
        scrolled_away,
    });
    cx.update(|window, cx| {
        window.activate_window();
        window.draw(cx).clear(cx);
    });
    (view, cx)
}

/// Plays `seconds` of frames, a frame each 16ms of simulated time, and
/// returns how many times something asked the view to draw again.
fn redraws_over(view: &Entity<Loading>, cx: &mut VisualTestContext, seconds: u64) -> usize {
    let asked = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = asked.clone();
    let _watch = cx.update(|_, cx| cx.observe(view, move |_, _| count.set(count.get() + 1)));
    for _ in 0..seconds * 60 {
        cx.executor().advance_clock(Duration::from_millis(16));
        cx.run_until_parked();
        // A frame: what waited for it runs, then the window draws.
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        });
    }
    asked.get()
}

#[gpui_kit::test]
fn skeletons_redraw_at_their_step_not_every_frame(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, skeleton, false);
    let renders = redraws_over(&view, cx, 2);
    assert!((20..=26).contains(&renders), "{renders} redraws in 2s");
}

#[gpui_kit::test]
fn spinners_turn_without_drawing_their_view_again(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, spinner, false);
    assert_eq!(redraws_over(&view, cx, 2), 0);
}

#[gpui_kit::test]
fn loops_stop_in_a_background_window(cx: &mut TestAppContext) {
    let (view, cx) = open(
        cx,
        || div().child(spinner()).child(skeleton()).into_any_element(),
        false,
    );
    cx.deactivate_window();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // The step already asked for, at most, then nothing.
    let renders = redraws_over(&view, cx, 2);
    assert!(renders <= 1, "{renders} redraws in 2s");
}

#[gpui_kit::test]
fn loops_rest_while_scrolled_away_and_go_on_when_scrolled_back(cx: &mut TestAppContext) {
    for indicator in [skeleton, progress] {
        let (view, cx) = open(cx, indicator, true);
        assert_eq!(redraws_over(&view, cx, 1), 0);
        view.update(cx, |loading, cx| {
            loading.scrolled_away = false;
            cx.notify();
        });
        let renders = redraws_over(&view, cx, 1);
        assert!(renders >= 10, "{renders} redraws in 1s back in view");
    }
}

#[gpui_kit::test]
fn the_indeterminate_bar_crosses_its_track_from_the_first_time_it_shows(cx: &mut TestAppContext) {
    let (_, cx) = open(cx, progress, false);
    // Half a pass: from a bar's length before the 200px track to its end.
    cx.executor().advance_clock(Duration::from_millis(700));
    let bar = cx.update(|window, cx| {
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
        let bar = *window.painted_quads().last().expect("the bar is drawn");
        let scale = window.scale_factor();
        let bounds = bar.bounds;
        (
            (bounds.origin.x.0 / scale, bounds.origin.y.0 / scale),
            (bounds.size.width.0 / scale, bounds.size.height.0 / scale),
        )
    });
    assert_eq!(bar, ((67., 0.), (66., 4.)));
}
