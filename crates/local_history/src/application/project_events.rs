//! What the watcher records when files that may not be open change.

use gpui::{Context, Entity};
use project::{Event, Project, WorktreeId};
use worktree::{PathChange, UpdatedEntriesSet};

use super::{service::now_ms, watcher::ProjectWatcher};

impl ProjectWatcher {
    pub(super) fn on_project_event(
        &mut self,
        project: Entity<Project>,
        event: &Event,
        cx: &mut Context<Self>,
    ) {
        match event {
            Event::WorktreeUpdatedEntries(id, changes) => {
                if changes
                    .iter()
                    .any(|(_, _, change)| *change == PathChange::Removed)
                {
                    self.record_deletions(&project, *id, changes.clone(), cx);
                }
            }
            Event::EntryRenamed {
                old_abs_path,
                new_abs_path,
                ..
            } => {
                if let Some((old, new)) = old_abs_path.to_str().zip(new_abs_path.to_str()) {
                    let (old, new) = (old.to_owned(), new.to_owned());
                    self.service.record(move |store| store.rename(&old, &new));
                }
            }
            _ => {}
        }
    }

    fn record_deletions(
        &self,
        project: &Entity<Project>,
        worktree_id: WorktreeId,
        changes: UpdatedEntriesSet,
        cx: &mut Context<Self>,
    ) {
        let Some(worktree) = project.read(cx).worktree_for_id(worktree_id, cx) else {
            return;
        };
        let root = worktree.read(cx).abs_path();
        self.service.record(move |store| {
            for (path, _, change) in changes.iter() {
                // A worktree made of a single file has an empty path.
                let path = if path.as_unix_str().is_empty() {
                    root.to_path_buf()
                } else {
                    root.join(path.as_std_path())
                };
                if *change == PathChange::Removed
                    && let Some(path) = path.to_str()
                {
                    store.record_deletion(path, now_ms())?;
                }
            }
            Ok(())
        });
    }
}
