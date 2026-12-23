mod active_file;
mod branch_actions;
mod choice;
mod choice_picker;
mod commit_rows;
mod file_history;
mod form;
mod integration_prompt;
mod line_history;
mod remotes_modal;
mod remotes_render;
mod reset_modal;
mod reset_render;
mod revision_diff;
mod share;
mod tag_modal;
#[cfg(test)]
mod tests;

use gpui::App;
use workspace::Workspace;

pub fn init(cx: &mut App) {
    cx.observe_new(|workspace: &mut Workspace, _, _| {
        file_history::register(workspace);
        branch_actions::register(workspace);
        share::register(workspace);
        tag_modal::register(workspace);
        reset_modal::register(workspace);
        remotes_modal::register(workspace);
    })
    .detach();
}
