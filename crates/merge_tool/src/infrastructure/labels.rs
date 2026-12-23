use std::path::Path;

use git::repository::Branch;
use project::git_store::LocalRepositoryState;
use util::ResultExt as _;

/// Who the two sides of a conflict are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideLabels {
    pub ours: String,
    pub theirs: String,
    /// While rebasing, Git calls "ours" the branch we are moving onto and "theirs" our commits.
    pub is_rebase: bool,
}

/// `head` names the current commit when it isn't the tip of a branch being rebased.
pub async fn side_labels(
    state: &LocalRepositoryState,
    git_dir: &Path,
    head: String,
    branches: &[Branch],
) -> SideLabels {
    for directory in ["rebase-merge", "rebase-apply"] {
        let directory = git_dir.join(directory);
        // `git am` uses `rebase-apply` too, but without a branch.
        let Ok(rebased) = state.fs.load(&directory.join("head-name")).await else {
            continue;
        };
        let onto = state.fs.load(&directory.join("onto")).await;
        return SideLabels {
            ours: onto.map_or(head, |onto| commit_name(onto.trim(), branches)),
            theirs: branch_name(rebased.trim()).to_string(),
            is_rebase: true,
        };
    }

    let heads = state
        .backend
        .revparse_batch(vec![
            "MERGE_HEAD".into(),
            "CHERRY_PICK_HEAD".into(),
            "REVERT_HEAD".into(),
        ])
        .await
        .log_err()
        .unwrap_or_default();
    let theirs = match heads.as_slice() {
        [Some(merged), ..] => {
            let message = state.backend.merge_message().await.unwrap_or_default();
            merged_branch(&message).unwrap_or_else(|| commit_name(merged, branches))
        }
        [_, Some(picked), ..] => format!("cherry-pick {}", short_sha(picked)),
        [_, _, Some(reverted), ..] => format!("revert {}", short_sha(reverted)),
        // For example `git stash pop`, which leaves no trace of itself.
        _ => "Incoming changes".to_string(),
    };
    SideLabels {
        ours: head,
        theirs,
        is_rebase: false,
    }
}

/// The name in the message Git prepares, like `Merge branch 'feature' into main`.
fn merged_branch(message: &str) -> Option<String> {
    let (_, rest) = message
        .lines()
        .next()?
        .strip_prefix("Merge ")?
        .split_once('\'')?;
    let (name, _) = rest.split_once('\'')?;
    Some(name.to_string())
}

fn branch_name(reference: &str) -> &str {
    reference.strip_prefix("refs/heads/").unwrap_or(reference)
}

fn commit_name(sha: &str, branches: &[Branch]) -> String {
    branches
        .iter()
        .find(|branch| {
            let commit = branch.most_recent_commit.as_ref();
            commit.is_some_and(|commit| commit.sha == sha)
        })
        .map_or_else(
            || short_sha(sha).to_string(),
            |branch| branch.name().to_string(),
        )
}

pub fn short_sha(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_branch_from_the_merge_message() {
        let name = |message| merged_branch(message);
        assert_eq!(
            name("Merge branch 'feature/a' into main\n\n# Conflicts:\n#\ta.txt\n").as_deref(),
            Some("feature/a")
        );
        assert_eq!(
            name("Merge remote-tracking branch 'origin/main'").as_deref(),
            Some("origin/main")
        );
        assert_eq!(name("Fix the user's 'thing'"), None);
        assert_eq!(name(""), None);
    }
}
