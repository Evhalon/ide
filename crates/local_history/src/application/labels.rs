//! Gives a name to the current state of a project.

use gpui::App;
use project::Project;

use super::{
    eligibility::{is_on_disk, recordable_path},
    recording::record_rope,
    service::{HistoryService, now_ms},
    timeline::project_roots,
};
use crate::domain::entry::EntryKind;

/// Also records the open files that the history doesn't know yet, so that the
/// label has something to go back to. Unsaved changes are not part of it.
pub fn put_label(project: &Project, name: String, cx: &App) {
    let roots = project_roots(project, cx);
    let open_files = project
        .opened_buffers(cx)
        .into_iter()
        .filter_map(|buffer| {
            let path = recordable_path(project, &buffer, cx)?;
            let buffer = buffer.read(cx);
            (is_on_disk(buffer) && !buffer.is_dirty())
                .then(|| (path, buffer.as_rope().clone(), buffer.line_ending()))
        })
        .collect::<Vec<_>>();
    HistoryService::global(cx).record(move |store| {
        for (path, text, line_ending) in open_files {
            record_rope(store, &path, EntryKind::Original, &text, line_ending)?;
        }
        let now = now_ms();
        for root in roots {
            store.put_label(&root, &name, now)?;
        }
        Ok(())
    });
}
