use std::sync::Arc;

use gpui::Action;
use onboarding::{ImportCursorSettings, ImportVsCodeSettings};
use ui::prelude::*;
use zed_import::ZedImportView;

use crate::{ActionLink, EmbeddedView, SettingsPage, SettingsPageItem, USER};

pub(crate) fn import_settings_page() -> SettingsPage {
    SettingsPage {
        title: "Import",
        items: Box::new([
            SettingsPageItem::SectionHeader("Zed"),
            SettingsPageItem::EmbeddedView(EmbeddedView {
                title: "Import from Zed",
                files: USER,
                render: |window, cx| {
                    window
                        .use_keyed_state("zed-import", cx, |_, cx| ZedImportView::new(cx))
                        .into_any_element()
                },
            }),
            SettingsPageItem::SectionHeader("Other Editors"),
            editor_link("Visual Studio Code", || {
                ImportVsCodeSettings { skip_prompt: false }.boxed_clone()
            }),
            editor_link("Cursor", || {
                ImportCursorSettings { skip_prompt: false }.boxed_clone()
            }),
        ]),
    }
}

/// The import runs in the workspace window, which is where its confirmation appears.
fn editor_link(name: &'static str, action: fn() -> Box<dyn Action>) -> SettingsPageItem {
    SettingsPageItem::ActionLink(ActionLink {
        title: name.into(),
        description: Some(format!("Import the settings of {name}.").into()),
        button_text: "Import".into(),
        on_click: Arc::new(move |settings_window, _, cx| {
            let Some(original_window) = settings_window.original_window else {
                return;
            };
            original_window
                .update(cx, |_, original_window, cx| {
                    original_window.activate_window();
                    original_window.dispatch_action(action(), cx);
                })
                .ok();
        }),
        files: USER,
    })
}
