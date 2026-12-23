use auto_update_ui::UpdateSettings;
use ui::prelude::*;

use crate::{EmbeddedView, SettingField, SettingItem, SettingsPage, SettingsPageItem, USER};

pub(crate) fn updates_settings_page() -> SettingsPage {
    SettingsPage {
        title: "Updates",
        items: Box::new([
            SettingsPageItem::SectionHeader("Version"),
            SettingsPageItem::EmbeddedView(EmbeddedView {
                title: "Check for Updates",
                files: USER,
                render: |window, cx| {
                    window
                        .use_keyed_state("update-settings", cx, |_, cx| UpdateSettings::new(cx))
                        .into_any_element()
                },
            }),
            SettingsPageItem::SectionHeader("Automatic Updates"),
            SettingsPageItem::SettingItem(SettingItem {
                title: "Look for Updates Automatically",
                description: "Look for a newer version at launch and every hour. Nothing is installed until you ask.",
                field: Box::new(SettingField {
                    organization_override: None,
                    json_path: Some("auto_update"),
                    pick: |settings_content| settings_content.auto_update.as_ref(),
                    write: |settings_content, value, _| {
                        settings_content.auto_update = value;
                    },
                }),
                metadata: None,
                files: USER,
            }),
        ]),
    }
}
