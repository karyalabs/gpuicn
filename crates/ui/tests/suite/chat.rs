//! Keyboard and rendering checks for the chat components.
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_kit::{
    App, AppContext as _, Bounds, Context, Entity, EntityInputHandler as _,
    InteractiveElement as _, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    ParentElement as _, Pixels, Point, Render, ScrollDelta, ScrollEvent, Styled as _,
    TestAppContext, VisualTestContext, Window, div, point, px, size,
};
use gpuicn::{
    attachment::{Attachment, AttachmentStatus, attachment_group},
    command::{Command, CommandEvent, CommandItem, CommandState},
    composer::{Composer, ComposerEvent, ComposerState, ComposerSuggestion},
    emoji_picker::{
        COLUMNS, Emoji, EmojiCategory, EmojiPicker, EmojiPickerEvent, EmojiPickerState,
    },
    lightbox::{LightboxImage, LightboxState, lightbox},
    markdown::{markdown, selection_root},
    message::{
        Message, MessageHighlight, MessageStatus, Reaction, day_divider, new_messages_divider,
    },
    message_list::{MessageList, MessageListState},
    theme::UiTheme,
    title_bar::TitleBar,
};

/// Drags the left button from `from` through each point of `path`, and lets go at its last.
fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, path: &[Point<Pixels>]) {
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    for &at in path {
        cx.simulate_mouse_move(at, Some(MouseButton::Left), Modifiers::default());
    }
    cx.simulate_mouse_up(
        path[path.len() - 1],
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Presses once at `position` as click number `click_count`, and returns the selected text.
fn press(cx: &mut VisualTestContext, position: Point<Pixels>, click_count: usize) -> String {
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count,
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(gpui_kit::base::TextSelection::selected_text)
}

fn focus<S: 'static>(
    cx: &mut VisualTestContext,
    state: &Entity<S>,
    focus: fn(&S, &mut Window, &mut App),
) {
    cx.update(|window, cx| {
        window.activate_window();
        state.update(cx, |state, cx| focus(state, window, cx));
        window.draw(cx).clear(cx);
    });
}

struct Palette {
    state: Entity<CommandState>,
}
impl Render for Palette {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(480.)).child(Command::new(&self.state))
    }
}

#[gpui_kit::test]
fn command_filters_navigates_confirms_and_cancels(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let events = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view(|window, cx| {
        let state = cx.new(|cx| {
            CommandState::new(
                [
                    CommandItem::new("general", "General").group("Channels"),
                    CommandItem::new("random", "Random").group("Channels"),
                    CommandItem::new("archived", "Archived")
                        .group("Channels")
                        .disabled(true),
                    CommandItem::new("reload", "Reload window")
                        .group("Commands")
                        .keywords(["refresh"]),
                ],
                window,
                cx,
            )
        });
        let sink = events.clone();
        cx.subscribe(&state, move |_, _, event: &CommandEvent, _| {
            sink.borrow_mut().push(event.clone())
        })
        .detach();
        Palette { state }
    });
    cx.update(|window, cx| {
        window.activate_window();
        let state = view.read(cx).state.clone();
        state.update(cx, |state, cx| state.focus(window, cx));
        window.draw(cx).clear(cx);
    });
    cx.simulate_keystrokes("down enter");
    assert_eq!(
        events.borrow().last(),
        Some(&CommandEvent::Confirm("random".into()))
    );
    // Down wraps past the disabled item to the next group.
    cx.simulate_keystrokes("down enter");
    assert_eq!(
        events.borrow().last(),
        Some(&CommandEvent::Confirm("reload".into()))
    );

    cx.simulate_input("refr");
    cx.update(|_, cx| assert_eq!(view.read(cx).state.read(cx).matched_count(), 1));
    cx.simulate_keystrokes("enter");
    assert_eq!(
        events.borrow().last(),
        Some(&CommandEvent::Confirm("reload".into()))
    );

    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert!(view.read(cx).state.read(cx).query(cx).is_empty()));
    assert_ne!(events.borrow().last(), Some(&CommandEvent::Cancel));
    cx.simulate_keystrokes("escape");
    assert_eq!(events.borrow().last(), Some(&CommandEvent::Cancel));
}

struct Transcript {
    list: Entity<MessageListState>,
    toggled: Rc<RefCell<Vec<String>>>,
}
impl Render for Transcript {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let toggled = self.toggled.clone();
        div()
            .w(px(600.))
            .h(px(400.))
            .flex()
            .flex_col()
            .child(TitleBar::new().child("Matty"))
            .child(
                MessageList::new("transcript", &self.list, move |index, _, cx| {
                    let toggled = toggled.clone();
                    match index {
                        0 => day_divider("day", "Today", cx).into_any_element(),
                        1 => new_messages_divider("new", "New messages", cx).into_any_element(),
                        index => Message::new(("post", index))
                            .author("Arya")
                            .timestamp("10:42 AM")
                            .continuation(index % 3 == 0)
                            .highlight(if index == 4 {
                                MessageHighlight::Mention
                            } else {
                                MessageHighlight::None
                            })
                            .status(if index == 5 {
                                MessageStatus::Failed
                            } else {
                                MessageStatus::Sent
                            })
                            .on_retry(|_, _, _| {})
                            .reactions([Reaction::new("🎉", 3, true)])
                            .on_reaction(move |emoji, _, _| {
                                toggled.borrow_mut().push(emoji.to_string())
                            })
                            .child(format!("Message {index}"))
                            .child(attachment_group(
                                ("files", index),
                                [Attachment::new(("file", index), "plan.pdf")
                                    .meta("PDF · 2.4 MB")
                                    .status(AttachmentStatus::Uploading(0.4))
                                    .on_remove(|_, _, _| {})],
                                cx,
                            ))
                            .into_any_element(),
                    }
                })
                .unseen(2),
            )
    }
}

