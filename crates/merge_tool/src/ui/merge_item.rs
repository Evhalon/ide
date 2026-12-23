use anyhow::{Result, ensure};
use editor::Editor;
use gpui::{Context, Entity, SharedString, Task, Window};
use project::Project;
use ui::prelude::*;
use workspace::{
    Item,
    item::{ItemBufferKind, ItemEvent, SaveOptions},
    searchable::SearchableItemHandle,
};

use super::{
    merge_view::{MergeView, MergeViewEvent},
    pane::MergePane,
};

impl MergeView {
    fn result_editor(&self) -> &Entity<Editor> {
        &self.editors[MergePane::Result.index()]
    }
}

impl Item for MergeView {
    type Event = MergeViewEvent;

    fn tab_content_text(&self, _: usize, _: &App) -> SharedString {
        let file_name = self.path.path.file_name().unwrap_or_default();
        format!("Merge: {file_name}").into()
    }

    fn tab_icon(&self, _: &Window, _: &App) -> Option<Icon> {
        Some(Icon::new(IconName::GitMergeConflict).color(Color::Muted))
    }

    fn tab_tooltip_text(&self, _: &App) -> Option<SharedString> {
        Some(self.path.path.as_unix_str().to_string().into())
    }

    fn to_item_events(event: &MergeViewEvent, f: &mut dyn FnMut(ItemEvent)) {
        f(match event {
            MergeViewEvent::Changed => ItemEvent::UpdateTab,
            MergeViewEvent::Close => ItemEvent::CloseItem,
        })
    }

    // The pane asks about unsaved work only for singletons. The view doesn't expose a project
    // path or item, so the file can still be opened in its own tab and autosave leaves the
    // merge alone.
    fn buffer_kind(&self, _: &App) -> ItemBufferKind {
        ItemBufferKind::Singleton
    }

    fn is_dirty(&self, cx: &App) -> bool {
        !self.applied && self.has_choices(cx)
    }

    fn can_save(&self, _: &App) -> bool {
        !self.applied
    }

    fn save(
        &mut self,
        options: SaveOptions,
        _: Entity<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<Result<()>> {
        if options.autosave {
            return Task::ready(Ok(()));
        }
        let applied = self.apply(window, cx);
        cx.spawn(async move |_, _| {
            ensure!(applied.await?, "the merge was not applied");
            Ok(())
        })
    }

    fn reload(
        &mut self,
        _: Entity<Project>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Task<Result<()>> {
        Task::ready(Ok(()))
    }

    fn as_searchable(&self, _: &Entity<Self>, _: &App) -> Option<Box<dyn SearchableItemHandle>> {
        Some(Box::new(self.result_editor().clone()))
    }

    fn deactivated(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for editor in &self.editors {
            editor.update(cx, |editor, cx| editor.deactivated(window, cx));
        }
    }
}
