use crate::*;
use gpuicn::avatar_group::AvatarGroup;

impl Showcase {
    pub(crate) fn avatar_preview(&self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = UiTheme::read(cx);
        // Pinned to Arya's supplied revision; AJ remains the loading/error fallback.
        let image = "https://raw.githubusercontent.com/devaryakjha/devaryakjha/6526e3d7415b2fb573ba3da4523b5c6948aa5d08/avatar.png";
        let section = |title: &'static str, row: gpui_kit::Div| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.colors.muted_foreground)
                        .child(title),
                )
                .child(row)
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(28.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(28.))
                    .child(
                        Avatar::new("preview.avatar.image")
                            .image(image)
                            .aria_label("Arya")
                            .fallback("AJ"),
                    )
                    .child(
                        Avatar::new("preview.avatar.fallback")
                            .aria_label("Initials fallback")
                            .fallback("AJ"),
                    )
                    .child(
                        [("Sam Kim", "SK"), ("Priya Nair", "PN"), ("Lee Chen", "LC"), ("Ana Lopez", "AL")]
                            .into_iter()
                            .fold(
                                AvatarGroup::new("preview.avatar.group")
                                    .size(AvatarSize::Default)
                                    .max(3)
                                    .person("Arya", Avatar::new("Arya").image(image).fallback("AJ")),
                                |group, (name, initials)| {
                                    group.person(name, Avatar::new(name).fallback(initials))
                                },
                            ),
                    ),
            )
            .child(section(
                "Presence",
                div().flex().items_center().gap(px(16.)).children(
                    [
                        ("preview.avatar.online", "Ana Lopez", "AL", AvatarStatus::Online),
                        ("preview.avatar.away", "Sam Kim", "SK", AvatarStatus::Away),
                        ("preview.avatar.dnd", "Priya Nair", "PN", AvatarStatus::Dnd),
                        ("preview.avatar.offline", "Lee Chen", "LC", AvatarStatus::Offline),
                    ]
                    .into_iter()
                    .map(|(id, name, initials, status)| {
                        Avatar::new(id)
                            .aria_label(name)
                            .fallback(initials)
                            .status(status)
                    }),
                ),
            ))
            .child(section(
                "Sizes",
                div().flex().items_center().gap(px(12.)).children(
                    [
                        ("preview.avatar.small", AvatarSize::Sm),
                        ("preview.avatar.default", AvatarSize::Default),
                        ("preview.avatar.large", AvatarSize::Lg),
                    ]
                    .into_iter()
                    .map(|(id, size)| {
                        Avatar::new(id)
                            .size(size)
                            .image(image)
                            .aria_label("Arya")
                            .fallback("AJ")
                            .status(AvatarStatus::Online)
                    }),
                ),
            ))
    }
}
