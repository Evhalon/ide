use anyhow::Result;
use gpui::{
    Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, PromptLevel, WeakEntity,
    Window,
};
use project::git_store::Repository;
use ui::App;
use ui_input::InputField;
use util::ResultExt as _;
use workspace::{ModalView, Workspace, notifications::NotifyResultExt as _};
use zed_actions::git_tools::ResetHead;

use super::{
    active_file::{active_repository, show_success},
    form,
};
use crate::{domain::reset::ResetMode, infrastructure::reset};

pub struct ResetModal {
    pub target: Entity<InputField>,
    pub mode: ResetMode,
    repository: Entity<Repository>,
    workspace: WeakEntity<Workspace>,
    pub(super) is_busy: bool,
}

pub fn register(workspace: &mut Workspace) {
    workspace.register_action(|workspace, _: &ResetHead, window, cx| {
        let Some(repository) = active_repository(workspace, cx).notify_err(workspace, cx) else {
            return;
        };
        let handle = cx.weak_entity();
        workspace.toggle_modal(window, cx, |window, cx| {
            let target = form::text_field("Move to", "Commit, branch or tag", window, cx);
            target.update(cx, |field, cx| field.set_text("HEAD~1", window, cx));
            ResetModal {
                target,
                mode: ResetMode::Mixed,
                repository,
                workspace: handle,
                is_busy: false,
            }
        });
    });
}

impl ResetModal {
    pub fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy {
            return;
        }
        let target = form::trimmed_text(&self.target, cx);
        if target.is_empty() {
            form::show_error(
                &self.target,
                Some("Enter a commit, branch or tag.".into()),
                cx,
            );
            return;
        }
        form::show_error(&self.target, None, cx);
        self.is_busy = true;
        cx.notify();
        let (mode, repository) = (self.mode, self.repository.clone());
        let plan = reset::plan(&repository, target.clone(), cx);
        cx.spawn_in(window, async move |modal, cx| {
            let result: Result<bool> = async {
                let plan = plan.await?;
                if mode == ResetMode::Hard {
                    let answer = cx.update(|window, cx| {
                        window.prompt(
                            PromptLevel::Critical,
                            &format!("Hard reset to {target}?"),
                            Some(&plan.hard_reset_warning()),
                            &["Reset and Delete Changes", "Cancel"],
                            cx,
                        )
                    })?;
                    if answer.await != Ok(0) {
                        return Ok(false);
                    }
                }
                let done = cx.update(|_, cx| reset::reset(&repository, plan.sha, mode, cx))?;
                done.await?;
                Ok(true)
            }
            .await;
            modal
                .update(cx, |modal, cx| modal.finish(result, target, cx))
                .ok();
        })
        .detach();
    }

    fn finish(&mut self, result: Result<bool>, target: String, cx: &mut Context<Self>) {
        self.is_busy = false;
        match result {
            Ok(true) => {
                let workspace = self.workspace.clone();
                cx.defer(move |cx| {
                    let text = format!("HEAD moved to {target}");
                    workspace
                        .update(cx, |workspace, cx| show_success(workspace, text, cx))
                        .log_err();
                });
                cx.emit(DismissEvent);
            }
            Ok(false) => {}
            Err(error) => form::show_error(&self.target, Some(error.to_string().into()), cx),
        }
        cx.notify();
    }
}

impl EventEmitter<DismissEvent> for ResetModal {}
impl ModalView for ResetModal {}
impl Focusable for ResetModal {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.target.focus_handle(cx)
    }
}
