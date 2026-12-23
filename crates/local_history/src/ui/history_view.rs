//! The tab with the versions on the left and the difference on the right.

use std::ops::Range;

use gpui::{
    Context, Entity, FocusHandle, SharedString, Subscription, Task, UniformListScrollHandle,
    WeakEntity, Window,
};
use language::Buffer;
use project::Project;
use text::{Anchor, ToPoint as _};
use workspace::Workspace;

use super::{
    timeline_list::{ListLine, lines_by_day},
    version_loading::ShownVersion,
    when::Clock,
};
use crate::application::{
    service::HistoryService,
    timeline::{self, Scope, TimelineRow, project_roots},
};

#[derive(Clone)]
pub enum Target {
    File(String),
    Selection {
        path: String,
        buffer: Entity<Buffer>,
        range: Range<Anchor>,
    },
    Project,
}

pub struct HistoryView {
    pub(super) target: Target,
    pub(super) project: Entity<Project>,
    pub(super) workspace: WeakEntity<Workspace>,
    pub(super) rows: Vec<TimelineRow>,
    pub(super) lines: Vec<ListLine>,
    pub(super) selected: usize,
    pub(super) clock: Clock,
    pub(super) is_loading: bool,
    pub(super) message: Option<SharedString>,
    pub(super) shown: Option<ShownVersion>,
    pub(super) focus_handle: FocusHandle,
    pub(super) scroll_handle: UniformListScrollHandle,
    _load_task: Task<()>,
    pub(super) _show_task: Task<()>,
    pub(super) _saved_subscription: Option<Subscription>,
}

impl HistoryView {
    pub fn new(
        target: Target,
        selected_id: Option<i64>,
        project: Entity<Project>,
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            target,
            project,
            workspace,
            rows: Vec::new(),
            lines: Vec::new(),
            selected: 0,
            clock: Clock::local(),
            is_loading: false,
            message: None,
            shown: None,
            focus_handle: cx.focus_handle(),
            scroll_handle: UniformListScrollHandle::new(),
            _load_task: Task::ready(()),
            _show_task: Task::ready(()),
            _saved_subscription: None,
        };
        this.reload(selected_id, window, cx);
        this
    }

    pub fn reload(
        &mut self,
        selected_id: Option<i64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let scope = match &self.target {
            Target::File(path) => Scope::File(path.clone()),
            Target::Project => Scope::Project(project_roots(self.project.read(cx), cx)),
            Target::Selection {
                path,
                buffer,
                range,
            } => {
                let buffer = buffer.read(cx);
                let points = range.start.to_point(buffer)..range.end.to_point(buffer);
                Scope::Selection {
                    path: path.clone(),
                    rows: points.start.row..points.end.row + 1,
                    current: buffer.text(),
                }
            }
        };
        let rows = timeline::load(&HistoryService::global(cx), scope, cx);
        self.is_loading = true;
        self._load_task = cx.spawn_in(window, async move |this, cx| {
            let rows = rows.await;
            this.update_in(cx, |this, window, cx| {
                this.is_loading = false;
                match rows {
                    Ok(rows) => this.set_rows(rows, selected_id, window, cx),
                    Err(error) => this.fail(&error, cx),
                }
            })
            .ok();
        });
        cx.notify();
    }

    fn set_rows(
        &mut self,
        rows: Vec<TimelineRow>,
        selected_id: Option<i64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.lines = lines_by_day(&rows, &self.clock);
        let selected = selected_id.and_then(|id| rows.iter().position(|row| row.entry.id == id));
        self.rows = rows;
        self.message = None;
        self.select(selected.unwrap_or(0), window, cx);
    }

    pub(super) fn fail(&mut self, error: &anyhow::Error, cx: &mut Context<Self>) {
        self.shown = None;
        self.message = Some(format!("Can't show this version: {error}").into());
        cx.notify();
    }
}
