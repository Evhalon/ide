//! Records the changes of the files of a project as they happen.

use collections::HashMap;
use gpui::{Context, Entity, Subscription, WeakEntity};
use language::{Buffer, BufferEvent, DiskState};
use project::{Project, buffer_store::BufferStoreEvent};
use rope::Rope;
use text::BufferId;

use super::{
    eligibility::{is_on_disk, recordable_path},
    recording::record_rope,
    service::{HistoryService, now_ms},
};
use crate::domain::entry::EntryKind;

struct TrackedBuffer {
    /// What the file contained when it was last read or written. A rope
    /// shares its text with the buffer, so keeping it is cheap.
    on_disk: Option<Rope>,
    _subscription: Subscription,
}

pub struct ProjectWatcher {
    project: WeakEntity<Project>,
    pub(super) service: HistoryService,
    buffers: HashMap<BufferId, TrackedBuffer>,
    _subscriptions: [Subscription; 2],
}

impl ProjectWatcher {
    pub fn new(project: &Entity<Project>, service: HistoryService, cx: &mut Context<Self>) -> Self {
        let buffer_store = project.read(cx).buffer_store().clone();
        let subscriptions = [
            cx.subscribe(&buffer_store, |this, _, event, cx| match event {
                BufferStoreEvent::BufferAdded(buffer) => this.track(buffer, cx),
                BufferStoreEvent::BufferDropped(id) => {
                    this.buffers.remove(id);
                }
                _ => {}
            }),
            cx.subscribe(project, Self::on_project_event),
        ];
        let mut this = Self {
            project: project.downgrade(),
            service,
            buffers: HashMap::default(),
            _subscriptions: subscriptions,
        };
        for buffer in project.read(cx).opened_buffers(cx) {
            this.track(&buffer, cx);
        }
        this
    }

    fn track(&mut self, buffer: &Entity<Buffer>, cx: &mut Context<Self>) {
        let subscription = cx.subscribe(buffer, Self::on_buffer_event);
        let contents = buffer.read(cx);
        let is_clean = is_on_disk(contents) && !contents.is_dirty();
        let tracked = TrackedBuffer {
            on_disk: is_clean.then(|| contents.as_rope().clone()),
            _subscription: subscription,
        };
        self.buffers.insert(contents.remote_id(), tracked);
    }

    fn on_buffer_event(
        &mut self,
        buffer: Entity<Buffer>,
        event: &BufferEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            BufferEvent::Saved => self.record_change(&buffer, EntryKind::Saved, cx),
            BufferEvent::Reloaded => self.record_change(&buffer, EntryKind::External, cx),
            BufferEvent::FileHandleChanged => {
                let is_deleted = buffer
                    .read(cx)
                    .file()
                    .is_some_and(|file| file.disk_state() == DiskState::Deleted);
                if is_deleted {
                    self.record_change(&buffer, EntryKind::Deleted, cx);
                }
            }
            _ => {}
        }
    }

    /// Only takes snapshots: the work happens in the background.
    fn record_change(&mut self, buffer: &Entity<Buffer>, kind: EntryKind, cx: &mut Context<Self>) {
        let contents = buffer.read(cx);
        let Some(tracked) = self.buffers.get_mut(&contents.remote_id()) else {
            return;
        };
        let after = (kind != EntryKind::Deleted).then(|| contents.as_rope().clone());
        let before = match &after {
            Some(after) => tracked.on_disk.replace(after.clone()),
            None => tracked.on_disk.clone(),
        };
        let line_ending = contents.line_ending();
        let Some(project) = self.project.upgrade() else {
            return;
        };
        let Some(path) = recordable_path(project.read(cx), buffer, cx) else {
            return;
        };
        self.service.record(move |store| {
            if let Some(before) = before {
                record_rope(store, &path, EntryKind::Original, &before, line_ending)?;
            }
            match after {
                Some(after) => record_rope(store, &path, kind, &after, line_ending),
                None => store.record_deletion(&path, now_ms()).map(|_| ()),
            }
        });
    }
}