#[gpui_kit::test]
fn transcript_renders_rows_and_toggles_reactions(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let toggled = Rc::new(RefCell::new(Vec::new()));
    let sink = toggled.clone();
    let (view, cx) = cx.add_window_view(move |_, cx| Transcript {
        list: cx.new(|cx| MessageListState::new(200, cx)),
        toggled: sink,
    });
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
    view.update(cx, |view, cx| {
        view.list.update(cx, |list, cx| {
            list.prepend(50, cx);
            list.append(3, cx);
        })
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|_, cx| assert_eq!(view.read(cx).list.read(cx).item_count(), 253));
    assert!(toggled.borrow().is_empty());
    let chips = cx.update(|window, _| {
        use gpui_kit::test::TestQueryExt as _;
        window.find_all_by_label("🎉 3")
    });
    let chip = chips.last().expect("a reaction is drawn").bounds();
    cx.simulate_click(chip.center(), gpui_kit::Modifiers::default());
    assert_eq!(*toggled.borrow(), ["🎉"]);
}

/// A selection from a message's name to the end of its opening copies only
/// that, even when the message ends with the same words.
#[gpui_kit::test]
fn a_selection_that_stops_on_repeated_words_copies_only_them(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let source = "Release notes posted.\n\nAsk here.\n\nRelease notes posted.";
    give_copy_source(
        cx,
        source,
        "Release notes posted.\nAsk here.\nRelease notes posted.",
    );
    let (frame, cx) = mount_post(cx, source);
    let name = gpui_kit::point(frame.left() + px(2.), frame.top() - px(8.));
    // Beside the first paragraph, on its line.
    let first_end = gpui_kit::point(frame.right() - px(3.), frame.top() + px(8.));
    drag(
        cx,
        name,
        &[
            gpui_kit::point(frame.left() + px(20.), first_end.y),
            first_end,
        ],
    );
    cx.update(gpuicn::markdown::copy_selection);
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(
        copied.as_deref(),
        Some("Arya [10:42]: Release notes posted.")
    );
}

/// A selection from a message's name that stops before its closing emoji
/// copies only what it took, not the whole source.
#[gpui_kit::test]
fn a_selection_that_stops_before_a_closing_emoji_copies_only_its_text(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let source = "Ship it, **done**\n\n✅";
    give_copy_source(cx, source, "Ship it, done\n✅");
    let (frame, cx) = mount_post(cx, source);
    let name = gpui_kit::point(frame.left() + px(2.), frame.top() - px(8.));
    // Beside the first paragraph, short of the emoji below it.
    let first_end = gpui_kit::point(frame.right() - px(3.), frame.top() + px(8.));
    drag(
        cx,
        name,
        &[
            gpui_kit::point(frame.left() + px(20.), first_end.y),
            first_end,
        ],
    );
    cx.update(gpuicn::markdown::copy_selection);
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("Arya [10:42]: Ship it, done"));
}

