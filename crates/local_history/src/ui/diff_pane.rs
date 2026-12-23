//! The difference between a version and the current file.

use std::{ops::Range, sync::Arc, time::Duration};

use anyhow::{Context as _, Result};
use buffer_diff::BufferDiff;
use editor::{EditorSettings, HiddenUnstagedDiffHunkRenderer, SplittableEditor};
use gpui::{AppContext as _, AsyncWindowContext, Entity, Subscription, Task, WeakEntity};
use language::{Buffer, BufferEvent, Capability};
use multi_buffer::MultiBuffer;
use project::Project;
use settings::Settings as _;
use text::Point;
use workspace::Workspace;

const RECALCULATE_DEBOUNCE: Duration = Duration::from_millis(250);

pub struct DiffPane {
    pub editor: Entity<SplittableEditor>,
    _subscription: Subscription,
}

struct Recalculation {
    diff: Entity<BufferDiff>,
    version: Entity<Buffer>,
    current: Entity<Buffer>,
    _task: Task<()>,
}

impl DiffPane {
    /// `shown` limits the difference to a part of the current file.
    pub async fn open(
        version: &str,
        current: Entity<Buffer>,
        shown: Option<Range<Point>>,
        project: Entity<Project>,
        workspace: WeakEntity<Workspace>,
        cx: &mut AsyncWindowContext,
    ) -> Result<Self> {
        let version = cx.new(|cx| {
            let mut buffer = Buffer::local(version, cx);
            let current = current.read(cx);
            if let Some(registry) = current.language_registry() {
                buffer.set_language_registry(registry);
            }
            buffer.set_language(current.language().cloned(), cx);
            buffer.set_capability(Capability::ReadOnly, cx);
            buffer
        });
        let diff = cx.new(|cx| {
            let snapshot = current.read(cx).snapshot();
            BufferDiff::new_with_base_text_buffer(&snapshot.text, version.clone(), cx)
        });
        update_diff(&diff, &version, &current, cx).await;
        let workspace = workspace.upgrade().context("the window was closed")?;
        cx.update(|window, cx| {
            let shown =
                shown.unwrap_or_else(|| Point::zero()..current.read(cx).snapshot().max_point());
            let contents = cx.new(|cx| {
                let mut contents = MultiBuffer::new(Capability::ReadOnly);
                contents.set_excerpts_for_buffer(current.clone(), [shown], 0, cx);
                contents.add_diff(diff.clone(), cx);
                contents
            });
            let style = EditorSettings::get_global(cx).diff_view_style;
            let editor = cx.new(|cx| {
                let editor = SplittableEditor::new(style, contents, project, workspace, window, cx);
                editor.set_diff_hunk_renderer(Some(Arc::new(HiddenUnstagedDiffHunkRenderer)), cx);
                editor
                    .rhs_editor()
                    .update(cx, |editor, _| editor.set_read_only(true));
                editor
            });
            let recalculation = cx.new(|_| Recalculation {
                diff,
                version,
                current: current.clone(),
                _task: Task::ready(()),
            });
            Self {
                editor,
                _subscription: cx.subscribe(&current, move |_, event, cx| {
                    if matches!(event, BufferEvent::Edited { .. } | BufferEvent::Reparsed) {
                        recalculation.update(cx, |this, cx| {
                            let (diff, version) = (this.diff.clone(), this.version.clone());
                            let current = this.current.clone();
                            this._task = cx.spawn(async move |_, cx| {
                                cx.background_executor().timer(RECALCULATE_DEBOUNCE).await;
                                update_diff(&diff, &version, &current, cx).await;
                            });
                        });
                    }
                }),
            }
        })
    }
}

async fn update_diff(
    diff: &Entity<BufferDiff>,
    version: &Entity<Buffer>,
    current: &Entity<Buffer>,
    cx: &mut gpui::AsyncApp,
) {
    let version = version.read_with(cx, |buffer, _| buffer.snapshot());
    let current = current.read_with(cx, |buffer, _| buffer.snapshot());
    let text = Arc::<str>::from(version.text());
    let update = diff.update(cx, |diff, cx| {
        diff.update_diff(current.text.clone(), &version, Some(text), cx)
    });
    let update = update.await;
    diff.update(cx, |diff, cx| {
        diff.set_snapshot(update, cx);
    });
}
