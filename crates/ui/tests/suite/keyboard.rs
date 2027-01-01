//! Real keystroke coverage for shared keyboard defaults.

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, TestAppContext, VisualTestContext, Window, div,
    point, px,
};
use gpuicn::{
    Button,
    input::{Input, InputEvent, InputState},
    menu::{Menu, MenuItem, MenuState},
};

struct View(Rc<RefCell<Vec<String>>>, bool);

impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let first = self.0.clone();
        let input = self.0.clone();
        let last = self.0.clone();
        let editor = window
            .use_keyed_state("keyboard.input", cx, |window, cx| {
                let state = cx.new(|cx| InputState::new(window, cx).default_value("draft"));
                let subscription = cx.subscribe(&state, move |_, state, event, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        input.borrow_mut().push(state.read(cx).value().to_string());
                    }
                });
                (state, subscription)
            })
            .read(cx)
            .0
            .clone();
        div()
            .flex()
            .flex_col()
            .w(px(300.))
            .child(
                Button::new("first")
                    .child("First")
                    .on_click(move |_, _, _| first.borrow_mut().push("first".into())),
            )
            .child(
                Button::new("disabled")
                    .disabled(true)
                    .child("Disabled")
                    .on_click(|_, _, _| panic!("disabled button activated")),
            )
            .child(Input::new(&editor).disabled(self.1))
            .child(
                Button::new("last")
                    .child("Last")
                    .on_click(move |_, _, _| last.borrow_mut().push("last".into())),
            )
    }
}