/// Text selected in a focused field is what Copy takes, though messages are
/// selected too; with none selected there, the messages are.
#[gpui_kit::test]
fn copy_in_a_field_takes_its_own_selection_before_the_messages(cx: &mut TestAppContext) {
    use gpui_kit::base::ElementExt as _;
    use gpuicn::input::{Input, InputState};
    struct Chat {
        draft: Entity<InputState>,
        body: Rc<RefCell<Option<Bounds<Pixels>>>>,
    }
    impl Render for Chat {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let body = self.body.clone();
            selection_root("root").child(
                div()
                    .w(px(600.))
                    .child(
                        Message::new("post")
                            .author("Arya")
                            .timestamp("10:42 AM")
                            .copy_prefix("Arya [10:42]: ")
                            .child(
                                div()
                                    .child(markdown("body", "Hello there", cx))
                                    .on_prepaint(move |bounds, _, _| {
                                        *body.borrow_mut() = Some(bounds)
                                    }),
                            ),
                    )
                    .child(Input::new(&self.draft).aria_label("Message")),
            )
        }
    }
    cx.update(gpuicn::init);
    let body = Rc::new(RefCell::new(None));
    let sink = body.clone();
    let (view, cx) = cx.add_window_view(move |window, cx| Chat {
        draft: cx.new(|cx| InputState::new(window, cx).default_value("my draft")),
        body: sink,
    });
    cx.update(|window, cx| {
        window.activate_window();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
    let frame = body.borrow().expect("the body is drawn");
    let name = gpui_kit::point(frame.left() + px(2.), frame.top() - px(8.));
    let end = gpui_kit::point(frame.right() - px(3.), frame.center().y);
    let start = gpui_kit::point(frame.left() + px(20.), end.y);
    drag(cx, name, &[start, end]);

    let draft = cx.update(|_, cx| view.read(cx).draft.clone());
    let mut copy = |range: std::ops::Range<usize>| {
        cx.update(|window, cx| {
            draft.update(cx, |draft, cx| {
                draft.focus(window, cx);
                draft.set_selected_range(range, cx);
            });
            window.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes("secondary-c");
        cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
    };
    assert_eq!(copy(0..0).as_deref(), Some("Arya [10:42]: Hello there"));
    assert_eq!(copy(3..8).as_deref(), Some("draft"));
}

struct ClickPost {
    opened: Rc<std::cell::Cell<usize>>,
    body: Rc<RefCell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
}
impl Render for ClickPost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::base::ElementExt as _;
        let (opened, body) = (self.opened.clone(), self.body.clone());
        selection_root("root").child(
            div().w(px(600.)).child(
                Message::new("post")
                    .author("Arya")
                    .timestamp("10:42 AM")
                    .copy_prefix("Arya [10:42]: ")
                    .on_click(move |_, _, _| opened.set(opened.get() + 1))
                    .child(
                        div()
                            .child(markdown("body", "short words here", cx))
                            .on_prepaint(move |bounds, _, _| *body.borrow_mut() = Some(bounds)),
                    ),
            ),
        )
    }
}

/// A click on a message opens it at once, on its text too; a double click
/// there still selects a word, and a drag that selects text opens nothing.
#[gpui_kit::test]
fn a_click_opens_a_message_and_a_drag_over_its_text_only_selects(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let opened = Rc::new(std::cell::Cell::new(0));
    let body = Rc::new(RefCell::new(None));
    let (count, sink) = (opened.clone(), body.clone());
    let (_, cx) = cx.add_window_view(move |_, _| ClickPost {
        opened: count,
        body: sink,
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let frame = body.borrow().expect("the body is drawn");
    // "short", at the start of the line.
    let word = gpui_kit::point(frame.left() + px(8.), frame.center().y);
    press(cx, word, 1);
    assert_eq!(opened.get(), 1, "a click on text did not open the message");
    // The first click of a double click opens it; the second selects.
    press(cx, word, 1);
    assert_eq!(press(cx, word, 2).trim(), "short");
    assert_eq!(opened.get(), 2);

    let end = gpui_kit::point(frame.right() - px(3.), frame.center().y);
    drag(cx, word, &[end]);
    let selected = cx.update(gpui_kit::base::TextSelection::selected_text);
    assert!(selected.contains("words here"), "{selected:?}");
    assert_eq!(opened.get(), 2, "a drag over the text opened the message");
}

struct Selectable {
    list: Entity<MessageListState>,
    focus: gpui_kit::FocusHandle,
    selected: Rc<RefCell<Option<usize>>>,
    claimed: Rc<RefCell<Vec<String>>>,
    bodies: Rc<RefCell<std::collections::HashMap<usize, gpui_kit::Bounds<gpui_kit::Pixels>>>>,
}
impl Render for Selectable {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::base::ElementExt as _;
        let selected = *self.selected.borrow();
        let sink = self.selected.clone();
        let claimed = self.claimed.clone();
        let bodies = self.bodies.clone();
        selection_root("root").child(
            div().w(px(600.)).h(px(400.)).child(
                MessageList::new("selectable", &self.list, move |index, _, cx| {
                    if index == 0 {
                        return day_divider("day", "Today", cx).into_any_element();
                    }
                    let bodies = bodies.clone();
                    Message::new(("post", index))
                        .author("Arya")
                        .copy_prefix(format!("Arya [10:4{index}]: "))
                        .highlight(if selected == Some(index) {
                            MessageHighlight::Selected
                        } else {
                            MessageHighlight::None
                        })
                        .child(
                            div()
                                .child(markdown(
                                    ("body", index),
                                    format!("Message number {index}"),
                                    cx,
                                ))
                                .on_prepaint(move |bounds, _, _| {
                                    bodies.borrow_mut().insert(index, bounds);
                                }),
                        )
                        .into_any_element()
                })
                .track_focus(&self.focus)
                .selected(selected)
                .selectable(|index, _| index != 0)
                .on_select(move |index, _, _| *sink.borrow_mut() = *index)
                .on_key(move |event, selected, _, _| {
                    if event.keystroke.key == "e" {
                        claimed.borrow_mut().push(format!("edit {selected:?}"));
                        return true;
                    }
                    false
                }),
            ),
        )
    }
}

#[gpui_kit::test]
fn transcript_keyboard_selection_and_copy_across_rows(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let selected = Rc::new(RefCell::new(None));
    let claimed = Rc::new(RefCell::new(Vec::new()));
    let (selected_sink, claimed_sink) = (selected.clone(), claimed.clone());
    let (view, cx) = cx.add_window_view(move |_, cx| Selectable {
        list: cx.new(|cx| MessageListState::new(4, cx)),
        focus: cx.focus_handle(),
        selected: selected_sink,
        claimed: claimed_sink,
        bodies: Default::default(),
    });
    cx.update(|window, cx| {
        window.activate_window();
        window.focus(&view.read(cx).focus.clone(), cx);
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();

    // Up starts at the newest row; the divider at 0 is skipped.
    cx.simulate_keystrokes("up");
    assert_eq!(*selected.borrow(), Some(3));
    cx.simulate_keystrokes("up up up");
    assert_eq!(*selected.borrow(), Some(1));
    cx.simulate_keystrokes("down");
    assert_eq!(*selected.borrow(), Some(2));
    cx.simulate_keystrokes("e");
    assert_eq!(claimed.borrow().as_slice(), ["edit Some(2)"]);
    cx.simulate_keystrokes("escape");
    assert_eq!(*selected.borrow(), None);

    // A drag from the first body into the last selects across messages.
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let (first, last) = cx.update(|_, cx| {
        let bodies = view.read(cx).bodies.borrow();
        (bodies[&1], bodies[&3])
    });
    let start = gpui_kit::point(first.left() + px(2.), first.center().y);
    let end = gpui_kit::point(last.right() - px(2.), last.center().y);
    drag(cx, start, &[end]);
    let text = cx.update(gpui_kit::base::TextSelection::selected_text);
    assert!(text.contains("Message number 1"), "{text:?}");
    assert!(text.contains("Message number 2"), "{text:?}");
    assert!(text.contains("Message number 3"), "{text:?}");

    // Each message whose name the selection took in is one line that
    // starts with its copy prefix; the first, entered below its name, has
    // none, as its name is not highlighted.
    cx.simulate_keystrokes("secondary-c");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(
        copied.as_deref(),
        Some("Message number 1\nArya [10:42]: Message number 2\nArya [10:43]: Message number 3")
    );

    // From the first name, every message gets its prefix.
    let start = gpui_kit::point(first.left() + px(2.), first.top() - px(8.));
    drag(cx, start, &[end]);
    cx.simulate_keystrokes("secondary-c");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(
        copied.as_deref(),
        Some(
            "Arya [10:41]: Message number 1\nArya [10:42]: Message number 2\nArya [10:43]: Message number 3"
        )
    );

    // A selection inside one message copies without a prefix.
    let body = cx.update(|_, cx| view.read(cx).bodies.borrow()[&2]);
    let start = gpui_kit::point(body.left() + px(2.), body.center().y);
    let end = gpui_kit::point(body.right() - px(2.), body.center().y);
    drag(cx, start, &[end]);
    cx.simulate_keystrokes("secondary-c");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("Message number 2"));

    // A press on blank space beside a message's text starts a selection
    // from the nearest text, as in a browser, once the drag crosses text.
    let (first, middle, last) = cx.update(|_, cx| {
        let bodies = view.read(cx).bodies.borrow();
        (bodies[&1], bodies[&2], bodies[&3])
    });
    let start = gpui_kit::point(first.right() - px(2.), first.center().y);
    let end = gpui_kit::point(last.left() - px(1.), last.center().y);
    drag(
        cx,
        start,
        &[
            gpui_kit::point(middle.left() + px(4.), middle.center().y),
            end,
        ],
    );
    cx.simulate_keystrokes("secondary-c");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("Arya [10:42]: Message number 2"));
}

struct MarkdownPost {
    source: &'static str,
    body: Rc<RefCell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
}
impl Render for MarkdownPost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::base::ElementExt as _;
        let body = self.body.clone();
        selection_root("root").child(
            div().w(px(600.)).child(
                Message::new("post")
                    .author("Arya")
                    .timestamp("10:42 AM")
                    .copy_prefix("Arya [10:42]: ")
                    .copy_source("post")
                    .child(
                        div()
                            .child(markdown("body", self.source, cx))
                            .on_prepaint(move |bounds, _, _| *body.borrow_mut() = Some(bounds)),
                    ),
            ),
        )
    }
}

/// Draws a [`MarkdownPost`] and returns where its body is.
fn mount_post<'a>(
    cx: &'a mut TestAppContext,
    source: &'static str,
) -> (Bounds<Pixels>, &'a mut VisualTestContext) {
    let body = Rc::new(RefCell::new(None));
    let sink = body.clone();
    let (_, cx) = cx.add_window_view(move |_, _| MarkdownPost { source, body: sink });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let frame = body.borrow().expect("the body is drawn");
    (frame, cx)
}

