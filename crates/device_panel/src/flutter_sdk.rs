use std::{path::Path, sync::Arc};

use fs::Fs;

/// Prefers the SDK that FVM pins for the project and falls back to the one in `PATH`.
pub async fn flutter_program(app_root: &Path, worktree_root: &Path, fs: &Arc<dyn Fs>) -> String {
    let executable = if cfg!(windows) {
        "flutter.bat"
    } else {
        "flutter"
    };
    for directory in app_root
        .ancestors()
        .take_while(|directory| directory.starts_with(worktree_root))
    {
        let program = directory.join(".fvm/flutter_sdk/bin").join(executable);
        // FVM leaves the link behind when the version it points to is removed.
        if fs.is_file(&program).await {
            return program.to_string_lossy().into_owned();
        }
    }
    executable.to_string()
}
