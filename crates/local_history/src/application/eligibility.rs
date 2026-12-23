//! Which files may enter the history.

use gpui::{App, Entity};
use language::{Buffer, DiskState};
use project::Project;

/// The absolute path of the file of a buffer.
pub fn buffer_path(buffer: &Entity<Buffer>, cx: &App) -> Option<String> {
    let path = buffer.read(cx).file()?.as_local()?.abs_path(cx);
    path.to_str().map(str::to_owned)
}

/// The path of a buffer whose content can be recorded: neither private, nor
/// ignored by Git, nor one of the files of Git itself.
pub fn recordable_path(project: &Project, buffer: &Entity<Buffer>, cx: &App) -> Option<String> {
    let file = buffer.read(cx).file()?;
    if file.is_private() || is_ignored(project, file.as_ref(), cx) {
        return None;
    }
    let path = buffer_path(buffer, cx)?;
    let is_in_git_folder = std::path::Path::new(&path)
        .components()
        .any(|component| component.as_os_str() == ".git");
    (!is_in_git_folder).then_some(path)
}

pub fn is_on_disk(buffer: &Buffer) -> bool {
    buffer
        .file()
        .is_some_and(|file| matches!(file.disk_state(), DiskState::Present { .. }))
}

fn is_ignored(project: &Project, file: &dyn language::File, cx: &App) -> bool {
    let Some(worktree) = project.worktree_for_id(file.worktree_id(cx), cx) else {
        return false;
    };
    let worktree = worktree.read(cx);
    // The entry of a new file may not be there yet: then its folder decides.
    let mut path = Some(&**file.path());
    while let Some(current) = path {
        if let Some(entry) = worktree.entry_for_path(current) {
            return entry.is_ignored;
        }
        path = current.parent();
    }
    false
}