fn give_copy_source(cx: &mut TestAppContext, source: &'static str, text: &'static str) {
    cx.update(|cx| {
        gpuicn::message::set_copy_sources(cx, move |key, _| {
            (key == "post").then(|| gpuicn::message::CopySource {
                source: source.into(),
                text: text.into(),
            })
        })
    });
}

#[gpui_kit::test]
fn copy_markers_are_hidden_from_screen_readers(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let (_, cx) = cx.add_window_view(|_, cx| Selectable {
        list: cx.new(|cx| MessageListState::new(3, cx)),
        focus: cx.focus_handle(),
        selected: Default::default(),
        claimed: Default::default(),
        bodies: Default::default(),
    });
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        let tree = window.debug_a11y_tree_json().expect("a tree");
        assert!(tree.contains("Message number 2"), "{tree}");
        // What a marker's text starts with.
        assert!(!tree.contains('¤'), "{tree}");
    });
}

/// Text from the middle of a group keeps no prefix, also when the drag ends
/// on the blank space beside the group, whose start marker is then the
/// nearest thing to the pointer. A drag past the group's start takes it.
#[gpui_kit::test]
fn a_drag_ending_beside_a_group_does_not_take_its_prefix(cx: &mut TestAppContext) {
    use gpui_kit::point;
    struct Group;
    impl Render for Group {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let body = gpuicn::markdown::markdown("body", "first line\n\nsecond line", cx);
            let group = gpuicn::message::selection_group("group", "Ada: ", body, cx);
            gpuicn::markdown::selection_root("root").child(
                div()
                    .w(px(400.))
                    .p(px(40.))
                    .child(group.debug_selector(|| "group".into())),
            )
        }
    }
    cx.update(gpuicn::init);
    let (_, cx) = cx.add_window_view(|_, _| Group);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let group = cx.debug_bounds("group").expect("the group is painted");
    let from = point(group.right() - px(3.), group.bottom() - px(6.));
    for (to, whole) in [
        (point(group.left() - px(20.), group.center().y), false),
        (point(group.left() + px(3.), group.top() - px(20.)), true),
    ] {
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(
            point(group.left() + px(20.), from.y),
            Some(MouseButton::Left),
            Modifiers::default(),
        );
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let copied = cx.update(gpuicn::message::selection_copy_text);
        assert!(copied.contains("second line"), "{copied:?}");
        assert_eq!(copied.starts_with("Ada: "), whole, "{copied:?}");
        cx.update(gpui_kit::base::TextSelection::clear);
    }
}

/// A drag that starts off the text of a message, on blank space inside its
/// body, selects from the nearest text, as in a browser.
#[gpui_kit::test]
fn a_drag_from_blank_space_in_a_message_selects_from_the_nearest_text(cx: &mut TestAppContext) {
    use gpui_kit::point;
    type At = fn(Bounds<Pixels>) -> Point<Pixels>;
    let cases: [(&str, &'static str, At, At, &str); 5] = [
        (
            "a code block's start padding, level with its code",
            "```\nlet x = 1;\n```",
            |frame| point(frame.left() + px(3.), frame.center().y),
            |frame| point(frame.right() - px(3.), frame.center().y),
            "let x = 1;",
        ),
        (
            "a quote's bar and padding",
            "> quoted words",
            |frame| point(frame.left() + px(2.), frame.center().y),
            |frame| point(frame.right() - px(3.), frame.center().y),
            "quoted words",
        ),
        (
            "past a line's end, dragged leftwards",
            "short line",
            |frame| point(frame.right() - px(3.), frame.center().y),
            |frame| point(frame.left() + px(1.), frame.center().y),
            "short line",
        ),
        (
            "the gap between two paragraphs, dragged down",
            "first words\n\nsecond words",
            |frame| point(frame.left() + px(1.), frame.center().y),
            |frame| point(frame.right() - px(3.), frame.bottom() - px(3.)),
            "second words",
        ),
        (
            "the gap between two paragraphs, dragged up",
            "first words\n\nsecond words",
            |frame| point(frame.right() - px(3.), frame.center().y),
            |frame| point(frame.left() + px(1.), frame.top() + px(3.)),
            "first words",
        ),
    ];
    cx.update(gpuicn::init);
    for (case, source, from, to, expected) in cases {
        let (frame, cx) = mount_post(cx, source);
        let (start, end) = (from(frame), to(frame));
        // On its way the pointer crosses the text at the start of the end's
        // line, as a real drag does.
        drag(cx, start, &[point(frame.left() + px(24.), end.y), end]);
        cx.simulate_keystrokes("secondary-c");
        let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
        assert_eq!(copied.as_deref(), Some(expected), "{case}");
    }
}

/// A double or triple click on blank space in a message's body, wherever
/// the text cursor shows, selects the nearest word or line, as in a browser.
#[gpui_kit::test]
fn double_and_triple_clicks_beside_the_text_select_the_nearest_word_or_line(
    cx: &mut TestAppContext,
) {
    use gpui_kit::point;
    type At = fn(Bounds<Pixels>) -> Point<Pixels>;
    // What a case is called, its Markdown, where the clicks land, and the
    // words and lines they may select.
    type Case = (
        &'static str,
        &'static str,
        At,
        &'static [&'static str],
        &'static [&'static str],
    );
    let cases: [Case; 4] = [
        (
            "past a line's end",
            "short words here",
            |frame| point(frame.right() - px(3.), frame.center().y),
            &["here"],
            &["short words here"],
        ),
        (
            "a code block's start padding",
            "```\nlet x = 1;\n```",
            |frame| point(frame.left() + px(3.), frame.center().y),
            &["let"],
            &["let x = 1;"],
        ),
        (
            "a quote's bar and padding",
            "> quoted words",
            |frame| point(frame.left() + px(2.), frame.center().y),
            &["quoted"],
            &["quoted words"],
        ),
        (
            "the gap between two paragraphs",
            "first words\n\nsecond words",
            |frame| point(frame.left() + px(1.), frame.center().y),
            &["first", "words", "second"],
            &["first words", "second words"],
        ),
    ];
    cx.update(gpuicn::init);
    for (case, source, at, words, lines) in cases {
        let (frame, cx) = mount_post(cx, source);
        let position = at(frame);
        press(cx, position, 1);
        let word = press(cx, position, 2);
        assert!(
            words.contains(&word.trim()),
            "{case}: a double click selected {word:?}"
        );
        let line = press(cx, position, 3);
        assert!(
            lines.contains(&line.trim()),
            "{case}: a triple click selected {line:?}"
        );
    }
}

