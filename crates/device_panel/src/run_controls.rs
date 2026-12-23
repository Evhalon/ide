use gpui::{Action, AnyElement, App, Entity, Window};
use ui::{ButtonLike, ContextMenu, IconButton, PopoverMenu, Tooltip, prelude::*};

use crate::DevicePanel;

type MenuBuilder = fn(Entity<DevicePanel>, &mut Window, &mut App) -> Entity<ContextMenu>;

pub(crate) fn picker(
    id: &'static str,
    icon: Option<IconName>,
    label: SharedString,
    tooltip: SharedString,
    build: MenuBuilder,
    panel: &Entity<DevicePanel>,
) -> AnyElement {
    let panel = panel.clone();
    let trigger = ButtonLike::new(id)
        .size(ButtonSize::Medium)
        .aria_label(format!("{tooltip}: {label}"))
        .child(
            h_flex()
                .gap_2()
                .px_1p5()
                .children(
                    icon.map(|icon| Icon::new(icon).size(IconSize::Medium).color(Color::Muted)),
                )
                .child(div().max_w(px(200.)).child(Label::new(label).truncate()))
                .child(
                    Icon::new(IconName::ChevronDown)
                        .size(IconSize::Small)
                        .color(Color::Muted),
                ),
        );
    PopoverMenu::new((id, 0usize))
        .trigger_with_tooltip(trigger, Tooltip::text(tooltip))
        .menu(move |window, cx| Some(build(panel.clone(), window, cx)))
        .into_any_element()
}

/// Run and Stop, a little larger than the rest because they are what the capsule is for.
pub(crate) fn main_button(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    action: &dyn Action,
) -> IconButton {
    action_button(id, icon, label, action)
        .size(ButtonSize::Medium)
        .icon_size(IconSize::Custom(rems_from_px(18_f32)))
}

pub(crate) fn action_button(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    action: &dyn Action,
) -> IconButton {
    let (for_tooltip, for_click) = (action.boxed_clone(), action.boxed_clone());
    IconButton::new(id, icon)
        .size(ButtonSize::Default)
        .icon_size(IconSize::Medium)
        .aria_label(label)
        .tooltip(move |_, cx| Tooltip::for_action(label, &*for_tooltip, cx))
        .on_click(move |_, window, cx| window.dispatch_action(for_click.boxed_clone(), cx))
}
