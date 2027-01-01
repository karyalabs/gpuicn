//! One file per catalog preview. Adding a component means adding its file
//! here and one line to `previews!`; `cargo xtask new-component` does both.

pub(crate) mod prelude {
    //! Everything a preview file needs besides `crate::*`.
    #![allow(unused_imports)]
    pub(crate) use gpui_icons::{LucideAssetSource, LucideIcon, lucide};
    pub(crate) use gpui_kit::{
        App, AppContext as _, Application, Bounds, Context, Entity, InteractiveElement as _,
        IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
        Styled as _, Window, WindowBounds, WindowOptions, div, prelude::FluentBuilder as _, px,
        size,
    };
    pub(crate) use gpuicn::context_menu::context_menu;
    pub(crate) use gpuicn::{
        Button, ButtonSize, ButtonVariant, Checkbox, ThemeMode, UiTheme,
        accordion::*,
        alert_dialog::*,
        attachment::{Attachment, AttachmentStatus, attachment_group},
        avatar::{Avatar, AvatarSize, AvatarStatus},
        badge::{Badge, BadgeVariant},
        carousel::*,
        checkbox_group::*,
        collapsible::*,
        command::{CommandEvent, CommandState, command_dialog_popup},
        composer::{Composer, ComposerEvent, ComposerState, ComposerSuggestion},
        dialog::*,
        drawer::{
            Drawer, DrawerContent, DrawerSide, drawer_body, drawer_close, drawer_description,
            drawer_footer, drawer_header, drawer_title, drawer_trigger,
        },
        emoji_picker::{Emoji, EmojiCategory, EmojiPicker, EmojiPickerEvent, EmojiPickerState},
        empty::*,
        field::*,
        fieldset::*,
        form::form,
        gif_picker::{Gif, GifPicker, GifPickerEvent, GifPickerState},
        input::{Input, InputEvent, InputState},
        input_group::*,
        kbd::{Kbd, kbd_group},
        lightbox::{LightboxImage, LightboxLayout, LightboxState, lightbox},
        markdown::{CustomEmoji, EntityLinks, MarkdownImages, selection_root},
        menu::{Menu, MenuItem, MenuState},
        menubar::Menubar,
        message::{
            Message, MessageDensity, MessageHighlight, MessageStatus, Reaction, day_divider,
            message_action, message_actions, new_messages_divider,
        },
        message_list::{MessageList, MessageListState},
        meter::Meter,
        navigation_menu::navigation_menu,
        number_field::NumberField,
        otp_field::{OtpField, OtpState},
        popover::*,
        preview_card::*,
        progress::Progress,
        radio_group::*,
        scroll_area::ScrollArea,
        select::{Select, SelectItem, SelectState},
        separator::Separator,
        skeleton::Skeleton,
        slider::Slider,
        sortable::{Sortable, SortableGroup, SortableRow},
        spinner::Spinner,
        switch::Switch,
        tabs::*,
        tag::{Tag, TagVariant},
        textarea::*,
        title_bar::TitleBar,
        toast::{Notice, NoticeVariant, ToastPlacement, ToastState},
        toggle::{Toggle, ToggleVariant},
        toggle_group::*,
        toolbar::{Toolbar, ToolbarButton},
        tooltip::*,
    };
    pub(crate) use std::borrow::Cow;
}

pub(crate) mod board;
pub(crate) mod button;

use crate::Showcase;
use gpui_kit::{Context, IntoElement, Window};

macro_rules! previews {
    ($($module:ident => $variant:ident, $method:ident;)*) => {
        $(pub(crate) mod $module;)*

        /// The catalog entry the showcase renders.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub(crate) enum Demo {
            /// The home page's hero board; not a catalog entry, so not in `ALL`.
            Board,
            Icons,
            #[default]
            Button,
            $($variant,)*
        }

        impl Demo {
            /// Every preview, in catalog order.
            pub(crate) const ALL: &[Demo] = &[Demo::Icons, Demo::Button, $(Demo::$variant,)*];

            /// The module name, such as `alert_dialog`.
            pub(crate) fn slug(self) -> &'static str {
                match self {
                    Demo::Board => "board",
                    Demo::Icons => "icons",
                    Demo::Button => "button",
                    $(Demo::$variant => stringify!($module),)*
                }
            }

            /// Parses a registry name (`alert-dialog`) or module name (`alert_dialog`).
            pub(crate) fn parse(value: &str) -> Option<Self> {
                let value = value.replace('-', "_");
                if value == "board" {
                    return Some(Demo::Board);
                }
                Self::ALL.iter().copied().find(|demo| demo.slug() == value)
            }
        }

        impl Showcase {
            pub(crate) fn preview(&self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
                // A named example replaces the overview. Sidebar reads its own.
                if self.demo != Demo::Sidebar && !self.example.is_empty() {
                    if let Some(example) = crate::examples::render(self.demo.slug(), &self.example, self, window, cx) {
                        return example;
                    }
                }
                match self.demo {
                    Demo::Board => self.board_preview(window, cx).into_any_element(),
                    Demo::Icons => self.icons_preview(cx).into_any_element(),
                    Demo::Button => self.button_preview(window, cx).into_any_element(),
                    $(Demo::$variant => self.$method(window, cx).into_any_element(),)*
                }
            }
        }
    };
}

