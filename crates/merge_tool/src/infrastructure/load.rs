use std::time::Duration;

use anyhow::{Context as _, Result, anyhow, bail, ensure};
use git::repository::{RepoPath, is_binary_content};
use gpui::{App, AppContext as _, Entity, FutureExt as _, Task};
use project::{
    Project, ProjectPath,
    git_store::{RepositorySnapshot, RepositoryState},
};

use super::labels::{SideLabels, short_sha, side_labels};
use crate::application::merge_session::MergeSources;

const TIMEOUT: Duration = Duration::from_secs(30);

/// Reads the three versions of a conflicted file from the index. While rebasing, the left side is
/// still our work, although Git calls it "theirs".
pub fn load_sources(
    project: &Entity<Project>,
    path: &ProjectPath,
    cx: &mut App,
) -> Task<Result<MergeSources>> {
    let git_store = project.read(cx).git_store().clone();
    let Some((repository, repo_path)) = git_store
        .read(cx)
        .repository_and_path_for_project_path(path, cx)
    else {
        return Task::ready(Err(anyhow!("This file isn't in a Git repository")));
    };
    let snapshot = repository.read(cx).snapshot();
    let sources = repository.update(cx, |repository, _| {
        repository.send_job("load_merge_sources", None, move |state, _| {
            read_sources(state, snapshot, repo_path)
        })
    });
    let executor = cx.background_executor().clone();
    cx.background_spawn(async move {
        sources
            .with_timeout(TIMEOUT, &executor)
            .await
            .context("Git took too long to read the conflict")??
    })
}

async fn read_sources(
    state: RepositoryState,
    snapshot: RepositorySnapshot,
    path: RepoPath,
) -> Result<MergeSources> {
    let RepositoryState::Local(state) = state else {
        bail!("The merge tool works only with local repositories");
    };
    let name = path.as_unix_str();
    let stages = state
        .backend
        .load_revisions((1..=3).map(|stage| format!(":{stage}:{name}")).collect())
        .await?;
    let [base, ours, theirs] = <[_; 3]>::try_from(stages)
        .map_err(|stages| anyhow!("Git returned {} versions instead of 3", stages.len()))?;
    let labels = side_labels(
        &state,
        &snapshot.repository_dir_abs_path,
        head_label(&snapshot),
        &snapshot.branch_list,
    )
    .await;

    let (ours, theirs) = present_sides(name, base.is_some(), ours, theirs, &labels)?;
    let base = decode(base.unwrap_or_default(), name)?;
    let ours = (decode(ours, name)?, labels.ours);
    let theirs = (decode(theirs, name)?, labels.theirs);
    let (left, right) = if labels.is_rebase {
        (theirs, ours)
    } else {
        (ours, theirs)
    };
    Ok(MergeSources {
        base,
        left: left.0,
        left_label: left.1,
        right: right.0,
        right_label: right.1,
    })
}

fn head_label(snapshot: &RepositorySnapshot) -> String {
    match (&snapshot.branch, &snapshot.head_commit) {
        (Some(branch), _) => branch.name().to_string(),
        (None, Some(commit)) => short_sha(&commit.sha).to_string(),
        (None, None) => "HEAD".to_string(),
    }
}

fn present_sides(
    name: &str,
    has_base: bool,
    ours: Option<Vec<u8>>,
    theirs: Option<Vec<u8>>,
    labels: &SideLabels,
) -> Result<(Vec<u8>, Vec<u8>)> {
    let deleted_by = match (ours, theirs) {
        (Some(ours), Some(theirs)) => return Ok((ours, theirs)),
        (None, None) if has_base => bail!("Both sides deleted {name}: there is nothing to merge"),
        (None, None) => bail!("{name} has no conflict to resolve"),
        (None, Some(_)) => &labels.ours,
        (Some(_), None) => &labels.theirs,
    };
    // A file added on one side only, after a rename conflict, has no base either.
    if has_base {
        bail!("{deleted_by} deleted {name}: choose whether to keep the file or delete it");
    }
    bail!("{name} doesn't exist in {deleted_by}: choose whether to keep the file or delete it")
}

fn decode(bytes: Vec<u8>, name: &str) -> Result<String> {
    let text = file_content::decode_text(bytes)?.text;
    ensure!(
        !is_binary_content(text.as_bytes()),
        "{name} is a binary file and can't be merged by line"
    );
    Ok(text)
}
