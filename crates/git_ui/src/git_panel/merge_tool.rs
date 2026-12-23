use super::*;
use git::status::{FileStatus, UnmergedStatusCode};
use zed_actions::merge_tool::OpenConflictedFile;

fn has_both_versions(status: FileStatus) -> bool {
    match status {
        FileStatus::Unmerged(status) => {
            status.first_head != UnmergedStatusCode::Deleted
                && status.second_head != UnmergedStatusCode::Deleted
        }
        _ => false,
    }
}

impl GitPanel {
    /// The action that opens the merge tool for the selected file, if it's in conflict and both
    /// versions still exist to be compared.
    pub(super) fn open_merge_tool_action(&self, cx: &App) -> Option<OpenConflictedFile> {
        if self.is_branch_mode() {
            return None;
        }
        let entry = self.entries.get(self.selected_entry?)?.status_entry()?;
        if !has_both_versions(entry.status) {
            return None;
        }
        let repository = self.active_repository.as_ref()?.read(cx);
        let path = repository.repo_path_to_project_path(&entry.repo_path, cx)?;
        Some(OpenConflictedFile {
            worktree_id: path.worktree_id.to_proto(),
            path: path.path.as_unix_str().to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use git::status::{StatusCode, UnmergedStatus};

    #[test]
    fn only_conflicts_with_both_versions_open_the_merge_tool() {
        let unmerged = |first_head, second_head| {
            FileStatus::Unmerged(UnmergedStatus {
                first_head,
                second_head,
            })
        };
        let (updated, deleted) = (UnmergedStatusCode::Updated, UnmergedStatusCode::Deleted);
        assert!(has_both_versions(unmerged(updated, updated)));
        assert!(!has_both_versions(unmerged(updated, deleted)));
        assert!(!has_both_versions(StatusCode::Modified.worktree()));
    }
}
