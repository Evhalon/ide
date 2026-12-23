use gpui::{App, Context, Window};
use project::ProjectPath;
use workspace::notifications::NotifyTaskExt as _;

use super::{merge_view::MergeView, open};
use crate::infrastructure;

/// The first of `files` that comes after `current`, starting over at the end.
fn following(current: &ProjectPath, files: &[ProjectPath]) -> Option<ProjectPath> {
    let after = files.iter().find(|file| *file > current);
    after.or_else(|| files.first()).cloned()
}

impl MergeView {
    /// The other files that still have conflicts.
    pub(super) fn other_conflicted_files(&self, cx: &App) -> Vec<ProjectPath> {
        let mut files = infrastructure::conflicted_files(self.project.read(cx), cx);
        files.retain(|file| *file != self.path);
        files
    }

    pub(super) fn next_conflicted_file(&self, cx: &App) -> Option<ProjectPath> {
        following(&self.path, &self.other_conflicted_files(cx))
    }

    /// Applies this merge and, when it worked, opens the next file with conflicts if there is one.
    pub(super) fn apply_and_open_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.next_conflicted_file(cx);
        let workspace = self.workspace.clone();
        let applied = self.apply(window, cx);
        cx.spawn_in(window, {
            let workspace = workspace.clone();
            async move |_, cx| {
                if applied.await?
                    && let Some(next) = next
                {
                    let opened = workspace.update_in(cx, |workspace, window, cx| {
                        open::open(workspace, next, window, cx)
                    })?;
                    opened.await?;
                }
                anyhow::Ok(())
            }
        })
        .detach_and_notify_err(workspace, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use project::WorktreeId;
    use util::rel_path::rel_path;

    use super::*;

    fn file(path: &str) -> ProjectPath {
        ProjectPath {
            worktree_id: WorktreeId::from_usize(0),
            path: rel_path(path).into(),
        }
    }

    #[test]
    fn goes_forward_and_starts_over_at_the_end() {
        let files = [file("a.dart"), file("c.dart")];
        assert_eq!(following(&file("b.dart"), &files), Some(file("c.dart")));
        assert_eq!(following(&file("d.dart"), &files), Some(file("a.dart")));
        assert_eq!(following(&file("a.dart"), &[]), None);
    }
}
