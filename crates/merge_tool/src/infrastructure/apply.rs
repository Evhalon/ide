use anyhow::{Context as _, Result, ensure};
use gpui::{App, Entity, Task};
use language::LineEnding;
use project::{Project, ProjectPath};

use crate::application::merge_session::MergeSession;

/// Writes the result in the file and marks it as resolved with `git add`. The text goes through
/// the project's buffer, so an open editor shows it and can undo it.
///
/// This changes the user's project: call it only when the user asks to apply the merge.
pub fn apply(
    session: &Entity<MergeSession>,
    project: &Entity<Project>,
    path: &ProjectPath,
    cx: &mut App,
) -> Task<Result<()>> {
    let session = session.read(cx);
    let text = session.result_text(cx);
    let line_ending = session.result.read(cx).line_ending();
    let git_store = project.read(cx).git_store().clone();
    let repository = git_store
        .read(cx)
        .repository_and_path_for_project_path(path, cx);
    let buffer = project.update(cx, |project, cx| project.open_buffer(path.clone(), cx));
    let project = project.clone();
    cx.spawn(async move |cx| {
        let (repository, repo_path) =
            repository.context("This file isn't in a Git repository anymore")?;
        let buffer = buffer.await.context("Can't open the file to write")?;
        buffer.update(cx, |buffer, cx| {
            ensure!(!buffer.read_only(), "The file is read-only");
            buffer.finalize_last_transaction();
            buffer.set_text(text, cx);
            buffer.finalize_last_transaction();
            // With `core.autocrlf` the index has LF where the file has CRLF: only the opposite
            // case says something about the file.
            if line_ending == LineEnding::Windows && buffer.line_ending() != line_ending {
                buffer.set_line_ending(line_ending, cx);
            }
            Ok(())
        })?;
        project
            .update(cx, |project, cx| project.save_buffer(buffer, cx))
            .await
            .context("Can't save the merged file")?;
        repository
            .update(cx, |repository, cx| {
                repository.stage_entries(vec![repo_path], cx)
            })
            .await
            .context("The file was saved, but Git couldn't mark it as resolved")
    })
}
