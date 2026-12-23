use gpui::{
    Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, SharedString, WeakEntity,
    Window,
};
use menu::{Cancel, Confirm};
use project::git_store::Repository;
use ui::prelude::*;
use ui_input::InputField;
use util::ResultExt as _;
use workspace::{ModalView, Workspace, notifications::NotifyResultExt as _};
use zed_actions::git_tools::NewTag;

use super::{
    active_file::{active_repository, show_success},
    form,
};
use crate::{domain::names::name_error, infrastructure::tag};

pub struct TagModal {
    pub name: Entity<InputField>,
    message: Entity<InputField>,
    repository: Entity<Repository>,
    workspace: WeakEntity<Workspace>,
    is_busy: bool,
}

pub fn register(workspace: &mut Workspace) {
    workspace.register_action(|workspace, _: &NewTag, window, cx| {
        let Some(repository) = active_repository(workspace, cx).notify_err(workspace, cx) else {
            return;
        };
        let handle = cx.weak_entity();
        workspace.toggle_modal(window, cx, |window, cx| TagModal {
            name: form::text_field("Name", "v1.0.0", window, cx),
            message: form::text_field("Message (optional)", "What this tag marks", window, cx),
            repository,
            workspace: handle,
            is_busy: false,
        });
    });
}

impl TagModal {
    pub fn confirm(&mut self, cx: &mut Context<Self>) {
        if self.is_busy {
            return;
        }
        let name = form::trimmed_text(&self.name, cx);
        let error = name_error(&name).map(SharedString::from);
        let is_invalid = error.is_some();
        form::show_error(&self.name, error, cx);
        if is_invalid {
            return;
        }
        self.is_busy = true;
        cx.notify();
        let message = form::trimmed_text(&self.message, cx);
        let created = tag::create(&self.repository, name.clone(), message, cx);
        cx.spawn(async move |modal, cx| {
            let result = created.await;
            modal
                .update(cx, |modal, cx| {
                    modal.is_busy = false;
                    match result {
                        Ok(()) => {
                            let text = format!("Tag {name} created");
                            let workspace = modal.workspace.clone();
                            cx.defer(move |cx| {
                                workspace
                                    .update(cx, |workspace, cx| show_success(workspace, text, cx))
                                    .log_err();
                            });
                            cx.emit(DismissEvent);
                        }
                        Err(error) => {
                            form::show_error(&modal.name, Some(error.to_string().into()), cx)
                        }
                    }
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }
}

impl EventEmitter<DismissEvent> for TagModal {}
impl ModalView for TagModal {}
impl Focusable for TagModal {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.name.focus_handle(cx)
    }
}

impl Render for TagModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = if self.is_busy {
            "Creating…"
        } else {
            "Create Tag"
        };
        let cancel = form::secondary_button("Cancel", cx, |_, _, cx| cx.emit(DismissEvent));
        let create =
            form::primary_button(label, self.is_busy, cx, |modal, _, cx| modal.confirm(cx));
        form::frame(IconName::GitCommit, "New Tag", cx)
            .key_context("GitTagModal")
            .on_action(cx.listener(|_, _: &Cancel, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|modal, _: &Confirm, _, cx| modal.confirm(cx)))
            .child(
                Label::new("The tag marks the current commit (HEAD).")
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            )
            .child(self.name.clone())
            .child(self.message.clone())
            .child(h_flex().justify_end().gap_2().child(cancel).child(create))
    }
}
