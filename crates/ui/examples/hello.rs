//! The smallest gpuicn app: an Input, a Button and a Dialog on the default theme.
//! Run: cargo run -p gpuicn --example hello

use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Window,
    div, px,
};
use gpuicn::{
    app::{AppConfig, run},
    button::{Button, ButtonVariant},
    dialog::{DialogHandle, dialog, dialog_action, dialog_popup, dialog_title, dialog_trigger},
    input::{Input, InputState},
    theme::UiTheme,
};

fn main() {
    run(AppConfig::new("Hello, gpuicn"), Hello::new);
}

struct Hello {
    name: Entity<InputState>,
    greeting: DialogHandle,
}

impl Hello {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Your name"));
        Self {
            name,
            greeting: DialogHandle::new(false),
        }
    }
}

impl Render for Hello {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = UiTheme::read(cx).clone();
        let name = self.name.read(cx).value();
        let greeting = match name.trim() {
            "" => "Hello!".to_string(),
            name => format!("Hello, {name}!"),
        };
        let popup = dialog_popup("hello.popup", "Greeting", cx)
            .child(dialog_title("hello.title", cx).child(greeting))
            .child(dialog_action("hello.close", &self.greeting).label("Close"));
        let clear = cx.listener(|this, _, window, cx| {
            this.name
                .update(cx, |state, cx| state.set_value("", window, cx));
        });
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(theme.space(2.))
            .bg(theme.colors.background)
            .text_color(theme.colors.foreground)
            .font_family(theme.fonts.body.clone())
            .child(
                div()
                    .w(px(240.))
                    .child(Input::new(&self.name).aria_label("Name")),
            )
            .child(
                Button::new("hello.clear")
                    .variant(ButtonVariant::Ghost)
                    .label("Clear")
                    .on_click(clear),
            )
            .child(
                dialog_trigger("hello.open", &self.greeting)
                    .variant(ButtonVariant::Default)
                    .label("Say hello"),
            )
            .child(dialog("hello.dialog", &self.greeting, popup, window, cx))
    }
}
