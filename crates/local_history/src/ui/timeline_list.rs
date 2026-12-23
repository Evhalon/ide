//! The rows of the list, with a title for each day.

use std::path::Path;

use gpui::{AnyElement, Context, FontWeight, Role};
use ui::prelude::*;

use super::{
    history_view::{HistoryView, Target},
    when::Clock,
};
use crate::{application::timeline::TimelineRow, domain::entry::EntryKind};

/// Days and entries share a height, because they live in a uniform list.
const LINE_HEIGHT: Rems = Rems(3.25);

pub enum ListLine {
    Day(SharedString),
    /// The index of a row of the timeline.
    Entry(usize),
}

pub fn lines_by_day(rows: &[TimelineRow], clock: &Clock) -> Vec<ListLine> {
    let mut lines = Vec::new();
    let mut current_day = None;
    for (index, row) in rows.iter().enumerate() {
        let day = clock.day(row.entry.time_ms);
        if current_day.as_ref() != Some(&day) {
            lines.push(ListLine::Day(day.clone().into()));
            current_day = Some(day);
        }
        lines.push(ListLine::Entry(index));
    }
    lines
}

pub fn icon(kind: EntryKind) -> IconName {
    match kind {
        EntryKind::Original => IconName::FileTextOutlined,
        EntryKind::Saved => IconName::Pencil,
        EntryKind::External => IconName::RotateCcw,
        EntryKind::Deleted => IconName::Trash,
        EntryKind::Label => IconName::Bookmark,
    }
}

impl HistoryView {
    pub(super) fn render_line(&self, line: usize, cx: &mut Context<Self>) -> AnyElement {
        match self.lines.get(line) {
            Some(ListLine::Day(day)) => h_flex()
                .h(LINE_HEIGHT)
                .px_4()
                .pb_2()
                .items_end()
                .child(
                    Label::new(day.clone())
                        .size(LabelSize::Small)
                        .color(Color::Muted),
                )
                .into_any_element(),
            Some(ListLine::Entry(index)) => self.render_entry(*index, cx),
            None => div().h(LINE_HEIGHT).into_any_element(),
        }
    }

    fn render_entry(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.rows.get(index) else {
            return div().h(LINE_HEIGHT).into_any_element();
        };
        let entry = &row.entry;
        let is_selected = index == self.selected;
        let time = self.clock.time(entry.time_ms);
        let relative = self.clock.relative(entry.time_ms);
        let is_file_of_project =
            matches!(self.target, Target::Project) && entry.kind != EntryKind::Label;
        let (title, details) = if is_file_of_project {
            let name = Path::new(&entry.path).file_name().unwrap_or_default();
            let details = format!("{}, {time}, {relative}", entry.title());
            (name.to_string_lossy().into_owned(), details)
        } else {
            (entry.title(), format!("{time}, {relative}"))
        };
        let colors = cx.theme().colors();
        let (selected, hover) = (colors.element_selected, colors.element_hover);
        let content = h_flex()
            .id(("history-entry", index))
            .role(Role::ListBoxOption)
            .aria_label(format!("{title}, {details}"))
            .aria_selected(is_selected)
            .size_full()
            .px_2()
            .gap_2p5()
            .rounded_md()
            .cursor_pointer()
            .map(|this| {
                if is_selected {
                    this.bg(selected)
                } else {
                    this.hover(|style| style.bg(hover))
                }
            })
            .child(
                Icon::new(icon(entry.kind))
                    .size(IconSize::Small)
                    .color(Color::Muted),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(Label::new(title).truncate()),
                    )
                    .child(
                        Label::new(details)
                            .size(LabelSize::XSmall)
                            .color(Color::Muted)
                            .truncate(),
                    ),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.focus_handle, cx);
                this.select(index, window, cx);
            }));
        div()
            .h(LINE_HEIGHT)
            .w_full()
            .px_1p5()
            .py_px()
            .child(content)
            .into_any_element()
    }
}
