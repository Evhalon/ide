use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use fs::Fs;
use futures::StreamExt as _;
use util::ResultExt as _;

/// The files of a folder whose name starts and ends as asked, in alphabetical order.
pub(crate) async fn list_files(
    directory: &Path,
    prefix: &str,
    suffix: &str,
    fs: &Arc<dyn Fs>,
) -> Vec<PathBuf> {
    let Ok(entries) = fs.read_dir(directory).await else {
        return Vec::new();
    };
    let mut paths = entries
        .filter_map(|entry| async move { entry.log_err() })
        .collect::<Vec<_>>()
        .await;
    paths.retain(|path| {
        path.file_name().is_some_and(|name| {
            let name = name.to_string_lossy();
            name.starts_with(prefix) && name.ends_with(suffix)
        })
    });
    paths.sort();
    paths
}