/// A selection of a whole message, from its name to past its end, copies
/// the source the app gives for it, such as its Markdown as written.
#[gpui_kit::test]
fn a_whole_message_copies_its_source(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let source = "Run `cargo test`:\n\n```\nlet x = 1;\n```";
    give_copy_source(cx, source, "Run cargo test:\nlet x = 1;");
    let (frame, cx) = mount_post(cx, source);
    let name = gpui_kit::point(frame.left() + px(2.), frame.top() - px(8.));
    let past_end = gpui_kit::point(frame.right() - px(3.), frame.bottom() + px(4.));
    let copy = |from, to, cx: &mut gpui_kit::VisualTestContext| {
        drag(cx, from, &[frame.center(), to]);
        // A press on a name focuses nothing, so copy as Cmd+C would.
        cx.update(gpuicn::markdown::copy_selection);
        cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
    };
    assert_eq!(
        copy(name, past_end, cx).as_deref(),
        Some("Arya [10:42]: Run `cargo test`:\n\n```\nlet x = 1;\n```")
    );
    // Part of it: the rendered text.
    let inside = gpui_kit::point(frame.left() + px(1.), frame.top() + px(4.));
    let copied = copy(inside, frame.center(), cx).unwrap_or_default();
    assert!(!copied.contains('`'), "{copied:?}");
}

/// A selection from a message's name to its last word takes the whole
/// message, short of the row's end; a message that starts with a block
/// starts on the line below its prefix.
#[gpui_kit::test]
fn a_selection_to_the_last_word_copies_the_whole_message(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let source = "- Ship **it**\n- now";
    give_copy_source(cx, source, "Ship it\nnow");
    let (frame, cx) = mount_post(cx, source);
    let name = gpui_kit::point(frame.left() + px(2.), frame.top() - px(8.));
    // Beside "now", on the last line.
    let last_word = gpui_kit::point(frame.right() - px(3.), frame.bottom() - px(6.));
    drag(cx, name, &[frame.center(), last_word]);
    let selected = cx.update(gpui_kit::base::TextSelection::selected_text);
    assert!(selected.trim_end().ends_with("now"), "{selected:?}");
    cx.update(gpuicn::markdown::copy_selection);
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(
        copied.as_deref(),
        Some("Arya [10:42]:\n- Ship **it**\n- now")
    );
}

struct ComposerView {
    state: Entity<ComposerState>,
}
impl Render for ComposerView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(480.))
            .p(px(200.))
            .child(Composer::new(&self.state))
    }
}

#[gpui_kit::test]
fn composer_autocompletes_submits_and_hands_keys_to_the_app(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let events = Rc::new(RefCell::new(Vec::new()));
    let claimed = Rc::new(RefCell::new(0));
    let (view, cx) = cx.add_window_view(|window, cx| {
        let state = cx.new(|cx| ComposerState::new(6, window, cx));
        let sink = events.clone();
        cx.subscribe(
            &state,
            move |view: &mut ComposerView, _, event: &ComposerEvent, cx| {
                sink.borrow_mut().push(event.clone());
                if let ComposerEvent::Autocomplete {
                    trigger: '@',
                    query,
                } = event
                {
                    let people = ["arya", "aryan", "bo"]
                        .into_iter()
                        .filter(|name| name.starts_with(query.as_ref()))
                        // Headings sit between the rows without taking
                        // a place in the keyboard order.
                        .map(|name| {
                            ComposerSuggestion::new(format!("@{name}"), name)
                                .section(if name == "bo" { "Others" } else { "Members" })
                        });
                    view.state
                        .update(cx, |state, cx| state.set_suggestions(people, cx));
                }
            },
        )
        .detach();
        let count = claimed.clone();
        state.update(cx, |state, _| {
            state.set_on_key(move |keystroke, _, _| {
                let claim = keystroke.key == "up";
                if claim {
                    *count.borrow_mut() += 1;
                }
                claim
            })
        });
        ComposerView { state }
    });
    let state = cx.read(|cx| view.read(cx).state.clone());
    focus(cx, &state, ComposerState::focus);

    cx.simulate_input("hi @ar");
    cx.run_until_parked();
    assert!(events.borrow().contains(&ComposerEvent::Autocomplete {
        trigger: '@',
        query: "ar".into()
    }));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert!(state.read(cx).is_autocomplete_open());
        assert!(state.read(cx).caret_bounds(cx).is_some());
    });
    // Down highlights the second match; Enter accepts it instead of sending.
    cx.simulate_keystrokes("down enter");
    cx.update(|_, cx| {
        assert_eq!(state.read(cx).value(cx), "hi @aryan ");
        assert!(!state.read(cx).is_autocomplete_open());
    });
    assert!(events.borrow().contains(&ComposerEvent::Accept {
        trigger: '@',
        value: "@aryan".into()
    }));
    assert!(
        !events
            .borrow()
            .iter()
            .any(|event| matches!(event, ComposerEvent::Submit(_)))
    );

    // Escape dismisses the popup until the caret leaves the trigger.
    cx.simulate_input("@b");
    cx.run_until_parked();
    cx.update(|_, cx| assert!(state.read(cx).is_autocomplete_open()));
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert!(!state.read(cx).is_autocomplete_open()));
    cx.simulate_input("o");
    cx.update(|_, cx| assert!(!state.read(cx).is_autocomplete_open()));

    // The app's key hook runs first; Shift+Enter adds a line; Enter sends.
    cx.simulate_keystrokes("up");
    assert_eq!(*claimed.borrow(), 1);
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("ok");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        events.borrow().last(),
        Some(&ComposerEvent::Submit("hi @aryan @bo\nok".into()))
    );

    // Insert, wrap and selection helpers work at the caret.
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_value("make it bold", window, cx);
            state.set_selection(8..12, cx);
            state.wrap_selection("**", "**", window, cx);
            assert_eq!(state.value(cx), "make it **bold**");
            assert_eq!(state.selection(cx), 10..14);
            state.set_selection(16..16, cx);
            state.insert("!", window, cx);
            assert_eq!(state.value(cx), "make it **bold**!");
            assert!(!state.is_composing(window, cx));
        });
    });
}

