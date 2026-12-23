//! The actions on the version that is shown.

use std::path::{Path, PathBuf};

use anyhow::Result;
use gpui::{ClipboardItem, Context, PromptLevel, TaskExt as _, Window};
use text::ToPoint as _;
use workspace::{Toast, Workspace, notifications::NotificationId};

use super::{
    history_view::{HistoryView, Target},
    version_loading::ShownVersion,
};
use crate::{
    application::restore::{restore_in_buffer, restore_on_disk},
    domain::line_mapping::text_of_rows,
};

pub fn show_message(workspace: &mut Workspace, message: String, cx: &mut Context<Workspace>) {
    let id = NotificationId::unique::<HistoryView>();
    workspace.show_toast(Toast::new(id, message).autohide(), cx);
}

impl ShownVersion {
    /// The text of the version, or of its lines when a selection is shown.
    fn text(&self) -> String {
        match &self.rows {
            Some(rows) => text_of_rows(&self.content, rows).to_owned(),
            None => self.content.clone(),
        }
    }
}

impl HistoryView {
    pub fn copy(&self, cx: &mut Context<Self>) {
        if let Some(shown) = &self.shown {
            cx.write_to_clipboard(ClipboardItem::new_string(shown.text()));
        }
    }

    pub fn restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = &self.shown else {
            return;
        };
        let path = PathBuf::from(&shown.entry.path);
        let Some(buffer) = shown.current.clone() else {
            self.restore_deleted_file(path, window, cx);
            return;
        };
        let version = shown.text();
        let rows = match &self.target {
            Target::Selection { range, .. } => {
                let buffer = buffer.read(cx);
                let start = range.start.to_point(buffer).row;
                Some(start..range.end.to_point(buffer).row + 1)
            }
            _ => None,
        };
        cx.spawn_in(window, async move |this, cx| {
            let result = restore_in_buffer(&buffer, version, rows, cx).await;
            this.update_in(cx, |this, window, cx| {
                this.finish_restore(result, &path, window, cx)
            })
            .ok();
        })
        .detach();
    }

    fn restore_deleted_file(&self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = &self.shown else {
            return;
        };
        let content = shown.content.clone();
        let windows_line_endings = shown.entry.windows_line_endings;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let answer = window.prompt(
            PromptLevel::Info,
            &format!("Restore {name}?"),
            Some(&format!("The file is created again in {}", path.display())),
            &["Restore", "Cancel"],
            cx,
        );
        let project = self.project.downgrade();
        cx.spawn_in(window, async move |this, cx| {
            if answer.await != Ok(0) {
                return;
            }
            let result =
                restore_on_disk(&project, path.clone(), content, windows_line_endings, cx).await;
            this.update_in(cx, |this, window, cx| {
                this.finish_restore(result, &path, window, cx)
            })
            .ok();
        })
        .detach();
    }

    /// Opens the restored file, where the change can be reviewed and undone.
    fn finish_restore(
        &mut self,
        result: Result<()>,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project_path = self
            .project
            .read(cx)
            .project_path_for_absolute_path(path, cx);
        let workspace = self.workspace.clone();
        // The workspace may be the one that is closing or updating this tab.
        window.defer(cx, move |window, cx| {
            workspace
                .update(cx, |workspace, cx| match result {
                    Ok(()) => {
                        if let Some(project_path) = project_path {
                            workspace
                                .open_path(project_path, None, true, window, cx)
                                .detach_and_log_err(cx);
                        }
                    }
                    Err(error) => {
                        show_message(workspace, format!("Can't restore the version: {error}"), cx)
                    }
                })
                .ok();
        });
    }
}
