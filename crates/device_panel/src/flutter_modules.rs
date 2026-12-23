use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context as _, Result, anyhow};
use fs::Fs;
use serde::Deserialize;
use url::Url;
use util::ResultExt as _;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PackageConfig {
    packages: Vec<Package>,
    pub_cache: Option<String>,
    flutter_root: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Package {
    root_uri: String,
}

/// Returns the folders of the packages that are developed together with the app, as resolved by
/// the last `pub get`. Empty when the app hasn't been resolved yet.
pub async fn local_modules(app_root: &Path, fs: &Arc<dyn Fs>) -> Vec<PathBuf> {
    let Ok(contents) = fs
        .load(&app_root.join(".dart_tool/package_config.json"))
        .await
    else {
        return Vec::new();
    };
    parse_local_modules(&contents, app_root)
        .log_err()
        .unwrap_or_default()
}

fn parse_local_modules(json: &str, app_root: &Path) -> Result<Vec<PathBuf>> {
    let config: PackageConfig =
        serde_json::from_str(json).context("parsing package_config.json")?;
    let base = Url::from_directory_path(app_root.join(".dart_tool"))
        .map_err(|()| anyhow!("{} is not absolute", app_root.display()))?;
    let resolve = |uri: &str| -> Option<PathBuf> {
        let path = base.join(uri).ok()?.to_file_path().ok()?;
        // Rebuilding the path drops the trailing separator that directory URIs carry.
        Some(path.components().collect())
    };
    let external_roots = [config.pub_cache, config.flutter_root]
        .into_iter()
        .flatten()
        .filter_map(|uri| resolve(&uri))
        .collect::<Vec<_>>();
    let mut modules = config
        .packages
        .iter()
        .filter_map(|package| resolve(&package.root_uri))
        .filter(|root| {
            root != app_root
                && !external_roots
                    .iter()
                    .any(|external| root.starts_with(external))
                // Files written by older versions of pub don't say where the cache is.
                && !root
                    .components()
                    .any(|component| component.as_os_str() == ".pub-cache")
        })
        .collect::<Vec<_>>();
    modules.sort();
    modules.dedup();
    Ok(modules)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn finds_modules_inside_and_outside_the_app() {
        let modules = parse_local_modules(
            r#"{
                "packages": [
                    {"name": "app", "rootUri": "../"},
                    {"name": "shared", "rootUri": "../../shared%20code"},
                    {"name": "local", "rootUri": "../packages/local/"},
                    {"name": "absolute", "rootUri": "file:///other/module"},
                    {"name": "http", "rootUri": "file:///home/me/cache/http-1.0.0"},
                    {"name": "old", "rootUri": "file:///home/me/.pub-cache/old-1.0.0"},
                    {"name": "flutter", "rootUri": "file:///sdk/packages/flutter"}
                ],
                "pubCache": "file:///home/me/cache",
                "flutterRoot": "file:///sdk"
            }"#,
            Path::new("/my work/app"),
        )
        .expect("valid package config");
        assert_eq!(
            modules,
            [
                "/my work/app/packages/local",
                "/my work/shared code",
                "/other/module"
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn rejects_malformed_files() {
        assert!(parse_local_modules("{", Path::new("/work/app")).is_err());
    }
}