/// Marks `text` in the editor, as an input method does before it commits.
fn compose(cx: &mut VisualTestContext, state: &Entity<ComposerState>, text: &str) {
    cx.update(|window, cx| {
        let input = state.read(cx).input().clone();
        input.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, text, None, window, cx)
        });
        assert!(state.update(cx, |state, cx| state.is_composing(window, cx)));
    });
    cx.run_until_parked();
}

/// A Korean keyboard keeps the last syllable marked until the next one, so a
/// name is picked, or a word made bold, while text is still marked.
#[gpui_kit::test]
fn composer_edits_leave_marked_text_whole(cx: &mut TestAppContext) {
    let (state, _, cx) = open_people(cx, 3);
    compose(cx, &state, "김");
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            assert!(state.is_autocomplete_open());
            state.accept(1, window, cx);
            assert_eq!(state.value(cx), "@1 ");
            assert!(!state.is_composing(window, cx));
        })
    });

    compose(cx, &state, "안녕");
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.wrap_selection("**", "**", window, cx);
            assert_eq!(state.value(cx), "@1 안녕****");
            assert_eq!(state.selection(cx), 11..11);
        })
    });

    compose(cx, &state, "요");
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.insert("👋", window, cx);
            assert_eq!(state.value(cx), "@1 안녕**요👋**");
        })
    });
}

/// Opens `count` suggestions in three runs, with a leading slot that counts
/// the rows built and marks where they are drawn.
fn open_people(
    cx: &mut TestAppContext,
    count: usize,
) -> (
    Entity<ComposerState>,
    Rc<Cell<usize>>,
    &mut VisualTestContext,
) {
    cx.update(gpuicn::init);
    let (view, cx) = cx.add_window_view(|window, cx| ComposerView {
        state: cx.new(|cx| ComposerState::new(6, window, cx)),
    });
    let state = cx.read(|cx| view.read(cx).state.clone());
    let built = Rc::new(Cell::new(0));
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            let built = built.clone();
            state.set_suggestion_leading(move |person, _, _| {
                built.set(built.get() + 1);
                let value = person.value.to_string();
                Some(div().size_4().debug_selector(|| value).into_any_element())
            });
            state.set_value("@", window, cx);
            let people = (0..count).map(|index| {
                let person =
                    ComposerSuggestion::new(format!("@{index}"), format!("Person {index}"));
                match index {
                    0..9 => person.section("Members"),
                    9..12 => person,
                    _ => person.section("Others"),
                }
            });
            state.set_suggestions(people, cx);
        })
    });
    focus(cx, &state, ComposerState::focus);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (state, built, cx)
}

#[gpui_kit::test]
fn composer_builds_only_the_suggestions_in_view(cx: &mut TestAppContext) {
    let (state, built, cx) = open_people(cx, 5_000);
    // The arrows wrap to the end of the list and back.
    for key in ["down", "up", "up", "up", "down"] {
        cx.simulate_keystrokes(key);
        built.set(0);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!((6..=10).contains(&built.get()), "{key}: {}", built.get());
    }
    cx.simulate_keystrokes("enter");
    cx.update(|_, cx| assert_eq!(state.read(cx).value(cx), "@4999 "));
}

#[gpui_kit::test]
fn composer_draws_the_same_suggestions_with_and_without_a_screen_reader(
    all: &mut TestAppContext,
    some: &mut TestAppContext,
) {
    const COUNT: usize = 60;
    for (unit, scale) in [(4., 1.), (4.6, 1.5)] {
        let (all_state, _, all) = open_people(all, COUNT);
        all.simulate_accessibility_activation();
        let (some_state, _, some) = open_people(some, COUNT);
        let names: Vec<&'static str> = (0..COUNT)
            .map(|index| &*format!("@{index}").leak())
            .collect();
        let mut list = Bounds::default();
        // Does the same in both windows and compares what they draw.
        let mut both = |step: &str, act: &dyn Fn(&mut VisualTestContext)| {
            let mut highlighted = Vec::new();
            for (state, cx) in [(&all_state, &mut *all), (&some_state, &mut *some)] {
                act(cx);
                cx.run_until_parked();
                highlighted.push(cx.read(|cx| {
                    let state = state.read(cx);
                    state.highlighted_suggestion().map(|one| one.value.clone())
                }));
            }
            assert_eq!(highlighted[0], highlighted[1], "{step}");
            // The mark is centered in the first row, which is under a heading.
            let mark = all.debug_bounds("@0").expect("the first row is built");
            if step == "open" {
                list = Bounds::new(
                    point(
                        mark.left() - px(1. + 3. * unit),
                        mark.center().y - px(1. + 12. * unit),
                    ),
                    size(px(72. * unit), px(56. * unit)),
                );
            }
            for name in &names {
                let expected = all.debug_bounds(name).expect("every row is built");
                match some.debug_bounds(name) {
                    Some(bounds) => assert_eq!(bounds, expected, "{step}: {name}"),
                    None => assert!(!list.intersects(&expected), "{step}: {name} is missing"),
                }
            }
            let highlighted = highlighted[0].as_ref().expect("the list is open");
            let mark = names
                .iter()
                .find(|name| **name == highlighted.as_ref())
                .and_then(|name| all.debug_bounds(name))
                .expect("every row is built");
            (list, mark)
        };
        let half = px(4. * unit - 1.);
        let in_view = |step: &str, (list, mark): (Bounds<Pixels>, Bounds<Pixels>)| {
            assert!(
                mark.center().y - half >= list.top() && mark.center().y + half <= list.bottom(),
                "{step}: the highlighted row at {mark:?} is out of {list:?}"
            );
        };

        let (list, _) = both("open", &|cx| {
            cx.simulate_scale_factor_change(scale);
            cx.update(|_, cx| {
                let mut theme = UiTheme::read(cx).clone();
                theme.spacing.unit = px(unit);
                UiTheme::set(cx, theme);
            });
        });
        // Past every heading, around the end, and back.
        for key in ["down", "up"] {
            for step in 0..COUNT + 3 {
                let step = format!("{key} {step}");
                in_view(&step, both(&step, &|cx| cx.simulate_keystrokes(key)));
            }
        }
        // The wheel leaves the highlight behind; the pointer brings it back.
        for delta in [-150., -400., -5_000., 700., 5_000., -250.] {
            let position = list.center();
            both(&format!("wheel {delta}"), &|cx| {
                cx.simulate_event(ScrollEvent {
                    position,
                    delta: ScrollDelta::Pixels(point(px(0.), px(delta))),
                    ..Default::default()
                })
            });
            let step = format!("hover after {delta}");
            let at = position + point(px(3.), px(3.));
            let drawn = both(&step, &|cx| {
                cx.simulate_mouse_move(at, None, Modifiers::default())
            });
            in_view(&step, drawn);
        }
        let expected = some.read(|cx| {
            let one = some_state.read(cx).highlighted_suggestion().cloned();
            format!("{} ", one.expect("the list is open").value)
        });
        some.simulate_click(list.center() + point(px(3.), px(3.)), Modifiers::default());
        some.update(|_, cx| assert_eq!(some_state.read(cx).value(cx), expected));
    }
}

