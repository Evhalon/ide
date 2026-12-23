use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context as _, Result, anyhow, bail};
use futures::FutureExt as _;
use gpui::BackgroundExecutor;
use util::command::{Stdio, new_command};

const TIMEOUT: Duration = Duration::from_secs(60);

pub fn avdmanager(sdk: &Path) -> Option<PathBuf> {
    let executable = if cfg!(windows) {
        "avdmanager.bat"
    } else {
        "avdmanager"
    };
    let mut versions = std::fs::read_dir(sdk.join("cmdline-tools"))
        .ok()?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.join("bin").join(executable).is_file())
        .collect::<Vec<_>>();
    versions.sort_by_key(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let version = name
            .split(['.', '-'])
            .map_while(|part| part.parse::<u32>().ok())
            .collect::<Vec<_>>();
        (name == "latest", version)
    });
    Some(versions.pop()?.join("bin").join(executable))
}

/// Android Studio's own Java always suits the SDK tools, while the user's may be too old.
fn bundled_java() -> Option<PathBuf> {
    let home = util::paths::home_dir();
    [
        PathBuf::from("/Applications/Android Studio.app/Contents/jbr/Contents/Home"),
        home.join("Applications/Android Studio.app/Contents/jbr/Contents/Home"),
        PathBuf::from("/opt/android-studio/jbr"),
        home.join("android-studio/jbr"),
        PathBuf::from("C:/Program Files/Android/Android Studio/jbr"),
    ]
    .into_iter()
    .find(|path| path.join("bin").is_dir())
}

pub async fn avdmanager_output(
    tool: &Path,
    args: &[&str],
    executor: &BackgroundExecutor,
) -> Result<String> {
    let mut command = new_command(tool);
    command.args(args).stdin(Stdio::null()).kill_on_drop(true);
    if let Some(java) = bundled_java() {
        command.env("JAVA_HOME", java);
    }
    let output = futures::select_biased! {
        output = command.output().fuse() => output.context("running avdmanager")?,
        _ = executor.timer(TIMEOUT).fuse() => return Err(anyhow!("avdmanager timed out")),
    };
    if !output.status.success() {
        let errors = String::from_utf8_lossy(&output.stderr);
        bail!("avdmanager failed: {}", errors.trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