impl Demo {
    /// Previews that need a 960×600 window instead of 640×288.
    pub(crate) fn is_wide(self) -> bool {
        matches!(self, Demo::Sidebar | Demo::VirtualList | Demo::MessageList)
    }

    /// Previews that fill the window without the 16px frame.
    pub(crate) fn is_edge_to_edge(self) -> bool {
        self.is_wide() || matches!(self, Demo::Message | Demo::Board)
    }
}

previews! {
    accordion => Accordion, accordion_preview;
    alert => Alert, alert_preview;
    alert_dialog => AlertDialog, alert_dialog_preview;
    app => App, app_preview;
    attachment => Attachment, attachment_preview;
    autocomplete => Autocomplete, autocomplete_preview;
    avatar => Avatar, avatar_preview;
    avatar_group => AvatarGroup, avatar_group_preview;
    badge => Badge, badge_preview;
    calendar => Calendar, calendar_preview;
    carousel => Carousel, carousel_preview;
    checkbox => Checkbox, checkbox_preview;
    checkbox_group => CheckboxGroup, checkbox_group_preview;
    collapsible => Collapsible, collapsible_preview;
    color_picker => ColorPicker, color_picker_preview;
    combobox => Combobox, combobox_preview;
    command => Command, command_preview;
    commit_graph => CommitGraph, commit_graph_preview;
    composer => Composer, composer_preview;
    context_menu => ContextMenu, context_menu_preview;
    date_picker => DatePicker, date_picker_preview;
    date_time_picker => DateTimePicker, date_time_picker_preview;
    dialog => Dialog, dialog_preview;
    diff => Diff, diff_preview;
    drawer => Drawer, drawer_preview;
    embed => Embed, embed_preview;
    emoji_picker => EmojiPicker, emoji_picker_preview;
    empty => Empty, empty_preview;
    field => Field, field_preview;
    fieldset => Fieldset, fieldset_preview;
    form => Form, form_preview;
    gif_picker => GifPicker, gif_picker_preview;
    input => Input, input_preview;
    input_group => InputGroup, input_group_preview;
    item => Item, item_preview;
    kbd => Kbd, kbd_preview;
    lightbox => Lightbox, lightbox_preview;
    markdown => Markdown, markdown_preview;
    menu => Menu, menu_preview;
    menubar => Menubar, menubar_preview;
    message => Message, message_preview;
    message_list => MessageList, message_list_preview;
    meter => Meter, meter_preview;
    navigation_menu => NavigationMenu, navigation_menu_preview;
    number_field => NumberField, number_field_preview;
    otp_field => OtpField, otp_field_preview;
    popover => Popover, popover_preview;
    preview_card => PreviewCard, preview_card_preview;
    progress => Progress, progress_preview;
    radio_group => RadioGroup, radio_group_preview;
    resizable => Resizable, resizable_preview;
    scroll_area => ScrollArea, scroll_area_preview;
    select => Select, select_preview;
    separator => Separator, separator_preview;
    sidebar => Sidebar, sidebar_preview;
    skeleton => Skeleton, skeleton_preview;
    slider => Slider, slider_preview;
    sortable => Sortable, sortable_preview;
    spinner => Spinner, spinner_preview;
    switch => Switch, switch_preview;
    tabs => Tabs, tabs_preview;
    tag => Tag, tag_preview;
    textarea => Textarea, textarea_preview;
    title_bar => TitleBar, title_bar_preview;
    toast => Toast, toast_preview;
    toggle => Toggle, toggle_preview;
    toggle_group => ToggleGroup, toggle_group_preview;
    toolbar => Toolbar, toolbar_preview;
    tooltip => Tooltip, tooltip_preview;
    tree => Tree, tree_preview;
    virtual_list => VirtualList, virtual_list_preview;
}