struct CappedComposer {
    state: Entity<ComposerState>,
    cap: gpui_kit::Pixels,
}
impl Render for CappedComposer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(480.)).child(
            div()
                .debug_selector(|| "composer".into())
                .child(Composer::new(&self.state).max_height(self.cap)),
        )
    }
}

/// A pixel cap follows the window without rebuilding the state, so the draft
/// survives (karyalabs/gpuicn#101).
#[gpui_kit::test]
fn composer_cap_follows_max_height_and_keeps_the_draft(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let (view, cx) = cx.add_window_view(|window, cx| CappedComposer {
        state: cx.new(|cx| ComposerState::new(4, window, cx)),
        cap: px(216.),
    });
    let draft = (1..=20)
        .map(|line| format!("line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let draw = |cx: &mut gpui_kit::VisualTestContext| {
        for _ in 0..3 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.run_until_parked();
        }
    };
    cx.update(|window, cx| {
        let state = view.read(cx).state.clone();
        state.update(cx, |state, cx| state.set_value(draft.clone(), window, cx));
    });
    draw(cx);
    let tall = cx
        .debug_bounds("composer")
        .expect("composer drew")
        .size
        .height;
    let rows = cx.update(|_, cx| view.read(cx).state.read(cx).max_rows());
    assert!(rows > 4, "the pixel cap replaced the row cap: {rows}");
    assert!(
        tall <= px(216.) + px(2.),
        "the box stays under the cap: {tall:?}"
    );

    view.update(cx, |view, cx| {
        view.cap = px(100.);
        cx.notify();
    });
    draw(cx);
    let short = cx
        .debug_bounds("composer")
        .expect("composer drew")
        .size
        .height;
    assert!(
        short < tall,
        "a lower cap shrinks the box: {short:?} < {tall:?}"
    );
    cx.update(|_, cx| {
        let state = view.read(cx).state.read(cx);
        assert!(state.max_rows() < rows);
        assert_eq!(state.value(cx), draft.as_str());
    });
}

struct PickerView {
    state: Entity<EmojiPickerState>,
}
impl Render for PickerView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(EmojiPicker::new(&self.state))
    }
}

#[gpui_kit::test]
fn emoji_picker_searches_navigates_and_picks(cx: &mut TestAppContext) {
    use gpui_icons::LucideIcon;
    cx.update(gpuicn::init);
    let events = Rc::new(RefCell::new(Vec::new()));
    let smileys: Vec<Emoji> = (0..COLUMNS + 3)
        .map(|index| Emoji::new(format!("smile_{index}"), "🙂"))
        .collect();
    let (view, cx) = cx.add_window_view(|window, cx| {
        let state = cx.new(|cx| {
            let mut state = EmojiPickerState::new(
                [
                    EmojiCategory::new("Smileys", LucideIcon::FaceSlightlySmiling, smileys),
                    EmojiCategory::new(
                        "Activities",
                        LucideIcon::Sparkles,
                        [Emoji::new("tada", "🎉").keywords(["party"])],
                    ),
                ],
                window,
                cx,
            );
            state.set_custom([("parrot".into(), "parrot.gif".into())], cx);
            state.set_recents(["tada", "missing"], cx);
            state
        });
        let sink = events.clone();
        cx.subscribe(&state, move |_, _, event: &EmojiPickerEvent, _| {
            sink.borrow_mut().push(event.clone())
        })
        .detach();
        PickerView { state }
    });
    let state = cx.read(|cx| view.read(cx).state.clone());
    focus(cx, &state, EmojiPickerState::focus);
    let highlighted = |cx: &mut gpui_kit::VisualTestContext| {
        cx.update(|_, cx| state.read(cx).highlighted().map(|emoji| emoji.name.clone()))
    };

    // Recents come first and skip names the catalog lacks; custom emoji are listed.
    cx.update(|_, cx| assert_eq!(state.read(cx).visible_count(), 1 + COLUMNS + 3 + 1 + 1));
    assert_eq!(highlighted(cx).as_deref(), Some("tada"));
    // Down from the one-emoji recents row enters the first category.
    cx.simulate_keystrokes("down right");
    assert_eq!(highlighted(cx).as_deref(), Some("smile_1"));
    cx.simulate_keystrokes("down");
    assert_eq!(
        highlighted(cx).as_deref(),
        Some(format!("smile_{}", COLUMNS + 1).as_str())
    );
    cx.simulate_keystrokes("enter");
    assert_eq!(
        events.borrow().last(),
        Some(&EmojiPickerEvent::Pick(
            format!("smile_{}", COLUMNS + 1).into()
        ))
    );

    // One character does not filter; two do, and keywords match too.
    cx.simulate_input("p");
    cx.update(|_, cx| assert_eq!(state.read(cx).visible_count(), COLUMNS + 6));
    cx.simulate_input("a");
    cx.update(|_, cx| assert_eq!(state.read(cx).visible_count(), 2));
    // A name that starts with the query ranks before a keyword match.
    assert_eq!(highlighted(cx).as_deref(), Some("parrot"));
    cx.simulate_keystrokes("right enter");
    assert_eq!(
        events.borrow().last(),
        Some(&EmojiPickerEvent::Pick("tada".into()))
    );

    // Escape clears the query first, then cancels.
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert!(state.read(cx).query(cx).is_empty()));
    cx.simulate_keystrokes("escape");
    assert_eq!(events.borrow().last(), Some(&EmojiPickerEvent::Cancel));

    // Recents set after a pick wait for the next open, so the grid holds still.
    cx.update(|_, cx| state.update(cx, |state, cx| state.set_recents(["tada", "smile_0"], cx)));
    cx.update(|_, cx| assert_eq!(state.read(cx).visible_count(), 1 + COLUMNS + 3 + 1 + 1));
    cx.update(|window, cx| state.update(cx, |state, cx| state.open(window, cx)));
    cx.update(|_, cx| assert_eq!(state.read(cx).visible_count(), 2 + COLUMNS + 3 + 1 + 1));
    // Before any pick, recents apply at once.
    cx.update(|_, cx| state.update(cx, |state, cx| state.set_recents(["tada"], cx)));
    cx.update(|_, cx| assert_eq!(state.read(cx).visible_count(), 1 + COLUMNS + 3 + 1 + 1));
}

