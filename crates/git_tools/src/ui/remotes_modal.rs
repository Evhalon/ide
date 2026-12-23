use anyhow::Result;
use gpui::{Context, Entity, Focusable, PromptLevel, SharedString, Task, Window};
use project::git_store::Repository;
use ui_input::InputField;
use workspace::{Workspace, notifications::NotifyResultExt as _};
use zed_actions::git_tools::ManageRemotes;

use super::{active_file::active_repository, form};
use crate::{
    domain::{
        names::name_error,
        remote::{Remote, url_error},
    },
    infrastructure::remotes,
};

pub struct RemotesModal {
    repository: Entity<Repository>,
    pub(super) remotes: Vec<Remote>,
    pub(super) name: Entity<InputField>,
    pub(super) url: Entity<InputField>,
    /// The remote whose address is being edited. Otherwise the fields add a new one.
    pub(super) editing: Option<String>,
    pub(super) is_busy: bool,
    pub(super) error: Option<SharedString>,
}

pub fn register(workspace: &mut Workspace) {
    workspace.register_action(|workspace, _: &ManageRemotes, window, cx| {
        let Some(repository) = active_repository(workspace, cx).notify_err(workspace, cx) else {
            return;
        };
        workspace.toggle_modal(window, cx, |window, cx| {
            let mut modal = RemotesModal {
                repository,
                remotes: Vec::new(),
                name: form::text_field("Name", "origin", window, cx),
                url: form::text_field("Address", "https://github.com/…", window, cx),
                editing: None,
                is_busy: false,
                error: None,
            };
            modal.run(Task::ready(Ok(())), window, cx);
            modal
        });
    });
}

impl RemotesModal {
    /// Waits for `change`, then reads the list again.
    fn run(&mut self, change: Task<Result<()>>, window: &mut Window, cx: &mut Context<Self>) {
        self.is_busy = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |modal, cx| {
            let changed = change.await;
            let remotes = modal.update(cx, |modal, cx| remotes::list(&modal.repository, cx));
            let Ok(remotes) = remotes else { return };
            let remotes = remotes.await;
            modal
                .update_in(cx, |modal, window, cx| {
                    modal.is_busy = false;
                    let is_changed = changed.is_ok();
                    match changed.and(remotes) {
                        Ok(remotes) => modal.remotes = remotes,
                        Err(error) => modal.error = Some(error.to_string().into()),
                    }
                    if is_changed {
                        modal.stop_editing(window, cx);
                    }
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }

    pub(super) fn edit(&mut self, remote: &Remote, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = Some(remote.name.clone());
        self.url.update(cx, |field, cx| {
            field.set_text(&remote.url, window, cx);
            field.set_error(None::<SharedString>, cx);
        });
        self.url.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(super) fn stop_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = None;
        for field in [&self.name, &self.url] {
            field.update(cx, |field, cx| {
                field.clear(window, cx);
                field.set_error(None::<SharedString>, cx);
            });
        }
        self.name.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(super) fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy {
            return;
        }
        let is_new = self.editing.is_none();
        let name = match &self.editing {
            Some(name) => name.clone(),
            None => form::trimmed_text(&self.name, cx),
        };
        let url = form::trimmed_text(&self.url, cx);
        let name_problem = if is_new { name_error(&name) } else { None };
        let url_problem = url_error(&url);
        form::show_error(&self.name, name_problem.map(SharedString::from), cx);
        form::show_error(&self.url, url_problem.map(SharedString::from), cx);
        if name_problem.is_some() || url_problem.is_some() {
            return;
        }
        let remote = Remote { name, url };
        let change = if is_new {
            remotes::add(&self.repository, remote, cx)
        } else {
            remotes::set_url(&self.repository, remote, cx)
        };
        self.run(change, window, cx);
    }

    pub(super) fn remove(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy {
            return;
        }
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("Remove the remote {name}?"),
            Some("Its remote branches disappear here. The server doesn't change."),
            &["Remove", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |modal, cx| {
            if answer.await == Ok(0) {
                modal
                    .update_in(cx, |modal, window, cx| {
                        let change = remotes::remove(&modal.repository, name, cx);
                        modal.run(change, window, cx);
                    })
                    .ok();
            }
        })
        .detach();
    }
}
