use gpui::Context;
use ui::{ListHeader, prelude::*};

use crate::{DevicePanel, devtools};

impl DevicePanel {
    /// Shortcuts to Flutter DevTools, shown while a Flutter app is running.
    pub(crate) fn render_devtools(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if !self.controls(cx).can_restart {
            return None;
        }
        let url = self.devtools_url(cx);
        let hint = if url.is_some() {
            "Opens in the browser, connected to the running app."
        } else {
            "Available as soon as the app has started."
        };
        Some(
            v_flex()
                .child(ListHeader::new("Flutter DevTools"))
                .child(
                    div().px_3().pb_1().child(
                        Label::new(hint)
                            .size(LabelSize::XSmall)
                            .color(Color::Muted),
                    ),
                )
                .child(h_flex().px_2().gap_1().flex_wrap().children(
                    devtools::PAGES.map(|(label, page)| {
                        let url = url
                            .as_deref()
                            .and_then(|url| devtools::page_url(url, page));
                        Button::new(label, label)
                            .style(ButtonStyle::Outlined)
                            .label_size(LabelSize::Small)
                            .disabled(url.is_none())
                            .on_click(move |_, _, cx| {
                                if let Some(url) = &url {
                                    cx.open_url(url);
                                }
                            })
                    }),
                ))
                .child(h_flex().px_2().pt_1().gap_1().flex_wrap().children(
                    devtools::TOGGLES.map(|(label, key)| {
                        Button::new(label, label)
                            .label_size(LabelSize::Small)
                            .disabled(url.is_none())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.send_to_selected(key, cx);
                            }))
                    }),
                )),
        )
    }
}