struct ViewerView {
    handle: gpuicn::dialog::DialogHandle,
    state: Entity<LightboxState>,
}
impl Render for ViewerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size(px(800.)).child(lightbox(
            "viewer",
            &self.handle,
            &self.state,
            [],
            window,
            cx,
        ))
    }
}

#[gpui_kit::test]
fn lightbox_pages_zooms_and_closes_from_the_keyboard(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let (view, cx) = cx.add_window_view(|_, cx| ViewerView {
        handle: gpuicn::dialog::DialogHandle::new(false),
        state: cx.new(|_| {
            LightboxState::new(
                ["a.png", "b.png", "c.png"].map(|name| LightboxImage::new(name, name)),
            )
        }),
    });
    let (handle, state) = cx.update(|window, cx| {
        window.activate_window();
        let view = view.read(cx);
        let (handle, state) = (view.handle.clone(), view.state.clone());
        state.update(cx, |state, cx| state.show(1, cx));
        handle.open(window, cx);
        window.draw(cx).clear(cx);
        (handle, state)
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_keystrokes("right");
    cx.update(|_, cx| assert_eq!(state.read(cx).index(), 2));
    cx.simulate_keystrokes("right left left");
    cx.update(|_, cx| assert_eq!(state.read(cx).index(), 1));
    cx.simulate_keystrokes("+ +");
    cx.update(|_, cx| assert!(state.read(cx).zoom() > 1.5));
    cx.simulate_keystrokes("0");
    cx.update(|_, cx| assert_eq!(state.read(cx).zoom(), 1.));
    cx.simulate_keystrokes("escape");
    assert!(!handle.is_open());
}

#[gpui_kit::test]
fn emoji_picker_skin_tones_and_frequently_used(cx: &mut TestAppContext) {
    use gpui_icons::LucideIcon;
    cx.update(gpuicn::init);
    let events = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view(|window, cx| {
        let state = cx.new(|cx| {
            let mut state = EmojiPickerState::new(
                [EmojiCategory::new(
                    "People",
                    LucideIcon::Hand,
                    [
                        Emoji::new("wave", "👋").skin_tones(
                            ["🏻", "🏼", "🏽", "🏾", "🏿"].iter().enumerate().map(
                                |(tone, modifier)| {
                                    Emoji::new(
                                        format!("wave_tone{}", tone + 1),
                                        format!("👋{modifier}"),
                                    )
                                },
                            ),
                        ),
                        Emoji::new("eyes", "👀"),
                    ],
                )],
                window,
                cx,
            );
            // Frequently used comes before recents; a tone variant's name finds its base.
            state.set_frequent(["eyes"], cx);
            state.set_recents(["wave_tone3", "eyes"], cx);
            state
        });
        let sink = events.clone();
        cx.subscribe(&state, move |_, _, event: &EmojiPickerEvent, _| {
            sink.borrow_mut().push(event.clone())
        })
        .detach();
        PickerView { state }
    });
    let state = cx.read(|cx| view.read(cx).state.clone());
    focus(cx, &state, EmojiPickerState::focus);
    // eyes (frequent), wave + eyes (recent), wave + eyes (People).
    cx.update(|_, cx| assert_eq!(state.read(cx).visible_count(), 5));
    cx.simulate_keystrokes("right enter");
    assert_eq!(
        events.borrow().last(),
        Some(&EmojiPickerEvent::Pick("wave".into()))
    );
    cx.update(|_, cx| state.update(cx, |state, cx| state.set_skin_tone(Some(2), cx)));
    cx.simulate_keystrokes("enter");
    assert_eq!(
        events.borrow().last(),
        Some(&EmojiPickerEvent::Pick("wave_tone3".into()))
    );
    // Emoji without variants are unchanged.
    cx.simulate_keystrokes("right enter");
    assert_eq!(
        events.borrow().last(),
        Some(&EmojiPickerEvent::Pick("eyes".into()))
    );
}

#[gpui_kit::test]
fn composer_opens_suggestions_for_an_app_chosen_range(cx: &mut TestAppContext) {
    cx.update(gpuicn::init);
    let events = Rc::new(RefCell::new(Vec::new()));
    let (view, cx) = cx.add_window_view(|window, cx| {
        let state = cx.new(|cx| ComposerState::new(6, window, cx));
        let sink = events.clone();
        cx.subscribe(
            &state,
            move |view: &mut ComposerView, state, event: &ComposerEvent, cx| {
                sink.borrow_mut().push(event.clone());
                if let ComposerEvent::Change = event {
                    let text = state.read(cx).value(cx);
                    if let Some(argument) = text.strip_prefix("/jira create ") {
                        let start = text.len() - argument.len();
                        let projects = ["APP", "API", "WEB"]
                            .into_iter()
                            .filter(|name| name.starts_with(&argument.to_uppercase()))
                            .map(|name| ComposerSuggestion::new(name, name));
                        view.state.update(cx, |state, cx| {
                            state.open_suggestions(start..text.len(), projects, cx)
                        });
                    }
                }
            },
        )
        .detach();
        ComposerView { state }
    });
    let state = cx.read(|cx| view.read(cx).state.clone());
    focus(cx, &state, ComposerState::focus);

    // Spaces and the trigger rules do not matter: the app chose the range.
    cx.simulate_input("/jira create a");
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert!(state.read(cx).is_autocomplete_open());
        assert_eq!(state.read(cx).suggestion_range(), Some(13..14));
    });
    cx.simulate_keystrokes("down enter");
    cx.update(|_, cx| {
        assert_eq!(state.read(cx).value(cx), "/jira create API ");
        assert!(!state.read(cx).is_autocomplete_open());
    });
    assert!(events.borrow().contains(&ComposerEvent::AcceptRange {
        range: 13..14,
        value: "API".into()
    }));
    assert!(
        !events
            .borrow()
            .iter()
            .any(|event| matches!(event, ComposerEvent::Submit(_)))
    );

    // Escape closes it; close_suggestions hands control back to triggers.
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_value("/jira create ", window, cx);
            state.open_suggestions(13..13, [ComposerSuggestion::new("APP", "APP")], cx);
        })
    });
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert!(!state.read(cx).is_autocomplete_open()));
    assert_eq!(
        events.borrow().last(),
        Some(&ComposerEvent::AutocompleteClosed)
    );
}
