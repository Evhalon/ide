use editor::Editor;
use gpui::{Context, Empty, Entity, EventEmitter, Render, Subscription, Task, Window};
use language::Buffer;
use project::{ConflictSet, ProjectPath};
use ui::{ButtonLike, TintColor, Tooltip, prelude::*};
use workspace::{ItemHandle, ToolbarItemEvent, ToolbarItemLocation, ToolbarItemView};
use zed_actions::merge_tool::OpenConflictedFile;

use super::merge_view::MergeView;

/// The button at the top left of an editor whose file has conflicts. It opens the merge tool.
#[derive(Default)]
pub struct ConflictButton {
    buffer: Option<Entity<Buffer>>,
    conflict_set: Option<Entity<ConflictSet>>,
    load: Option<Task<()>>,
    subscription: Option<Subscription>,
}

impl ConflictButton {
    pub fn new() -> Self {
        Self::default()
    }

    pub(super) fn conflict_count(&self, cx: &App) -> usize {
        self.conflict_set
            .as_ref()
            .map_or(0, |set| set.read(cx).snapshot().conflicts.len())
    }

    fn location(&self, cx: &App) -> ToolbarItemLocation {
        if self.conflict_count(cx) == 0 {
            ToolbarItemLocation::Hidden
        } else {
            ToolbarItemLocation::PrimaryLeft
        }
    }

    fn path(&self, cx: &App) -> Option<ProjectPath> {
        let file = self.buffer.as_ref()?.read(cx).file()?;
        Some(ProjectPath::from_file(file.as_ref(), cx))
    }

    fn update_location(&mut self, cx: &mut Context<Self>) {
        cx.emit(ToolbarItemEvent::ChangeLocation(self.location(cx)));
        cx.notify();
    }

    fn watch(&mut self, editor: &Entity<Editor>, cx: &mut Context<Self>) {
        let editor = editor.read(cx);
        let buffer = editor.buffer().read(cx).as_singleton();
        if buffer == self.buffer {
            return;
        }
        *self = Self::default();
        let Some((buffer, project)) = buffer.zip(editor.project().cloned()) else {
            return;
        };
        self.buffer = Some(buffer.clone());
        let git_store = project.read(cx).git_store().clone();
        let conflict_set = git_store.update(cx, |store, cx| store.open_conflict_set(buffer, cx));
        self.load = Some(cx.spawn(async move |this, cx| {
            let conflict_set = conflict_set.await;
            this.update(cx, |this, cx| {
                this.subscription =
                    Some(cx.subscribe(&conflict_set, |this, _, _, cx| this.update_location(cx)));
                this.conflict_set = Some(conflict_set);
                this.update_location(cx);
            })
            // The toolbar was closed while its file was being checked.
            .ok();
        }));
    }
}

impl EventEmitter<ToolbarItemEvent> for ConflictButton {}

impl ToolbarItemView for ConflictButton {
    fn set_active_pane_item(
        &mut self,
        item: Option<&dyn ItemHandle>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> ToolbarItemLocation {
        let editor = item
            .filter(|item| item.downcast::<MergeView>().is_none())
            .and_then(|item| item.act_as::<Editor>(cx));
        match editor {
            Some(editor) => self.watch(&editor, cx),
            None => *self = Self::default(),
        }
        self.location(cx)
    }
}

impl Render for ConflictButton {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.conflict_count(cx);
        let Some(path) = self.path(cx).filter(|_| count > 0) else {
            return Empty.into_any_element();
        };
        let label = format!("Resolve conflicts ({count})");
        let action = OpenConflictedFile {
            worktree_id: path.worktree_id.to_proto(),
            path: path.path.as_unix_str().to_string(),
        };
        div()
            .flex_none()
            .mr_2()
            .debug_selector(|| "resolve-conflicts".into())
            .child(
                ButtonLike::new("resolve-conflicts")
                    .style(ButtonStyle::Tinted(TintColor::Error))
                    .size(ButtonSize::Medium)
                    .tab_index(0isize)
                    .aria_label(label.clone())
                    .child(
                        Icon::new(IconName::ArrowUpRight)
                            .size(IconSize::Small)
                            .color(Color::Error),
                    )
                    .child(Label::new(label).size(LabelSize::Small).color(Color::Error))
                    .tooltip(Tooltip::text(
                        "Compare the two versions and choose what to keep",
                    ))
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(Box::new(action.clone()), cx)
                    }),
            )
            .into_any_element()
    }
}
