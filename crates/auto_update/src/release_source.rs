use anyhow::{Context as _, Result};
use http_client::{HttpClient, http};
use semver::Version;
use smol::io::AsyncReadExt as _;

use crate::ReleaseAsset;

/// The public repository that carries the app and its updates.
const RELEASES_URL: &str = "https://bitbucket.org/igsolutions/asteriden-releases";

/// Every asset and platform has a manifest for the latest release and one per version, both written by
/// `script/ci/publish-release`.
fn manifest_url(version: Option<&Version>, asset: &str, os: &str, arch: &str) -> String {
    let suffix = version
        .map(|version| format!("-{}", number(version)))
        .unwrap_or_default();
    format!("{RELEASES_URL}/downloads/{asset}-{os}-{arch}{suffix}.json")
}

pub(crate) fn notes_url(version: &Version) -> String {
    format!("{RELEASES_URL}/src/main/releases/{}.md", number(version))
}

fn number(version: &Version) -> String {
    format!("{}.{}.{}", version.major, version.minor, version.patch)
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
            "https://bitbucket.org/igsolutions/asteriden-releases/downloads/zed-macos-aarch64.json"
        );
        assert_eq!(
            manifest_url(Some(&Version::new(1, 36, 2)), "zed", "macos", "x86_64"),
            "https://bitbucket.org/igsolutions/asteriden-releases/downloads/zed-macos-x86_64-1.36.2.json"
        );
        assert_eq!(
            notes_url(&Version::new(1, 36, 2)),
            "https://bitbucket.org/igsolutions/asteriden-releases/src/main/releases/1.36.2.md"
        );
    }
}
