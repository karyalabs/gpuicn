use crate::*;

/// Line
///
/// The line variant underlines the selected tab instead of filling it.
pub(crate) fn line(
    _view: &Showcase,
    window: &mut Window,
    cx: &mut Context<Showcase>,
) -> impl IntoElement {
    let value = window.use_keyed_state("line.value", cx, |_, _| SharedString::from("overview"));
    let selected = value.read(cx).clone();
    div()
        .w_full()
        .max_w(px(360.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            Tabs::new("line.tabs")
                .variant(TabsVariant::Line)
                .aria_label("Project")
                .selected(selected.clone())
                .item(Tab::new("line.overview", "overview", "Overview"))
                .item(Tab::new("line.activity", "activity", "Activity"))
                .item(Tab::new("line.settings", "settings", "Settings"))
                .on_change(move |next, _, cx| {
                    value.update(cx, |value, cx| {
                        *value = next.clone();
                        cx.notify();
                    })
                }),
        )
        .child(
            tabs_content("line.panel", selected.clone(), cx)
                .child(format!("The {selected} panel.")),
        )
}

/// Disabled tab
///
/// A disabled tab stays in the row but is skipped by the pointer and the arrow keys.
pub(crate) fn disabled_tab(
    _view: &Showcase,
    window: &mut Window,
    cx: &mut Context<Showcase>,
) -> impl IntoElement {
    let value = window.use_keyed_state("off.value", cx, |_, _| SharedString::from("free"));
    let selected = value.read(cx).clone();
    Tabs::new("off.tabs")
        .aria_label("Plan")
        .selected(selected)
        .item(Tab::new("off.free", "free", "Free"))
        .item(Tab::new("off.team", "team", "Team"))
        .item(Tab::new("off.enterprise", "enterprise", "Enterprise").disabled(true))
        .on_change(move |next, _, cx| {
            value.update(cx, |value, cx| {
                *value = next.clone();
                cx.notify();
            })
        })
}

/// Vertical
///
/// `vertical` stacks the tabs beside their panel. Up and Down move between
/// them.
pub(crate) fn vertical(
    _view: &Showcase,
    window: &mut Window,
    cx: &mut Context<Showcase>,
) -> impl IntoElement {
    let value = window.use_keyed_state("vertical.value", cx, |_, _| SharedString::from("general"));
    let selected = value.read(cx).clone();
    let direction = UiTheme::read(cx).direction;
    let tabs = |id: &'static str, variant: TabsVariant| {
        let value = value.clone();
        let tab = |name: &'static str, label: &'static str| {
            Tab::new(SharedString::from(format!("{id}.{name}")), name, label)
        };
        Tabs::new(id)
            .vertical(true)
            .variant(variant)
            .aria_label("Settings")
            .selected(selected.clone())
            .item(tab("general", "General"))
            .item(tab("notifications", "Notifications"))
            .item(tab("billing", "Billing"))
            .on_change(move |next, _, cx| {
                value.update(cx, |value, cx| {
                    *value = next.clone();
                    cx.notify();
                })
            })
    };
    div()
        .flex_row_in(direction)
        .items_start()
        .gap(px(24.))
        .child(tabs("vertical.tabs", TabsVariant::Default))
        .child(tabs("vertical.line", TabsVariant::Line))
        .child(
            tabs_content("vertical.panel", selected.clone(), cx)
                .w(px(120.))
                .child(format!("The {selected} panel.")),
        )
}
