//! What happens when the user chooses a revision or changes how it is shown.

use std::sync::Arc;

use gpui::{Context, ScrollStrategy, Task, Window};
use settings::DiffViewStyle;

use super::{Diff, History, LineHistoryView, diff_pane::DiffPane};
use crate::infrastructure::line_history::{self, RevisionTexts};

impl LineHistoryView {
    pub(super) fn select(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let History::Loaded(list) = &mut self.history {
            list.select(row);
            self.show_selected(window, cx);
        }
    }

    pub(super) fn set_changes_only(
        &mut self,
        changes_only: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let History::Loaded(list) = &mut self.history else {
            return;
        };
        let before = list.selected().map(|revision| revision.sha.clone());
        list.set_changes_only(changes_only);
        let after = list.selected().map(|revision| revision.sha.clone());
        let row = list.selected_row();
        self.scroll_handle
            .scroll_to_item(row, ScrollStrategy::Nearest);
        if before != after {
            self.show_selected(window, cx);
        }
        cx.notify();
    }

    pub(super) fn set_style(
        &mut self,
        style: DiffViewStyle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.style = style;
        self.rebuild_pane(window, cx);
    }

    pub(super) fn toggle_collapsed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_collapsed = !self.is_collapsed;
        self.rebuild_pane(window, cx);
    }

    fn rebuild_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        // A revision that is loading will use the new options.
        if let Diff::Shown { texts, .. } = &self.diff {
            self.show_texts(texts.clone(), window, cx);
        }
    }

    pub(super) fn show_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some((message, row, source)) = self.list().and_then(|list| {
            let message = list.selected()?.message.clone();
            Some((message, list.selected_row(), list.diff_source()?))
        }) else {
            return;
        };
        self.scroll_handle
            .scroll_to_item(row, ScrollStrategy::Nearest);
        self.message_editor.update(cx, |editor, cx| {
            editor.set_text(message, window, cx);
            editor.move_to_beginning(&Default::default(), window, cx);
        });
        self.diff = Diff::Loading;
        self.pane_task = Task::ready(());
        let texts = line_history::read_revision(&self.repository, source, cx);
        self.show_task = cx.spawn_in(window, async move |this, cx| {
            let texts = texts.await;
            this.update_in(cx, |this, window, cx| match texts {
                Ok(texts) => this.show_texts(Arc::new(texts), window, cx),
                Err(error) => this.explain(error.to_string(), cx),
            })
            .ok();
        });
    }

    fn show_texts(
        &mut self,
        texts: Arc<RevisionTexts>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(rows) = texts.rows.clone() else {
            self.explain("These lines don't exist in this revision.".into(), cx);
            return;
        };
        let (workspace, buffer) = (self.workspace.clone(), self.buffer.clone());
        let options = (self.style, self.is_collapsed);
        self.pane_task = cx.spawn_in(window, async move |this, cx| {
            let pane = DiffPane::open(&texts, &rows, &buffer, options, workspace, cx).await;
            this.update(cx, |this, cx| match pane {
                Ok(pane) => {
                    this.diff = Diff::Shown { texts, pane };
                    cx.notify();
                }
                Err(error) => this.explain(error.to_string(), cx),
            })
            .ok();
        });
    }

    fn explain(&mut self, reason: String, cx: &mut Context<Self>) {
        self.diff = Diff::Message(reason.into());
        cx.notify();
    }
}
