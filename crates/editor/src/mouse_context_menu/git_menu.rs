use super::{
    file_actions::{commit_file, roll_back_file},
    menu::MenuState,
    node::{MenuNode, action, handler, submenu},
};
use crate::{CopyPermalinkToLine, actions::OpenPermalinkToLine};
use zed_actions::{git as git_actions, git_tools, local_history};

pub(super) fn local_history_menu(state: &MenuState) -> MenuNode {
    let no_file = !state.has_local_file;
    let no_selection = state.selected_text.is_none();
    submenu(
        "Local History",
        vec![
            action("Show History...", local_history::ShowHistory).disabled_when(no_file),
            action(
                "Show History for Selection...",
                local_history::ShowHistoryForSelection,
            )
            .disabled_when(no_file || no_selection),
            MenuNode::Separator,
            action("Show Project History...", local_history::ShowProjectHistory),
            action("Recent Changes", local_history::RecentChanges),
            action("Put Label...", local_history::PutLabel),
        ],
    )
}

pub(super) fn git_menu(state: &MenuState) -> MenuNode {
    let no_selection = state.selected_text.is_none();
    let commit_editor = state.editor.clone();
    let roll_back_editor = state.editor.clone();
    let mut nodes = vec![
        handler("Commit File...", move |window, cx| {
            commit_file(&commit_editor, window, cx)
        }),
        action("Add", git::StageFile),
        MenuNode::Separator,
        action("Annotate with Git Blame", git::Blame),
        action("Show Diff", git::OpenFileDiff),
        action("Compare with Revision...", git_tools::CompareWithRevision),
    ];
    if let Some(compare_with_branch) = &state.compare_with_branch {
        nodes.push(MenuNode::Action {
            label: "Compare with Branch or Tag...".into(),
            action: compare_with_branch.boxed_clone(),
            disabled: false,
        });
    }
    nodes.extend([
        action("Show History", git::FileHistory),
        action(
            "Show History for Selection...",
            git_tools::ShowHistoryForSelection,
        )
        .disabled_when(no_selection),
        action("Show Current Revision", git_tools::ShowCurrentRevision),
        handler("Rollback...", move |window, cx| {
            roll_back_file(&roll_back_editor, window, cx)
        })
        .disabled_when(!state.can_roll_back),
        MenuNode::Separator,
        action("Push...", git::Push),
        action("Pull...", git::Pull),
        action("Fetch", git::Fetch),
        MenuNode::Separator,
        action("Merge...", git_tools::Merge),
        action("Rebase...", git_tools::Rebase),
        MenuNode::Separator,
        action("Branches...", git_actions::Branch),
        action("New Branch...", git_actions::Branch),
        action("New Tag...", git_tools::NewTag),
        action("Reset HEAD...", git_tools::ResetHead),
        MenuNode::Separator,
        action("Stash Changes...", git::StashAll),
        action("Unstash Changes...", git_actions::ViewStash),
        MenuNode::Separator,
        submenu(
            "GitHub",
            vec![
                action("Open Permalink", OpenPermalinkToLine),
                action("Copy Permalink", CopyPermalinkToLine),
                action("Create Pull Request", git_actions::CreatePullRequest),
            ],
        ),
        action("Manage Remotes...", git_tools::ManageRemotes),
        action("Clone...", git::Clone),
    ]);
    submenu("Git", nodes)
}
