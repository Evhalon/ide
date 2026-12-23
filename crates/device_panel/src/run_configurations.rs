use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use fs::Fs;
use util::ResultExt as _;

use crate::{
    files::list_files,
    idea_configurations::parse_idea_configurations,
    vscode_configurations::parse_vscode_configurations,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunConfiguration {
    pub name: String,
    /// Relative to the app root once loaded.
    pub entrypoint: Option<PathBuf>,
    pub flavor: Option<String>,
    pub args: Vec<String>,
    /// The device named by `-d`, such as `chrome`.
    pub device: Option<String>,
}

/// Collects what Android Studio and VS Code would offer to run, or the entrypoints when they
/// offer nothing.
pub async fn load_run_configurations(
    app_root: &Path,
    worktree_root: &Path,
    fs: &Arc<dyn Fs>,
) -> Vec<RunConfiguration> {
    let mut configurations = Vec::new();
    for directory in app_root
        .ancestors()
        .take_while(|directory| directory.starts_with(worktree_root))
    {
        for configuration in load_directory(directory, fs).await {
            let Some(configuration) = localize(configuration, app_root) else {
                continue;
            };
            let exists = match &configuration.entrypoint {
                Some(entrypoint) => fs.is_file(&app_root.join(entrypoint)).await,
                None => false,
            };
            // Android Studio often keeps several copies of a configuration with the same name.
            let is_listed = configurations.iter().any(|listed: &RunConfiguration| {
                listed.name.to_lowercase() == configuration.name.to_lowercase()
            });
            if exists && !is_listed {
                configurations.push(configuration);
            }
        }
    }
    if !configurations.is_empty() {
        return configurations;
    }
    for path in list_files(&app_root.join("lib"), "main", ".dart", fs).await {
        let Some(entrypoint) = path.strip_prefix(app_root).ok().map(Path::to_path_buf) else {
            continue;
        };
        // Generators write next to the entrypoint, as in `main.directories.g.dart`.
        let is_generated = path.with_extension("").extension().is_some();
        if !is_generated
            && let Some(name) = entrypoint.file_name()
        {
            configurations.push(RunConfiguration {
                name: name.to_string_lossy().into_owned(),
                entrypoint: Some(entrypoint),
                ..Default::default()
            });
        }
    }
    configurations
}

async fn load_directory(directory: &Path, fs: &Arc<dyn Fs>) -> Vec<RunConfiguration> {
    let mut idea_files = vec![directory.join(".idea/workspace.xml")];
    idea_files.extend(list_files(&directory.join(".idea/runConfigurations"), "", ".xml", fs).await);
    idea_files.extend(list_files(&directory.join(".run"), "", ".run.xml", fs).await);

    let mut configurations = Vec::new();
    for path in idea_files {
        // Most projects lack some of these files, so only malformed ones are worth reporting.
        if let Ok(contents) = fs.load(&path).await {
            configurations.extend(
                parse_idea_configurations(&contents, directory)
                    .log_err()
                    .unwrap_or_default(),
            );
        }
    }
    if let Ok(contents) = fs.load(&directory.join(".vscode/launch.json")).await {
        configurations.extend(
            parse_vscode_configurations(&contents, directory)
                .log_err()
                .unwrap_or_default(),
        );
    }
    configurations
}

/// Makes the entrypoint relative to the app, or returns `None` when it belongs to another one.
fn localize(configuration: RunConfiguration, app_root: &Path) -> Option<RunConfiguration> {
    let entrypoint = configuration.entrypoint?;
    let mut flavor = configuration.flavor;
    let mut device = configuration.device;
    let mut args = Vec::new();
    let mut remaining = configuration.args.into_iter();
    while let Some(arg) = remaining.next() {
        if matches!(arg.as_str(), "-d" | "--device-id") {
            device = remaining.next().or(device);
        } else if let Some(value) = arg.strip_prefix("--device-id=") {
            device = Some(value.to_string());
        } else if arg == "--flavor" {
            flavor = flavor.or(remaining.next());
        } else if let Some(value) = arg.strip_prefix("--flavor=") {
            flavor = flavor.or_else(|| Some(value.to_string()));
        } else {
            args.push(arg);
        }
    }
    Some(RunConfiguration {
        name: configuration.name,
        entrypoint: Some(entrypoint.strip_prefix(app_root).ok()?.to_path_buf()),
        flavor,
        args,
        device,
    })
}

#[cfg(test)]
#[path = "run_configurations_tests.rs"]
mod tests;
