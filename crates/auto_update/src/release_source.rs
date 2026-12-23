use anyhow::{Context as _, Result};
use http_client::{HttpClient, http};
use semver::Version;
use smol::io::AsyncReadExt as _;

use crate::ReleaseAsset;

/// The repository whose GitHub releases carry the app and its updates.
const RELEASES_URL: &str = "https://github.com/Evhalon/asteriden-releases/releases";

/// Every release has one manifest per asset and platform, written by `script/ci/publish-release`.
fn manifest_url(version: Option<&Version>, asset: &str, os: &str, arch: &str) -> String {
    let location = match version {
        Some(version) => format!(
            "download/v{}.{}.{}",
            version.major, version.minor, version.patch
        ),
        None => "latest/download".to_string(),
    };
    format!("{RELEASES_URL}/{location}/{asset}-{os}-{arch}.json")
}

pub(crate) fn notes_url(version: &Version) -> String {
    format!(
        "{RELEASES_URL}/tag/v{}.{}.{}",
        version.major, version.minor, version.patch
    )
}

pub(crate) async fn fetch(
    client: &dyn HttpClient,
    version: Option<&Version>,
    asset: &str,
    os: &str,
    arch: &str,
) -> Result<Option<ReleaseAsset>> {
    let url = manifest_url(version, asset, os, arch);
    let mut response = client.get(&url, Default::default(), true).await?;
    if response.status() == http::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let mut body = Vec::new();
    response.body_mut().read_to_end(&mut body).await?;
    anyhow::ensure!(
        response.status().is_success(),
        "failed to fetch {url}: {}",
        response.status()
    );
    serde_json::from_slice(&body)
        .with_context(|| format!("reading the release manifest {url}"))
        .map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_manifest_urls() {
        assert_eq!(
            manifest_url(None, "zed", "macos", "aarch64"),
            "https://github.com/Evhalon/asteriden-releases/releases/latest/download/zed-macos-aarch64.json"
        );
        assert_eq!(
            manifest_url(Some(&Version::new(1, 36, 2)), "zed", "macos", "x86_64"),
            "https://github.com/Evhalon/asteriden-releases/releases/download/v1.36.2/zed-macos-x86_64.json"
        );
    }
}