#[gpui_kit::test]
fn tab_shift_tab_and_enter_work_across_controls(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let events = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view({
        let events = events.clone();
        move |window, _| {
            window.activate_window();
            View(events, false)
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    for keys in [
        "tab",
        "enter",
        "tab",
        "enter",
        "tab",
        "enter",
        "shift-tab",
        "enter",
    ] {
        cx.simulate_keystrokes(keys);
        cx.update(|window, cx| {
            window.dispatch_event(
                gpui_kit::PlatformInput::KeyUp(gpui_kit::KeyUpEvent {
                    keystroke: gpui_kit::Keystroke::parse(keys).unwrap(),
                }),
                cx,
            );
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    assert_eq!(*events.borrow(), ["first", "draft", "last", "draft"]);
    // A request may disable the field while it still has keyboard focus.
    view.update(cx, |view, cx| {
        view.1 = true;
        cx.notify();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_keystrokes("enter");
    assert_eq!(*events.borrow(), ["first", "draft", "last", "draft"]);
}

gpui_kit::actions!(
    keyboard_test,
    [
        /// Stands for an action the app binds in its keymap.
        Global
    ]
);

type Ran = Rc<RefCell<Vec<&'static str>>>;

/// A focused row with a context menu, a second place to focus, and an app
/// action, as a chat window has around its message menu.
struct MenuView {
    menu: Entity<MenuState>,
    row: FocusHandle,
    dialog: FocusHandle,
    ran: Ran,
}

impl Render for MenuView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let ran = self.ran.clone();
        div()
            .size_full()
            .on_action(move |_: &Global, _, _| ran.borrow_mut().push("keymap"))
            .child(div().size(px(20.)).track_focus(&self.row))
            .child(div().size(px(20.)).track_focus(&self.dialog))
            .child(
                Menu::new(&self.menu, "Message")
                    .context_area(div())
                    .disabled(true),
            )
    }
}

fn item(ran: &Ran, name: &'static str, keys: &'static str) -> MenuItem {
    let ran = ran.clone();
    let item = MenuItem::new(name, name).on_click(move |_, _, _| ran.borrow_mut().push(name));
    if keys.is_empty() {
        item
    } else {
        item.shortcut(keys)
    }
}

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
}

struct MenuTest<'a> {
    view: Entity<MenuView>,
    ran: Ran,
    cx: &'a mut VisualTestContext,
}

impl<'a> MenuTest<'a> {
    fn new(cx: &'a mut TestAppContext, items: impl FnOnce(&Ran) -> Vec<MenuItem>) -> Self {
        cx.update(gpuicn::init);
        let ran = Ran::default();
        let items = items(&ran);
        let (view, cx) = cx.add_window_view({
            let ran = ran.clone();
            |window, cx| {
                window.activate_window();
                let row = cx.focus_handle();
                row.focus(window, cx);
                MenuView {
                    menu: cx.new(|cx| MenuState::new(items, cx)),
                    row,
                    dialog: cx.focus_handle(),
                    ran,
                }
            }
        });
        let mut test = Self { view, ran, cx };
        test.draw();
        test
    }

    fn draw(&mut self) {
        draw(self.cx);
    }

    fn open(&mut self) {
        let view = self.view.clone();
        self.cx.update(|window, cx| {
            let menu = view.read(cx).menu.clone();
            menu.update(cx, |menu, cx| {
                menu.open_at(Some(point(px(100.), px(100.))), window, cx)
            });
        });
        self.draw();
        assert!(self.is_open());
    }

    fn is_open(&self) -> bool {
        self.view
            .read_with(&*self.cx, |view, cx| view.menu.read(cx).is_open())
    }

    fn press(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.draw();
    }

    /// Opens the menu, presses `keys` and returns what ran.
    fn runs(&mut self, keys: &str) -> Vec<&'static str> {
        self.open();
        self.press(keys);
        let ran = std::mem::take(&mut *self.ran.borrow_mut());
        if self.is_open() {
            self.press("escape");
        }
        ran
    }

    fn focus_dialog(&mut self) {
        let view = self.view.clone();
        self.cx
            .update(|window, cx| view.read(cx).dialog.clone().focus(window, cx));
        self.draw();
    }
}

#[gpui_kit::test]
fn a_key_shown_in_a_closed_submenu_runs_from_the_open_menu(cx: &mut TestAppContext) {
    let mut test = MenuTest::new(cx, |ran| {
        vec![
            item(ran, "Reply", "r"),
            MenuItem::submenu(
                "off",
                "Unavailable",
                [item(ran, "Hidden", "h"), item(ran, "Also quote", "q")],
            )
            .disabled(true),
            MenuItem::submenu(
                "more",
                "More",
                [
                    MenuItem::submenu(
                        "copy-as",
                        "Copy as",
                        [item(ran, "Deep quote", "q"), item(ran, "Table", "b")],
                    ),
                    item(ran, "Quote", "q"),
                    item(ran, "Other reply", "r"),
                    item(ran, "Locked", "k").disabled(true),
                ],
            ),
        ]
    });
    assert_eq!(test.runs("q"), ["Quote"], "the shallower item wins");
    assert_eq!(test.runs("b"), ["Table"], "any depth");
    assert_eq!(test.runs("r"), ["Reply"], "the open level wins");
    assert!(test.runs("h").is_empty(), "inside a disabled submenu");
    assert!(test.runs("k").is_empty(), "a disabled item");
    // From inside the submenu, its own items are the open level.
    assert_eq!(test.runs("end right r"), ["Other reply"]);

    let paths = Rc::new(RefCell::new(Vec::new()));
    let menu = test.view.read_with(&*test.cx, |view, _| view.menu.clone());
    let _subscription = test.cx.update(|_, cx| {
        let paths = paths.clone();
        cx.subscribe(&menu, move |_, event: &gpuicn::menu::MenuEvent, _| {
            paths.borrow_mut().push(event.path.clone())
        })
    });
    test.runs("b");
    assert_eq!(*paths.borrow(), [vec![2, 0, 1]]);

    // An app may fill a submenu once the menu is open.
    test.open();
    let filled = MenuItem::submenu("more", "More", [item(&test.ran, "Late", "y")]);
    test.cx
        .update(|_, cx| menu.update(cx, |menu, cx| menu.set_items([filled], cx)));
    test.press("y");
    assert_eq!(*test.ran.borrow(), ["Late"]);
}

#[gpui_kit::test]
fn a_shortcut_with_modifiers_runs_its_menu_item(cx: &mut TestAppContext) {
    let mut test = MenuTest::new(cx, |ran| {
        vec![
            item(ran, "Reply", "R"),
            item(ran, "Pop out", "shift-r"),
            item(ran, "Add reaction", "+"),
            MenuItem::submenu("more", "More", [item(ran, "Read up to here", "shift-u")]),
        ]
    });
    assert_eq!(test.runs("r"), ["Reply"]);
    assert_eq!(test.runs("shift-r"), ["Pop out"]);
    assert_eq!(test.runs("shift-u"), ["Read up to here"]);
    assert_eq!(test.runs("shift-=->+"), ["Add reaction"]);
    assert!(test.runs("u").is_empty());
    assert!(test.runs("ctrl-shift-u").is_empty());
}

#[gpui_kit::test]
fn a_submenu_shortcut_leaves_type_ahead_and_navigation_alone(cx: &mut TestAppContext) {
    let mut test = MenuTest::new(cx, |ran| {
        vec![
            item(ran, "Edit", ""),
            item(ran, "Save link", ""),
            item(ran, "Zoom", ""),
            MenuItem::submenu(
                "more",
                "More",
                [
                    item(ran, "Star", "s"),
                    item(ran, "Archive", "a"),
                    item(ran, "Wrong", "down"),
                    item(ran, "Wrong", "end"),
                    item(ran, "Wrong", "enter"),
                ],
            ),
        ]
    });
    assert_eq!(test.runs("s enter"), ["Save link"], "a label starts with S");
    assert_eq!(test.runs("s a enter"), ["Save link"], "the prefix goes on");
    assert_eq!(test.runs("s x a enter"), ["Save link"], "a mistyped letter");
    assert_eq!(test.runs("a"), ["Archive"], "no label starts with A");
    assert_eq!(test.runs("down enter"), ["Save link"]);
    assert_eq!(test.runs("end up enter"), ["Zoom"]);
}

#[gpui_kit::test]
fn a_shortcut_in_the_keymap_runs_once(cx: &mut TestAppContext) {
    let mut test = MenuTest::new(cx, |ran| {
        vec![
            item(ran, "Edit", ""),
            item(ran, "Switcher", "ctrl-k"),
            MenuItem::submenu("more", "More", [item(ran, "Jump", "ctrl-j")]),
        ]
    });
    assert_eq!(
        test.runs("ctrl-k"),
        ["Switcher"],
        "not bound: the menu runs it"
    );
    assert_eq!(test.runs("ctrl-j"), ["Jump"]);
    test.cx.update(|_, cx| {
        cx.bind_keys([
            gpui_kit::KeyBinding::new("ctrl-k", Global, None),
            gpui_kit::KeyBinding::new("ctrl-j", Global, None),
        ])
    });
    assert_eq!(test.runs("ctrl-k"), ["keymap"]);
    assert_eq!(test.runs("ctrl-j"), ["keymap"]);
}

#[gpui_kit::test]
fn a_menu_opened_from_the_keyboard_highlights_its_first_item(cx: &mut TestAppContext) {
    let mut test = MenuTest::new(cx, |ran| {
        vec![
            item(ran, "Locked", "").disabled(true),
            item(ran, "Reply", ""),
            item(ran, "Edit", ""),
            item(ran, "Save", ""),
        ]
    });
    // The pointer rests where the menu's last row will be.
    test.cx.simulate_mouse_move(
        point(px(130.), px(215.)),
        None,
        gpui_kit::Modifiers::default(),
    );
    // The app opens the menu from this key.
    test.press("shift-f10");
    assert_eq!(test.runs("enter"), ["Reply"]);
    let row = test.view.read_with(&*test.cx, |view, _| view.row.clone());
    assert!(test.cx.update(|window, _| row.is_focused(window)));
}

#[gpui_kit::test]
fn a_menu_closes_when_focus_moves_elsewhere(cx: &mut TestAppContext) {
    let mut test = MenuTest::new(cx, |ran| vec![item(ran, "Reply", "")]);
    test.open();
    test.focus_dialog();
    assert!(!test.is_open(), "a dialog took focus over the menu");
    let (menu, row, dialog) = test.view.read_with(&*test.cx, |view, cx| {
        (
            view.menu.read(cx).focus_handle(cx),
            view.row.clone(),
            view.dialog.clone(),
        )
    });
    assert!(test.cx.update(|window, _| dialog.is_focused(window)));
    // The dialog gives focus back to what had it, the closed menu, which
    // passes it on to the row.
    test.cx.update(|window, cx| menu.focus(window, cx));
    test.draw();
    assert!(test.cx.update(|window, _| row.is_focused(window)));
    assert!(!test.is_open());
}

/// A menu button, whose press moves focus to it before the click.
#[gpui_kit::test]
fn a_press_on_an_open_menus_trigger_closes_it(cx: &mut TestAppContext) {
    struct Trigger(Entity<MenuState>);
    impl Render for Trigger {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(Menu::new(&self.0, "Actions"))
        }
    }
    cx.update(gpuicn::init);
    let (view, cx) = cx.add_window_view(|window, cx| {
        window.activate_window();
        Trigger(cx.new(|cx| MenuState::new([MenuItem::new("one", "One")], cx)))
    });
    draw(cx);
    let at = point(px(12.), px(12.));
    let none = gpui_kit::Modifiers::default();
    for open in [true, false, true] {
        cx.simulate_mouse_down(at, gpui_kit::MouseButton::Left, none);
        draw(cx);
        cx.simulate_mouse_up(at, gpui_kit::MouseButton::Left, none);
        draw(cx);
        assert_eq!(
            view.read_with(cx, |view, cx| view.0.read(cx).is_open()),
            open
        );
    }
}

/// Tabs that keep the value their `on_change` reports, and every report.
struct TabsView(SharedString, Rc<RefCell<Vec<String>>>);

impl Render for TabsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpuicn::tabs::{Tab, Tabs};
        let view = cx.entity();
        let changes = self.1.clone();
        Tabs::new("teams")
            .selected(self.0.clone())
            .item(Tab::new("one", "one", "One"))
            .item(Tab::new("two", "two", "Two"))
            .on_change(move |value, _, cx| {
                changes.borrow_mut().push(value.to_string());
                let value = value.clone();
                view.update(cx, |this, cx| {
                    this.0 = value;
                    cx.notify();
                });
            })
    }
}

