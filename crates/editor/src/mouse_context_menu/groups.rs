use super::{
    menu::MenuState,
    node::{MenuNode, action, submenu},
};
use crate::{
    CopyAndTrim, CopyPermalinkToLine, GoToDeclaration, GoToDefinition, GoToImplementation,
    GoToTypeDefinition, RevealInFileManager,
    actions::{
        CopyFileLocation, CopyFileName, Fold, FoldAll, FoldFunctionBodies, FoldRecursive,
        OpenPermalinkToLine, UnfoldAll, UnfoldLines, UnfoldRecursive,
    },
};
use workspace::OpenInTerminal;
use zed_actions::{
    ShowIncomingCalls, ShowOutgoingCalls,
    preview::{markdown::OpenPreview as OpenMarkdownPreview, svg::OpenPreview as OpenSvgPreview},
    workspace::{CopyPath, CopyRelativePath},
};

pub(super) fn copy_special_menu(state: &MenuState) -> MenuNode {
    let no_file = !state.has_local_file;
    submenu(
        "Copy / Paste Special",
        vec![
            action("Copy and Trim", CopyAndTrim),
            MenuNode::Separator,
            action("Copy Path", CopyPath).disabled_when(no_file),
            action("Copy Relative Path", CopyRelativePath).disabled_when(no_file),
            action("Copy File Name", CopyFileName).disabled_when(no_file),
            action("Copy File Location", CopyFileLocation).disabled_when(no_file),
            action("Copy Permalink to Line", CopyPermalinkToLine)
                .disabled_when(!state.in_repository),
        ],
    )
}

pub(super) fn go_to_menu() -> MenuNode {
    submenu(
        "Go To",
        vec![
            action("Definition", GoToDefinition::default()),
            action("Declaration", GoToDeclaration::default()),
            action("Type Definition", GoToTypeDefinition::default()),
            action("Implementation", GoToImplementation::default()),
            MenuNode::Separator,
            action("Incoming Calls", ShowIncomingCalls),
            action("Outgoing Calls", ShowOutgoingCalls),
        ],
    )
}

pub(super) fn folding_menu() -> MenuNode {
    submenu(
        "Folding",
        vec![
            action("Fold", Fold),
            action("Unfold", UnfoldLines),
            MenuNode::Separator,
            action("Fold Recursively", FoldRecursive),
            action("Unfold Recursively", UnfoldRecursive),
            MenuNode::Separator,
            action("Fold All", FoldAll),
            action("Unfold All", UnfoldAll),
            action("Fold Function Bodies", FoldFunctionBodies),
        ],
    )
}

pub(super) fn open_in_menu(state: &MenuState) -> MenuNode {
    let no_file = !state.has_local_file;
    let mut nodes = vec![
        action(
            ui::utils::reveal_in_file_manager_label(false),
            RevealInFileManager,
        )
        .disabled_when(no_file),
        action("Open in Terminal", OpenInTerminal).disabled_when(no_file),
        action("Open Permalink", OpenPermalinkToLine).disabled_when(!state.in_repository),
    ];
    if state.is_markdown {
        nodes.push(action("Open Markdown Preview", OpenMarkdownPreview));
    }
    if state.is_svg {
        nodes.push(action("Open SVG Preview", OpenSvgPreview));
    }
    submenu("Open In", nodes)
}
