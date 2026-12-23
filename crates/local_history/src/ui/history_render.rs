use gpui::{ClickEvent, Role, uniform_list};
use menu::{SelectFirst, SelectLast, SelectNext, SelectPrevious};
use ui::{Tooltip, prelude::*};

use super::{buttons, history_view::HistoryView, version_loading::ShownVersion};

const LIST_WIDTH: Pixels = px(280.);

impl HistoryView {
    fn render_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let last = self.rows.len().saturating_sub(1);
        v_flex()
            .id("history-versions")
            .key_context("LocalHistory")
            .track_focus(&self.focus_handle)
            .role(Role::ListBox)
            .aria_label("Versions")
            .flex_none()
            .w(LIST_WIDTH)
            .h_full()
            .pb_2()
            .border_r_1()
            .border_color(cx.theme().colors().border_variant)
            .on_action(cx.listener(move |this, _: &SelectNext, window, cx| {
                this.select((this.selected + 1).min(last), window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectPrevious, window, cx| {
                this.select(this.selected.saturating_sub(1), window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectFirst, window, cx| {
                this.select(0, window, cx);
            }))
            .on_action(cx.listener(move |this, _: &SelectLast, window, cx| {
                this.select(last, window, cx);
            }))
            .child(
                uniform_list(
                    "history-list",
                    self.lines.len(),
                    cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                        range.map(|line| this.render_line(line, cx)).collect()
                    }),
                )
                .track_scroll(&self.scroll_handle)
                .size_full(),
            )
    }

    fn render_version(&self, shown: &ShownVersion, cx: &mut Context<Self>) -> impl IntoElement {
        let time_ms = shown.entry.time_ms;
        let restore_label = if shown.current.is_none() {
            "Restore this file"
        } else if shown.rows.is_some() {
            "Restore these lines"
        } else {
            "Restore this version"
        };
        let restore = cx.listener(|this, _: &ClickEvent, window, cx| this.restore(window, cx));
        let header = h_flex()
            .flex_none()
            .px_4()
            .py_3()
            .gap_2()
            .border_b_1()
            .border_color(cx.theme().colors().border_variant)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        Label::new(format!(
                            "{} at {}",
                            self.clock.day(time_ms),
                            self.clock.time(time_ms)
                        ))
                        .truncate(),
                    )
                    .child(
                        Label::new(shown.entry.path.clone())
                            .size(LabelSize::Small)
                            .color(Color::Muted)
                            .truncate_start(),
                    ),
            )
            .child(
                Button::new("copy-version", "Copy")
                    .style(ButtonStyle::OutlinedGhost)
                    .tab_index(0isize)
                    .tooltip(Tooltip::text("Copy the text of this version"))
                    .on_click(cx.listener(|this, _, _, cx| this.copy(cx))),
            )
            .child(buttons::primary(
                "restore-version",
                restore_label,
                restore,
                cx,
            ));
        v_flex()
            .size_full()
            .child(header)
            .child(div().flex_1().min_h_0().child(shown.pane.editor.clone()))
    }
}

impl Render for HistoryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.rows.is_empty() {
            let text: SharedString = match &self.message {
                Some(message) => message.clone(),
                None if self.is_loading => "Loading the versions…".into(),
                None => "No versions yet. They appear here when you save a file.".into(),
            };
            return v_flex()
                .track_focus(&self.focus_handle)
                .size_full()
                .p_6()
                .gap_3()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(IconName::HistoryRerun)
                        .size(IconSize::XLarge)
                        .color(Color::Muted),
                )
                .child(Label::new(text).color(Color::Muted));
        }
        let details = match (&self.shown, &self.message) {
            (Some(shown), _) => self.render_version(shown, cx).into_any_element(),
            (None, message) => h_flex()
                .size_full()
                .p_6()
                .justify_center()
                .children(
                    message
                        .clone()
                        .map(|text| Label::new(text).color(Color::Muted)),
                )
                .into_any_element(),
        };
        h_flex()
            .size_full()
            .items_start()
            .child(self.render_list(cx))
            .child(div().flex_1().min_w_0().h_full().child(details))
    }
}
