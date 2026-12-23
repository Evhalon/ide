//! "History for Selection": the commits that changed some lines, with their differences.

mod diff_pane;
mod item;
mod render;
mod show;
mod table;
#[cfg(test)]
mod tests;
mod toolbar;

use std::{ops::Range, sync::Arc};

use editor::{Editor, EditorSettings};
use git::repository::RepoPath;
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, SharedString, Task, UniformListScrollHandle,
    WeakEntity, Window,
};
use language::{Buffer, language_settings::SoftWrap};
use project::git_store::Repository;
use settings::{DiffViewStyle, Settings as _};
use workspace::Workspace;

use self::diff_pane::DiffPane;
use crate::{
    application::revision_list::RevisionList,
    infrastructure::line_history::{self, RevisionTexts},
};

pub struct LineHistoryView {
    focus_handle: FocusHandle,
    path: SharedString,
    /// Gives its language to the old texts.
    buffer: Entity<Buffer>,
    repository: Entity<Repository>,
    workspace: WeakEntity<Workspace>,
    history: History,
    diff: Diff,
    style: DiffViewStyle,
    is_collapsed: bool,
    message_editor: Entity<Editor>,
    scroll_handle: UniformListScrollHandle,
    /// The part of the height that the table takes.
    table_fraction: f32,
    _load_task: Task<()>,
    show_task: Task<()>,
    /// Prepares the editors of the revision that `show_task` read.
    pane_task: Task<()>,
}

enum History {
    Loading,
    Failed(SharedString),
    Loaded(RevisionList),
}

enum Diff {
    Loading,
    /// Explains why there is nothing to show.
    Message(SharedString),
    Shown {
        texts: Arc<RevisionTexts>,
        pane: DiffPane,
    },
}

/// The lines whose history is shown.
pub struct Lines {
    pub buffer: Entity<Buffer>,
    pub repository: Entity<Repository>,
    pub path: RepoPath,
    pub rows: Range<u32>,
}

pub fn open(
    lines: Lines,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let handle = cx.weak_entity();
    let view = cx.new(|cx| LineHistoryView::new(lines, handle, window, cx));
    workspace.add_item_to_active_pane(Box::new(view), None, true, window, cx);
}

impl LineHistoryView {
    fn new(
        lines: Lines,
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = lines.buffer.read(cx).text();
        let loading = line_history::load(&lines.repository, &lines.path, lines.rows, text, cx);
        let load_task = cx.spawn_in(window, async move |this, cx| {
            let loaded = loading.await;
            this.update_in(cx, |this, window, cx| {
                this.history = match loaded {
                    Ok(loaded) => History::Loaded(RevisionList::new(loaded.revisions, loaded.head)),
                    Err(error) => History::Failed(error.to_string().into()),
                };
                this.show_selected(window, cx);
            })
            .ok();
        });
        let message_editor = cx.new(|cx| {
            let mut editor = Editor::multi_line(window, cx);
            editor.set_read_only(true);
            editor.set_show_gutter(false, cx);
            editor.set_show_wrap_guides(false, cx);
            editor.set_show_indent_guides(false, cx);
            editor.set_soft_wrap_mode(SoftWrap::EditorWidth, cx);
            editor
        });
        Self {
            focus_handle: cx.focus_handle(),
            path: lines.path.as_unix_str().to_string().into(),
            buffer: lines.buffer,
            repository: lines.repository,
            workspace,
            history: History::Loading,
            diff: Diff::Loading,
            style: EditorSettings::get_global(cx).diff_view_style,
            is_collapsed: false,
            message_editor,
            scroll_handle: UniformListScrollHandle::new(),
            table_fraction: 0.42,
            _load_task: load_task,
            show_task: Task::ready(()),
            pane_task: Task::ready(()),
        }
    }

    fn list(&self) -> Option<&RevisionList> {
        match &self.history {
            History::Loaded(list) => Some(list),
            History::Loading | History::Failed(_) => None,
        }
    }
}
