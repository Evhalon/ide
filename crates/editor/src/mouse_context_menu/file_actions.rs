use crate::Editor;
use git::repository::RepoPath;
use gpui::{Action as _, App, Context, Entity, PromptLevel, WeakEntity, Window};
use project::git_store::Repository;
use util::ResultExt as _;

impl Editor {
    fn repository_and_path(&self, cx: &App) -> Option<(Entity<Repository>, RepoPath)> {
        let buffer_id = self.active_buffer(cx)?.read(cx).remote_id();
        self.project
            .as_ref()?
            .read(cx)
            .git_store()
            .read(cx)
            .repository_and_path_for_buffer_id(buffer_id, cx)
    }

    pub(crate) fn stage_file(
        &mut self,
        _: &git::StageFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((repository, path)) = self.repository_and_path(cx) else {
            cx.propagate();
            return;
        };
        let task = repository.update(cx, |repository, cx| {
            repository.stage_entries(vec![path], cx)
        });
        self.detach_and_notify_err(task, window, cx);
    }
}

/// Stages the file, then opens the commit dialog, which commits what is staged.
pub(super) fn commit_file(editor: &WeakEntity<Editor>, window: &mut Window, cx: &mut App) {
    editor
        .update(cx, |editor, cx| {
            let Some((repository, path)) = editor.repository_and_path(cx) else {
                return;
            };
            let stage = repository.update(cx, |repository, cx| {
                repository.stage_entries(vec![path], cx)
            });
            let task = cx.spawn_in(window, async move |_, cx| {
                stage.await?;
                cx.update(|window, cx| window.dispatch_action(git::Commit.boxed_clone(), cx))
            });
            editor.detach_and_notify_err(task, window, cx);
        })
        .log_err();
}

/// The editor's own `git::RestoreFile` handler does not ask, so the confirmation lives here.
pub(super) fn roll_back_file(editor: &WeakEntity<Editor>, window: &mut Window, cx: &mut App) {
    editor
        .update(cx, |editor, cx| {
            let Some((_, path)) = editor.repository_and_path(cx) else {
                return;
            };
            let name = path.file_name().unwrap_or("this file");
            let answer = window.prompt(
                PromptLevel::Warning,
                &format!("Roll back {name}?"),
                Some("All changes since the last commit will be discarded."),
                &["Rollback", "Cancel"],
                cx,
            );
            cx.spawn_in(window, async move |editor, cx| {
                if answer.await == Ok(0) {
                    editor
                        .update_in(cx, |editor, window, cx| {
                            let action = git::RestoreFile { skip_prompt: true };
                            editor.restore_file(&action, window, cx);
                        })
                        .log_err();
                }
            })
            .detach();
        })
        .log_err();
}
