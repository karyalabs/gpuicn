//! The sidebar around a sortable list that builds its rows as they scroll
//! into view: how the keyboard reaches them.

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    Context, Entity, IntoElement, ParentElement as _, Render, Role, ScrollHandle, Styled as _,
    TestAppContext, VisualTestContext, Window, div, point, px, test::TestQueryExt as _,
};
use gpuicn::{
    sidebar::{Sidebar, SidebarItem},
    sortable::{Sortable, SortableGroup, SortableRow},
};

/// Two groups of rows built only while in view, the open one in the
/// middle of the second, and a row that is always built.
struct Long {
    rows: [Vec<usize>; 2],
    selected: usize,
    scroll: ScrollHandle,
    built: Rc<RefCell<Vec<usize>>>,
}

impl Render for Long {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.built.borrow_mut().clear();
        let selected = self.selected;
        let groups = self.rows.iter().zip(["Favorites", "Channels"]);
        let groups = groups.map(|(rows, name)| {
            let (built, rows) = (self.built.clone(), rows.clone());
            let keep = rows.iter().position(|&row| row == selected);
            SortableGroup::new(name, name).rows_in_view(
                rows.len(),
                px(32.),
                keep,
                move |index, _| {
                    let (built, row) = (built.clone(), rows[index]);
                    SortableRow::new(("drag", row), format!("{row}"), move |_, _| {
                        built.borrow_mut().push(row);
                        SidebarItem::new(("row", row), format!("row {row}"))
                            .selected(row == selected)
                    })
                },
            )
        });
        div().w(px(200.)).h(px(320.)).child(
            Sidebar::new("nav", "Channels")
                .roving_focus(true)
                .track_scroll(&self.scroll)
                .child(Sortable::new("list", "Channels").groups(groups))
                .child(SidebarItem::new("last", "Archive")),
        )
    }
}

fn long(cx: &mut TestAppContext) -> (Entity<Long>, &mut VisualTestContext) {
    cx.update(gpuicn::init);
    let (view, cx) = cx.add_window_view(|_, _| Long {
        rows: [(0..100).collect(), (100..1000).collect()],
        selected: 500,
        scroll: Default::default(),
        built: Default::default(),
    });
    cx.update(|window, _| window.activate_window());
    settle(cx);
    (view, cx)
}

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

fn focused(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, _| {
        window
            .find_all_by_role(Role::Button)
            .into_iter()
            .find(|row| row.focused() == Some(true))
            .and_then(|row| row.label().map(str::to_string))
    })
}

fn scroll_to(y: f32, view: &Entity<Long>, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| {
        view.scroll.set_offset(point(px(0.), px(-y)));
        cx.notify();
    });
    settle(cx);
}

#[gpui_kit::test]
fn the_keyboard_reaches_rows_built_only_while_in_view(cx: &mut TestAppContext) {
    let (view, cx) = long(cx);
    assert!(view.read_with(cx, |view, _| view.built.borrow().len()) < 30);
    cx.simulate_keystrokes("tab");
    settle(cx);
    assert_eq!(focused(cx).as_deref(), Some("row 500, current destination"));
    for (key, expected) in [
        ("down", "row 501"),
        ("home", "row 0"),
        ("end", "Archive"),
        ("up", "row 999"),
        ("home", "row 0"),
        ("up", "Archive"),
        ("down", "row 0"),
        ("down", "row 1"),
    ] {
        cx.simulate_keystrokes(key);
        settle(cx);
        assert_eq!(focused(cx).as_deref(), Some(expected), "after {key}");
    }
    // From one group into the next, holding the key.
    cx.simulate_keystrokes(&["down"; 100].join(" "));
    assert_eq!(focused(cx).as_deref(), Some("row 101"));
    // The wheel takes the row out of view, and the arrows go on from it.
    scroll_to(20_000., &view, cx);
    assert_eq!(focused(cx).as_deref(), Some("row 101"));
    cx.simulate_keystrokes("up up");
    settle(cx);
    assert_eq!(focused(cx).as_deref(), Some("row 99"));
    // So they do once the row has moved in its group.
    scroll_to(20_000., &view, cx);
    view.update(cx, |view, cx| {
        view.rows[0].retain(|&row| row != 99);
        view.rows[0].insert(50, 99);
        cx.notify();
    });
    settle(cx);
    cx.simulate_keystrokes("down");
    settle(cx);
    assert_eq!(focused(cx).as_deref(), Some("row 50"));
}

#[gpui_kit::test]
fn a_tab_stop_that_is_no_longer_drawn_goes_to_the_selected_row(cx: &mut TestAppContext) {
    let (view, cx) = long(cx);
    view.update(cx, |view, cx| {
        view.selected = 2;
        cx.notify();
    });
    settle(cx);
    cx.simulate_keystrokes("tab");
    settle(cx);
    assert_eq!(focused(cx).as_deref(), Some("row 2, current destination"));
}
