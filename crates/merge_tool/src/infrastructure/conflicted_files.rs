use gpui::App;
use project::{Project, ProjectPath};

/// The files of the project that Git still marks as conflicted, in the order of their paths.
pub fn conflicted_files(project: &Project, cx: &App) -> Vec<ProjectPath> {
    let repositories = project.git_store().read(cx).repositories();
    let mut paths = Vec::new();
    for repository in repositories.values() {
        let repository = repository.read(cx);
        paths.extend(
            repository
                .cached_status()
                .filter(|entry| entry.status.is_conflicted())
                .filter_map(|entry| repository.repo_path_to_project_path(&entry.repo_path, cx)),
        );
    }
    paths.sort();
    paths.dedup();
    paths
}