/// A key that lands on the tab already selected is not a change.
#[gpui_kit::test]
fn a_key_that_stays_on_the_selected_tab_reports_nothing(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let changes = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let changes = changes.clone();
        move |window, _| {
            window.activate_window();
            TabsView("one".into(), changes)
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    for keys in ["tab", "home", "end", "end", "right", "home", "home"] {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    assert_eq!(*changes.borrow(), ["two", "one"]);
}

/// Stacked tabs and toggles answer Up and Down, and not Left and Right.
#[gpui_kit::test]
fn stacked_tabs_and_toggles_move_with_up_and_down(cx: &mut TestAppContext) {
    use gpuicn::tabs::{Tab, Tabs};
    use gpuicn::toggle_group::{ToggleGroup, ToggleGroupItem};
    struct Stacked(SharedString);
    impl Render for Stacked {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let view = cx.entity();
            let report = move |value: SharedString, cx: &mut gpui_kit::App| {
                view.update(cx, |this, cx| {
                    this.0 = value;
                    cx.notify();
                })
            };
            let toggled = report.clone();
            div()
                .child(
                    Tabs::new("tabs")
                        .vertical(true)
                        .selected(self.0.clone())
                        .item(Tab::new("one", "one", "One"))
                        .item(Tab::new("two", "two", "Two"))
                        .on_change(move |value, _, cx| report(value.clone(), cx)),
                )
                .child(
                    ToggleGroup::new("toggles")
                        .vertical(true)
                        .outline(true)
                        .item(ToggleGroupItem::new("a", "a").child("A"))
                        .item(ToggleGroupItem::new("b", "b").child("B"))
                        .on_change(move |value, _, cx| toggled(value[0].clone(), cx)),
                )
        }
    }
    cx.update(gpuicn::init);
    let (view, cx) = cx.add_window_view(|window, _| {
        window.activate_window();
        Stacked("one".into())
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    for (keys, value) in [
        ("tab", "one"),
        ("right", "one"),
        ("down", "two"),
        ("up", "one"),
        ("tab", "one"),
        ("right", "one"),
        ("down", "one"),
        ("enter", "b"),
    ] {
        cx.simulate_keystrokes(keys);
        // A press counts when its key comes up.
        cx.update(|window, cx| {
            let keystroke = gpui_kit::Keystroke::parse(keys).unwrap();
            let up = gpui_kit::KeyUpEvent { keystroke };
            window.dispatch_event(gpui_kit::PlatformInput::KeyUp(up), cx);
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            view.read_with(cx, |view, _| view.0.clone()),
            value,
            "{keys}"
        );
    }
}

/// A press on nothing closes the menu and moves focus nowhere, so the row
/// the menu was opened on has it again and the next key reaches it.
#[gpui_kit::test]
fn a_press_on_nothing_gives_focus_back_to_the_row(cx: &mut TestAppContext) {
    let mut test = MenuTest::new(cx, |ran| vec![item(ran, "Reply", "r")]);
    test.open();
    test.cx
        .simulate_click(point(px(400.), px(400.)), gpui_kit::Modifiers::none());
    test.draw();
    assert!(!test.is_open());
    let view = test.view.clone();
    test.cx
        .update(|window, cx| assert!(view.read(cx).row.is_focused(window)));
}

/// A press on the backdrop of a dialog closes the menu open in it, and the
/// next one closes the dialog.
#[gpui_kit::test]
fn a_press_beside_a_menu_in_a_dialog_closes_only_the_menu(cx: &mut TestAppContext) {
    use gpuicn::dialog::{DialogHandle, dialog, dialog_popup};
    struct Host(DialogHandle, Entity<MenuState>);
    impl Render for Host {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let popup = dialog_popup("popup", "Settings", cx).child(self.1.clone());
            div()
                .size_full()
                .child(dialog("settings", &self.0, popup, window, cx))
        }
    }
    cx.update(gpuicn::init);
    let handle = DialogHandle::new(true);
    let (view, cx) = cx.add_window_view({
        let handle = handle.clone();
        |window, cx| {
            window.activate_window();
            let items = vec![MenuItem::new("rename", "Rename")];
            Host(handle, cx.new(|cx| MenuState::new(items, cx)))
        }
    });
    draw(cx);
    let menu = view.read_with(cx, |view, _| view.1.clone());
    cx.update(|window, cx| {
        menu.update(cx, |menu, cx| {
            menu.open_at(Some(point(px(300.), px(300.))), window, cx)
        })
    });
    draw(cx);
    let beside = point(px(4.), px(4.));
    cx.simulate_click(beside, gpui_kit::Modifiers::none());
    draw(cx);
    assert!(!menu.read_with(cx, |menu, _| menu.is_open()));
    assert!(handle.is_open(), "the press was the menu's");
    cx.simulate_click(beside, gpui_kit::Modifiers::none());
    draw(cx);
    assert!(!handle.is_open());
}

/// A hover popover opened by a click takes the press beside it. What comes
/// after is the dialog's: the next press, or Escape after a press inside.
#[gpui_kit::test]
fn a_press_beside_a_pinned_popover_in_a_dialog_closes_only_the_popover(cx: &mut TestAppContext) {
    use gpuicn::dialog::{DialogHandle, dialog, dialog_popup};
    use gpuicn::popover::{hover_popover, popover_popup};
    struct Host(DialogHandle);
    impl Render for Host {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let card = hover_popover("card", "Ada Lovelace")
                .trigger(div().debug_selector(|| "trigger".into()).size(px(20.)))
                .content(|_, cx| {
                    popover_popup("content", "Ada Lovelace", cx)
                        .debug_selector(|| "content".into())
                        .h(px(40.))
                });
            let popup = dialog_popup("popup", "Settings", cx).child(card).child(
                div()
                    .debug_selector(|| "blank".into())
                    .ml(px(300.))
                    .size(px(10.)),
            );
            div()
                .size_full()
                .child(dialog("settings", &self.0, popup, window, cx))
        }
    }
    cx.update(gpuicn::init);
    let handle = DialogHandle::new(true);
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        |window, _| {
            window.activate_window();
            Host(handle)
        }
    });
    draw(cx);
    let press = |at, cx: &mut VisualTestContext| {
        cx.simulate_click(at, gpui_kit::Modifiers::none());
        draw(cx);
    };
    let trigger = cx.debug_bounds("trigger").unwrap().center();
    let backdrop = point(px(4.), px(4.));
    press(trigger, cx);
    assert!(cx.debug_bounds("content").is_some());
    press(backdrop, cx);
    assert!(cx.debug_bounds("content").is_none());
    assert!(handle.is_open(), "the press was the popover's");
    press(backdrop, cx);
    assert!(!handle.is_open(), "the next one is the dialog's");

    cx.update(|window, cx| handle.open(window, cx));
    draw(cx);
    press(trigger, cx);
    let blank = cx.debug_bounds("blank").unwrap().center();
    press(blank, cx);
    assert!(cx.debug_bounds("content").is_none());
    assert!(handle.is_open());
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(!handle.is_open(), "Escape is the dialog's again");
}

/// A press that focuses something else keeps that focus.
#[gpui_kit::test]
fn a_press_on_another_control_keeps_its_focus(cx: &mut TestAppContext) {
    let mut test = MenuTest::new(cx, |ran| vec![item(ran, "Reply", "r")]);
    test.open();
    // The second 20px square down the window is the dialog's focus target.
    test.cx
        .simulate_click(point(px(10.), px(30.)), gpui_kit::Modifiers::none());
    test.draw();
    assert!(!test.is_open());
    let view = test.view.clone();
    test.cx
        .update(|window, cx| assert!(view.read(cx).dialog.is_focused(window)));
}

/// A menu opened again at another point, as by a second right-click, still
/// gives focus back to the row it was first opened on.
#[gpui_kit::test]
fn a_menu_opened_twice_gives_focus_back_to_the_row(cx: &mut TestAppContext) {
    let mut test = MenuTest::new(cx, |ran| vec![item(ran, "Reply", "r")]);
    test.open();
    test.open();
    test.press("escape");
    assert!(!test.is_open());
    let view = test.view.clone();
    test.cx
        .update(|window, cx| assert!(view.read(cx).row.is_focused(window)));
}
