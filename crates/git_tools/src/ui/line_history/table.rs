use std::ops::Range;

use gpui::{Context, Role, uniform_list};
use menu::{SelectFirst, SelectLast, SelectNext, SelectPrevious};
use time::{OffsetDateTime, UtcOffset};
use ui::prelude::*;

use super::LineHistoryView;

const ROW_HEIGHT: Rems = Rems(2.);
const COLUMNS: [(&str, Option<Rems>); 4] = [
    ("Version", Some(Rems(6.))),
    ("Date", Some(Rems(10.))),
    ("Author", Some(Rems(12.))),
    ("Commit Message", None),
];

/// Day, month, year and time on this computer.
pub(super) fn format_date(timestamp: i64) -> String {
    let Ok(date) = OffsetDateTime::from_unix_timestamp(timestamp) else {
        return String::new();
    };
    let date = date.to_offset(UtcOffset::local_offset_at(date).unwrap_or(UtcOffset::UTC));
    format!(
        "{:02}/{:02}/{:04}, {:02}:{:02}",
        date.day(),
        u8::from(date.month()),
        date.year(),
        date.hour(),
        date.minute()
    )
}

fn cells(texts: [SharedString; 4], color: Color) -> impl Iterator<Item = Div> {
    COLUMNS
        .into_iter()
        .zip(texts)
        .map(move |((_, width), text)| {
            div()
                .min_w_0()
                .map(|this| match width {
                    Some(width) => this.w(width).flex_none(),
                    None => this.flex_1(),
                })
                .child(
                    Label::new(text)
                        .size(LabelSize::Small)
                        .color(color)
                        .truncate(),
                )
        })
}

impl LineHistoryView {
    pub(super) fn render_table(&self, cx: &mut Context<Self>) -> AnyElement {
        let count = self.list().map_or(0, |list| list.len());
        let selected = self.list().map_or(0, |list| list.selected_row());
        let last = count.saturating_sub(1);
        let titles = COLUMNS.map(|(title, _)| SharedString::from(title));
        v_flex()
            .id("line-history-table")
            .key_context("LineHistory")
            .track_focus(&self.focus_handle)
            .role(Role::ListBox)
            .aria_label("Revisions")
            .flex_1()
            .min_h_0()
            .on_action(cx.listener(move |this, _: &SelectNext, window, cx| {
                this.select((selected + 1).min(last), window, cx);
            }))
            .on_action(cx.listener(move |this, _: &SelectPrevious, window, cx| {
                this.select(selected.saturating_sub(1), window, cx);
            }))
            .on_action(cx.listener(|this, _: &SelectFirst, window, cx| {
                this.select(0, window, cx);
            }))
            .on_action(cx.listener(move |this, _: &SelectLast, window, cx| {
                this.select(last, window, cx);
            }))
            .child(
                h_flex()
                    .flex_none()
                    .px_4()
                    .pb_1()
                    .gap_3()
                    .children(cells(titles, Color::Muted)),
            )
            .child(
                uniform_list(
                    "line-history-rows",
                    count,
                    cx.processor(|this, range: Range<usize>, _, cx| {
                        range.map(|row| this.render_row(row, cx)).collect()
                    }),
                )
                .track_scroll(&self.scroll_handle)
                .flex_1()
                .min_h_0(),
            )
            .into_any_element()
    }

    fn render_row(&self, row: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some((list, revision)) = self.list().and_then(|list| Some((list, list.get(row)?)))
        else {
            return div().h(ROW_HEIGHT).into_any_element();
        };
        let is_selected = row == list.selected_row();
        let texts = [
            revision.short_sha().to_string(),
            format_date(revision.timestamp),
            revision.author.clone(),
            revision.subject.clone(),
        ];
        let colors = cx.theme().colors();
        let (selected, hover) = (colors.element_selected, colors.element_hover);
        let content = h_flex()
            .id(("line-history-row", row))
            .role(Role::ListBoxOption)
            .aria_label(texts.join(", "))
            .aria_selected(is_selected)
            .size_full()
            .px_2()
            .gap_3()
            .rounded_md()
            .cursor_pointer()
            .map(|this| match is_selected {
                true => this.bg(selected),
                false => this.hover(|style| style.bg(hover)),
            })
            .children(cells(texts.map(SharedString::from), Color::Default))
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus_handle, cx);
                this.select(row, window, cx);
            }));
        div()
            .h(ROW_HEIGHT)
            .w_full()
            .px_2()
            .py_px()
            .child(content)
            .into_any_element()
    }
}
