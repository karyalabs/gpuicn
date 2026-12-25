use crate::*;
use gpuicn::item::{Item, ItemGroup, ItemSize, ItemVariant};

impl Showcase {
    pub(crate) fn item_preview(&self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .w_full()
            .max_w(px(440.0))
            .child(
                ItemGroup::new("preview.item.group")
                    .child(
                        Item::new("preview.item.motion")
                            .title("Reduce motion")
                            .description("Turns off sliding panels and fades")
                            .actions(
                                Switch::new("preview.item.motion.switch")
                                    .checked(self.checked)
                                    .aria_label("Reduce motion")
                                    .on_change(cx.listener(|this, checked: &bool, _, cx| {
                                        this.checked = *checked;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        Item::new("preview.item.folder")
                            .title("Download folder")
                            .description("~/Downloads")
                            .actions(
                                Button::new("preview.item.folder.change")
                                    .variant(ButtonVariant::Outline)
                                    .size(ButtonSize::Sm)
                                    .label("Change…"),
                            ),
                    )
                    .child(
                        Item::new("preview.item.keywords")
                            .title("Keywords")
                            .description("Words that notify you, besides your name")
                            .stacked(true)
                            .actions(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(6.0))
                                    .child(Badge::new("release").variant(BadgeVariant::Secondary))
                                    .child(Badge::new("gpui").variant(BadgeVariant::Secondary))
                                    .child(Badge::new("deploy").variant(BadgeVariant::Secondary)),
                            ),
                    ),
            )
            .child(
                Item::new("preview.item.muted")
                    .variant(ItemVariant::Muted)
                    .size(ItemSize::Sm)
                    .media(lucide(LucideIcon::Server).size(px(16.0)))
                    .title("karya.team")
                    .description("Signed in as @arya")
                    .on_click(|_, _, _| {}),
            )
    }
}
