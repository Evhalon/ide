use super::{
    git_menu::{git_menu, local_history_menu},
    groups::{copy_special_menu, folding_menu, go_to_menu, open_in_menu},
    node::{MenuNode, action, handler, submenu},
};
use crate::{
    Copy, Cut, Editor, EvaluateSelectedText, FindAllReferences, Paste, Rename, RunToCursor,
    ToggleCodeActions,
    actions::{DiffClipboardWithSelection, Format, FormatSelections},
};
use gpui::{Action, WeakEntity};
use workspace::DeploySearch;
use zed_actions::{
    agent::AddSelectionToThread,
    git_tools::{CreateGist, CreateSnippet},
};

pub(super) struct MenuState {
    pub editor: WeakEntity<Editor>,
    pub run_to_cursor: bool,
    pub evaluate_selection: bool,
    pub format_selections: bool,
    pub ai_enabled: bool,
    /// Text of the newest selection, when there is one.
    pub selected_text: Option<String>,
    pub has_local_file: bool,
    pub is_markdown: bool,
    pub is_svg: bool,
    pub in_repository: bool,
    /// Whether the file has changes compared to HEAD that a rollback can discard.
    pub can_roll_back: bool,
    /// Owned by `git_ui`, which depends on this crate, so it is looked up by name.
    pub compare_with_branch: Option<Box<dyn Action>>,
}

pub(super) fn editor_menu(state: &MenuState) -> Vec<MenuNode> {
    let has_selection = state.selected_text.is_some();
    let mut nodes = Vec::new();

    if state.run_to_cursor {
        nodes.push(action("Run to Cursor", RunToCursor));
    }
    if state.evaluate_selection && has_selection {
        nodes.push(action("Evaluate Selection", EvaluateSelectedText));
    }
    if !nodes.is_empty() {
        nodes.push(MenuNode::Separator);
    }

    nodes.extend([
        action(
            "Show Context Actions",
            ToggleCodeActions {
                deployed_from: None,
                quick_launch: false,
            },
        ),
        MenuNode::Separator,
        action("Cut", Cut),
        action("Copy", Copy),
        action("Paste", Paste),
        copy_special_menu(state),
        MenuNode::Separator,
        action("Find in Files", DeploySearch::default()),
        action("Find Usages", FindAllReferences::default()),
        go_to_menu(),
        MenuNode::Separator,
        folding_menu(),
        action("Reformat Code", Format),
    ]);
    if state.format_selections {
        nodes.push(action("Format Selections", FormatSelections));
    }

    nodes.push(MenuNode::Separator);
    if state.ai_enabled {
        nodes.push(submenu(
            "AI",
            vec![
                action("Add Selection to Chat", AddSelectionToThread).disabled_when(!has_selection),
            ],
        ));
    }
    if let Some(text) = &state.selected_text {
        let url = google_search_url(text);
        nodes.push(handler("Search with Google", move |_, cx| {
            cx.open_url(&url)
        }));
    }
    if state.ai_enabled || has_selection {
        nodes.push(MenuNode::Separator);
    }

    nodes.extend([
        action("Rename...", Rename),
        MenuNode::Separator,
        open_in_menu(state),
        MenuNode::Separator,
        local_history_menu(state),
    ]);
    if state.in_repository {
        nodes.push(git_menu(state));
    }
    nodes.extend([
        MenuNode::Separator,
        action("Compare with Clipboard", DiffClipboardWithSelection),
        action("Create Gist...", CreateGist),
        action("Create Snippet...", CreateSnippet),
    ]);
    nodes
}

pub(super) fn google_search_url(text: &str) -> String {
    let query = urlencoding::encode(text.trim());
    format!("https://www.google.com/search?q={query}")
}
