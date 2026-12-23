use std::path::Path;

use anyhow::Result;
use serde::Deserialize;
use util::paths::normalize_path;

use crate::run_configurations::RunConfiguration;

#[derive(Deserialize)]
struct LaunchFile {
    #[serde(default)]
    configurations: Vec<serde_json_lenient::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LaunchConfiguration {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    request: Option<String>,
    program: Option<String>,
    cwd: Option<String>,
    flutter_mode: Option<String>,
    device_id: Option<String>,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    tool_args: Vec<String>,
}

/// Reads the Dart launch configurations of a VS Code `launch.json`. `workspace_dir` is the folder
/// holding `.vscode`. Entrypoints are returned as absolute paths.
pub(crate) fn parse_vscode_configurations(
    json: &str,
    workspace_dir: &Path,
) -> Result<Vec<RunConfiguration>> {
    let file: LaunchFile = serde_json_lenient::from_str(json)?;
    Ok(file
        .configurations
        .into_iter()
        // Other debuggers use the same keys with different types, so skip what doesn't fit.
        .filter_map(|value| serde_json_lenient::from_value::<LaunchConfiguration>(value).ok())
        .filter(|configuration| {
            configuration.kind == "dart" && configuration.request.as_deref() != Some("attach")
        })
        .map(|configuration| run_configuration(configuration, workspace_dir))
        .collect())
}

fn run_configuration(configuration: LaunchConfiguration, workspace_dir: &Path) -> RunConfiguration {
    let resolve = |path: &str, base: &Path| {
        let path = path
            .replace("${workspaceFolder}", &workspace_dir.to_string_lossy())
            .replace("${workspaceRoot}", &workspace_dir.to_string_lossy());
        normalize_path(&base.join(path))
    };
    let directory = configuration.cwd.map_or_else(
        || workspace_dir.to_path_buf(),
        |cwd| resolve(&cwd, workspace_dir),
    );
    let program = configuration.program.as_deref().unwrap_or("lib/main.dart");
    let mode = configuration
        .flutter_mode
        .filter(|mode| matches!(mode.as_str(), "profile" | "release"))
        .map(|mode| format!("--{mode}"));
    RunConfiguration {
        name: configuration.name,
        entrypoint: Some(resolve(program, &directory)),
        flavor: None,
        device: configuration.device_id,
        args: mode
            .into_iter()
            .chain(configuration.tool_args)
            .chain(configuration.args)
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use std::path::PathBuf;

    #[test]
    fn reads_dart_launch_configurations() {
        let configurations = parse_vscode_configurations(
            r#"{
                // Shared with the team
                "version": "0.2.0",
                "configurations": [
                    {"name": "Node", "type": "node", "request": "launch", "args": "x"},
                    {"name": "Attach", "type": "dart", "request": "attach"},
                    {"name": "Default", "type": "dart", "request": "launch", "cwd": "app"},
                    {
                        "name": "Staging", "type": "dart", "request": "launch",
                        "program": "${workspaceFolder}/app/lib/main_staging.dart",
                        "flutterMode": "profile",
                        "toolArgs": ["--flavor", "staging"],
                    },
                ],
            }"#,
            Path::new("/work"),
        )
        .expect("valid launch.json");
        assert_eq!(
            configurations,
            [
                RunConfiguration {
                    name: "Default".to_string(),
                    entrypoint: Some(PathBuf::from("/work/app/lib/main.dart")),
                    ..Default::default()
                },
                RunConfiguration {
                    name: "Staging".to_string(),
                    entrypoint: Some(PathBuf::from("/work/app/lib/main_staging.dart")),
                    flavor: None,
                    device: None,
                    args: ["--profile", "--flavor", "staging"]
                        .map(str::to_string)
                        .to_vec(),
                },
            ]
        );
    }
}
