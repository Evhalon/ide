use crate::{
    domain::{
        kind::ImportKind,
        plan::{ImportPlan, PlanItem},
        recent::RecentProject,
        report::ImportReport,
    },
    infrastructure::{
        config_files::config_files,
        extensions::{import_extensions, plan_extensions},
        folders::{FOLDERS, import_folder, plan_folder},
        locations::Locations,
        recent_projects::read_recent_projects,
        safe_writer::SafeWriter,
    },
};

/// Looks at what Zed has, without changing anything. Blocking.
pub fn detect(source: &Locations, target: &Locations) -> ImportPlan {
    if !source.exists() {
        return ImportPlan::default();
    }
    let mut items: Vec<PlanItem> = config_files()
        .iter()
        .map(|file| file.plan(source, target))
        .collect();
    items.extend(
        FOLDERS
            .iter()
            .map(|(kind, name)| plan_folder(*kind, name, source, target)),
    );
    items.push(plan_extensions(source, target));
    let (projects, errors) = read_recent_projects(source);
    for error in errors {
        log::warn!("{error}");
    }
    items.push(PlanItem {
        kind: ImportKind::RecentProjects,
        found: projects.len(),
        conflicts: 0,
    });
    ImportPlan::new(true, items)
}

pub struct FilesImport {
    pub report: ImportReport,
    /// Still to be added to the workspace database, which is reached through the app.
    pub projects: Vec<RecentProject>,
    pub project_errors: Vec<String>,
}

/// Imports everything that lives in files. Blocking. A failure never stops the rest.
pub fn import_files(source: &Locations, target: &Locations, timestamp: &str) -> FilesImport {
    let writer = SafeWriter::new(source, timestamp);
    let mut report = ImportReport::default();
    for file in config_files() {
        report.push(file.import(source, target, &writer));
    }
    for (kind, name) in FOLDERS {
        report.push(import_folder(*kind, name, source, target, &writer));
    }
    report.push(import_extensions(source, target, &writer));
    let (projects, project_errors) = read_recent_projects(source);
    FilesImport {
        report,
        projects,
        project_errors,
    }
}
