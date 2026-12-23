use anyhow::{Context as _, Result, ensure};
use editor::{Editor, ToOffset as _};
use gpui::{App, ClipboardItem, Context, Entity, PromptLevel, Task, Window};
use notifications::status_toast::StatusToast;
use ui::prelude::*;
use workspace::{Workspace, notifications::NotifyTaskExt as _};
use zed_actions::git_tools::{CreateGist, CreateSnippet};

use crate::{domain::share::ShareService, infrastructure::share};

pub fn register(workspace: &mut Workspace) {
    workspace.register_action(|workspace, _: &CreateGist, window, cx| {
        start(ShareService::Gist, workspace, window, cx)
    });
    workspace.register_action(|workspace, _: &CreateSnippet, window, cx| {
        start(ShareService::Snippet, workspace, window, cx)
    });
}

fn start(
    service: ShareService,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let shared = workspace
        .active_item_as::<Editor>(cx)
        .context("Open a file first")
        .and_then(|editor| shared_text(&editor, cx));
    let task = match shared {
        Ok((file_name, text)) => confirm_and_upload(service, file_name, text, window, cx),
        Err(error) => Task::ready(Err(error)),
    };
    task.detach_and_notify_err(cx.weak_entity(), window, cx);
}

/// The file name and the selected text, or the whole file when nothing is selected.
pub fn shared_text(editor: &Entity<Editor>, cx: &App) -> Result<(String, String)> {
    let editor = editor.read(cx);
    let snapshot = editor.buffer().read(cx).snapshot(cx);
    let selection = editor.selections.newest_anchor();
    let range = selection.start.to_offset(&snapshot)..selection.end.to_offset(&snapshot);
    let text = if range.is_empty() {
        snapshot.text()
    } else {
        snapshot.text_for_range(range).collect()
    };
    ensure!(!text.trim().is_empty(), "There is no text to share");
    let file_name = editor
        .file_at(selection.head(), cx)
        .map(|file| file.file_name(cx).to_string())
        .unwrap_or_else(|| "snippet.txt".to_string());
    Ok((file_name, text))
}

fn confirm_and_upload(
    service: ShareService,
    file_name: String,
    text: String,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Task<Result<()>> {
    let program = share::find_program(service, cx);
    cx.spawn_in(window, async move |workspace, cx| {
        let program = program.await?;
        let answer = cx.update(|window, cx| {
            window.prompt(
                PromptLevel::Warning,
                &format!("Create a {}?", service.name()),
                Some(&service.confirmation(&file_name, text.lines().count())),
                &["Upload", "Cancel"],
                cx,
            )
        })?;
        if answer.await != Ok(0) {
            return Ok(());
        }
        let link = cx.update(|_, cx| share::upload(service, program, file_name, text, cx))?;
        let link = link.await?;
        workspace.update(cx, |workspace, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
            let toast = StatusToast::new(format!("Link copied: {link}"), cx, |toast, _| {
                toast
                    .icon(
                        Icon::new(IconName::Check)
                            .size(IconSize::Small)
                            .color(Color::Success),
                    )
                    .auto_dismiss(false)
                    .dismiss_button(true)
                    .action("Open", move |_, cx| cx.open_url(&link))
            });
            workspace.toggle_status_toast(toast, cx);
        })
    })
}
