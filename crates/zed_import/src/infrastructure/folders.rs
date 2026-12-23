use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::Result;

use super::{locations::Locations, safe_writer::SafeWriter};
use crate::domain::{kind::ImportKind, plan::PlanItem, report::ImportOutcome};

/// Folders of independent files, compared by name.
pub const FOLDERS: &[(ImportKind, &str)] = &[
    (ImportKind::Snippets, "snippets"),
    (ImportKind::Themes, "themes"),
];

pub fn plan_folder(
    kind: ImportKind,
    name: &str,
    source: &Locations,
    target: &Locations,
) -> PlanItem {
    let files = json_files(&source.config.join(name)).unwrap_or_default();
    let target = target.config.join(name);
    PlanItem {
        kind,
        found: files.len(),
        conflicts: files
            .iter()
            .filter_map(|file| file.file_name())
            .filter(|name| fs::symlink_metadata(target.join(name)).is_ok())
            .count(),
    }
}

pub fn import_folder(
    kind: ImportKind,
    name: &str,
    source: &Locations,
    target: &Locations,
    writer: &SafeWriter,
) -> ImportOutcome {
    let mut outcome = ImportOutcome::new(kind);
    let files = match json_files(&source.config.join(name)) {
        Ok(files) => files,
        Err(error) => {
            outcome.errors.push(format!("{name}: {error:#}"));
            return outcome;
        }
    };
    for file in files {
        let Some(file_name) = file.file_name() else {
            continue;
        };
        let destination = target.config.join(name).join(file_name);
        if fs::symlink_metadata(&destination).is_ok() {
            outcome.kept += 1;
            continue;
        }
        let copied = fs::read(&file)
            .map_err(anyhow::Error::from)
            .and_then(|content| writer.write(&destination, &content));
        match copied {
            Ok(()) => outcome.imported += 1,
            Err(error) => outcome
                .errors
                .push(format!("{}: {error:#}", file_name.to_string_lossy())),
        }
    }
    outcome
}

fn json_files(folder: &Path) -> Result<Vec<PathBuf>> {
    if !folder.is_dir() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
            && path.is_file()
        {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}
