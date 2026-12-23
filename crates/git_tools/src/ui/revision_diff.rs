use std::{path::PathBuf, sync::Arc};

use git_ui_core::file_diff_view::{FileDiffView, build_buffer_diff};
use gpui::{App, AppContext as _, WeakEntity, Window};
use language::{Buffer, Capability, DiskState, File, ReplicaId, TextBuffer};
use project::WorktreeId;
use util::{paths::PathStyle, rel_path::RelPath};
use workspace::{Workspace, notifications::NotifyTaskExt as _};

use super::active_file::ActiveFile;
use crate::{domain::commit::Commit, infrastructure::history};

/// Gives the old text a name in the tab and in the header of the diff.
struct RevisionFile {
    path: Arc<RelPath>,
    display_name: String,
    worktree_id: WorktreeId,
}

impl File for RevisionFile {
    fn as_local(&self) -> Option<&dyn language::LocalFile> {
        None
    }

    fn disk_state(&self) -> DiskState {
        DiskState::Historic { was_deleted: false }
    }

    fn path(&self) -> &Arc<RelPath> {
        &self.path
    }

    fn full_path(&self, _: &App) -> PathBuf {
        self.path.as_std_path().with_file_name(&self.display_name)
    }

    fn path_style(&self, _: &App) -> PathStyle {
        PathStyle::local()
    }

    fn file_name<'a>(&'a self, _: &'a App) -> &'a str {
        &self.display_name
    }

    fn worktree_id(&self, _: &App) -> WorktreeId {
        self.worktree_id
    }

    fn to_proto(&self, _: &App) -> language::proto::File {
        language::proto::File {
            worktree_id: self.worktree_id.to_proto(),
            entry_id: None,
            path: self.path.as_unix_str().to_owned(),
            mtime: None,
            is_deleted: false,
            is_historic: true,
            is_private: false,
        }
    }

    fn is_private(&self) -> bool {
        false
    }

    fn can_open(&self) -> bool {
        false
    }
}

/// Opens the difference from the file as it was in `commit` to the current text.
pub fn open(
    file: ActiveFile,
    commit: Commit,
    workspace: WeakEntity<Workspace>,
    window: &mut Window,
    cx: &mut App,
) {
    let old_path = commit
        .path
        .clone()
        .unwrap_or_else(|| file.repo_path.as_unix_str().to_string());
    let old_text = history::text_at_revision(&file.repository, commit.sha.clone(), old_path, cx);
    let path = file.project_path;
    let handle = workspace.clone();
    let task = window.spawn(cx, async move |cx| {
        let old_text = old_text.await?;
        let project = workspace.update(cx, |workspace, _| workspace.project().clone())?;
        let buffer = project.update(cx, |project, cx| project.open_buffer(path.clone(), cx));
        let new_buffer = buffer.await?;
        let name = path.path.file_name().unwrap_or("file");
        let revision_file = RevisionFile {
            display_name: format!("{name} @ {}", commit.short_sha()),
            path: path.path.clone(),
            worktree_id: path.worktree_id,
        };
        let old_buffer = cx.new(|cx| {
            let id = cx.entity_id().as_non_zero_u64().into();
            let text = TextBuffer::new(ReplicaId::LOCAL, id, old_text);
            Buffer::build(
                text,
                Some(Arc::new(revision_file)),
                Capability::ReadOnly,
                cx,
            )
        });
        let diff = build_buffer_diff(&old_buffer, &new_buffer, cx).await?;
        workspace.update_in(cx, |workspace, window, cx| {
            let handle = cx.entity();
            let view = cx.new(|cx| {
                FileDiffView::new(old_buffer, new_buffer, diff, project, handle, window, cx)
            });
            workspace.add_item_to_active_pane(Box::new(view), None, true, window, cx);
        })
    });
    task.detach_and_notify_err(handle, window, cx);
}
