use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result};

use super::{locations::Locations, safe_writer::SafeWriter};
use crate::domain::{kind::ImportKind, plan::PlanItem, report::ImportOutcome};

pub fn plan_extensions(source: &Locations, target: &Locations) -> PlanItem {
    let extensions = installed(&source.installed_extensions()).unwrap_or_default();
    PlanItem {
        kind: ImportKind::Extensions,
        found: extensions.len(),
        conflicts: extensions
            .iter()
            .filter(|extension| is_installed(extension, target))
            .count(),
    }
}

pub fn import_extensions(
    source: &Locations,
    target: &Locations,
    writer: &SafeWriter,
) -> ImportOutcome {
    let mut outcome = ImportOutcome::new(ImportKind::Extensions);
    let extensions = match installed(&source.installed_extensions()) {
        Ok(extensions) => extensions,
        Err(error) => {
            outcome.errors.push(format!("Extensions: {error:#}"));
            return outcome;
        }
    };
    for extension in extensions {
        if is_installed(&extension, target) {
            outcome.kept += 1;
            continue;
        }
        match copy_extension(&extension, target, writer) {
            Ok(()) => outcome.imported += 1,
            Err(error) => outcome.errors.push(format!(
                "{}: {error:#}",
                extension.file_name().unwrap_or_default().to_string_lossy()
            )),
        }
    }
    outcome
}

fn is_installed(extension: &Path, target: &Locations) -> bool {
    extension
        .file_name()
        .is_some_and(|name| fs::symlink_metadata(target.installed_extensions().join(name)).is_ok())
}

/// Development extensions are links to a folder of the user, so they are not listed.
fn installed(folder: &Path) -> Result<Vec<PathBuf>> {
    if !folder.is_dir() {
        return Ok(Vec::new());
    }
    let mut extensions = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        let has_manifest = ["extension.toml", "extension.json"]
            .iter()
            .any(|manifest| path.join(manifest).is_file());
        if entry.file_type()?.is_dir() && has_manifest {
            extensions.push(path);
        }
    }
    extensions.sort();
    Ok(extensions)
}

/// Copies next to the destination and then renames, so that the extension store, which
/// watches the folder, never loads half an extension.
fn copy_extension(extension: &Path, target: &Locations, writer: &SafeWriter) -> Result<()> {
    let name = extension.file_name().context("Invalid extension")?;
    let installed = writer.resolve(&target.installed_extensions())?;
    fs::create_dir_all(&installed)?;
    let parent = installed.parent().context("Invalid extensions folder")?;
    let staging = tempfile::Builder::new()
        .prefix("zed-import-")
        .tempdir_in(parent)?;
    let copy = staging.path().join(name);
    copy_tree(extension, &copy)?;
    fs::rename(&copy, installed.join(name))?;
    Ok(())
}

fn copy_tree(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let destination = destination.join(entry.file_name());
        if file_type.is_dir() {
            copy_tree(&entry.path(), &destination)?;
        } else if file_type.is_file() {
            fs::copy(entry.path(), &destination)?;
        } else {
            log::warn!("Skipped link {} while importing", entry.path().display());
        }
    }
    Ok(())
}
