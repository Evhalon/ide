//! Contains helper functions for constructing URLs to various Zed-related pages.
//!
//! These URLs will adapt to the configured server URL in order to construct
//! links appropriate for the environment (e.g., by linking to a local copy of
//! zed.dev in development).

use gpui::App;
use http_client::{HttpClientWithUrl, Url};
use settings::Settings;

use crate::ClientSettings;

/// Routes requests to the Zed API, which is separate from Cloud.
pub trait ApiUrlExt {
    fn build_api_url(&self, path: &str, query: &[(&str, &str)]) -> anyhow::Result<Url>;
}

impl ApiUrlExt for HttpClientWithUrl {
    fn build_api_url(&self, path: &str, query: &[(&str, &str)]) -> anyhow::Result<Url> {
        let base = self.base_url();
        let base = match base.as_str() {
            "https://zed.dev" => "https://api.zed.dev",
            "https://staging.zed.dev" => "https://api-staging.zed.dev",
            "http://localhost:3000" => "http://localhost:8080",
            server => server,
        };
        Ok(Url::parse_with_params(&format!("{base}{path}"), query)?)
    }
}

fn server_url(cx: &App) -> &str {
    &ClientSettings::get_global(cx).server_url
}

/// Returns the URL to the account page on zed.dev.
pub fn account_url(cx: &App) -> String {
    format!("{server_url}/account", server_url = server_url(cx))
}

/// Returns the URL to the start trial page on zed.dev.
pub fn start_trial_url(cx: &App) -> String {
    format!(
        "{server_url}/account/start-trial",
        server_url = server_url(cx)
    )
}

/// Returns the URL to the upgrade page on zed.dev.
pub fn upgrade_to_zed_pro_url(cx: &App) -> String {
    format!("{server_url}/account/upgrade", server_url = server_url(cx))
}

/// Returns the URL to the edit prediction documentation.
pub fn edit_prediction_docs(cx: &App) -> String {
    release_channel::docs_url("ai/edit-prediction", cx)
}

/// Returns the URL to the Agent sandboxing documentation.
///
/// Pass `section` to deep-link to a specific section anchor on the page (for
/// example, `Some("installing-bubblewrap")`); pass `None` to link to the top of
/// the page.
///
/// Unlike the account links above, this goes through [`release_channel::docs_url`]
/// rather than the configured `server_url`, which doesn't serve the docs.
pub fn sandboxing_docs(section: Option<&str>, cx: &App) -> String {
    let base = release_channel::docs_url("ai/sandboxing", cx);
    match section {
        Some(section) => format!("{base}#{section}"),
        None => base,
    }
}
pub fn llm_provider_docs(cx: &App) -> String {
    release_channel::docs_url("ai/llm-providers", cx)
}

/// Returns the URL to the documentation of the external agents listed in the ACP registry.
pub fn acp_registry_docs(cx: &App) -> String {
    release_channel::docs_url("ai/external-agents", cx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn api_urls_route_known_sites_and_keep_explicit_server_paths() -> anyhow::Result<()> {
        for (site, api) in [
            ("https://zed.dev", "https://api.zed.dev"),
            ("https://staging.zed.dev", "https://api-staging.zed.dev"),
            ("http://localhost:3000", "http://localhost:8080"),
            ("https://example.org/api", "https://example.org/api"),
        ] {
            let client =
                HttpClientWithUrl::new(Arc::new(http_client::BlockedHttpClient), site, None);
            assert_eq!(
                client
                    .build_api_url("/extensions", &[("q", "C++")])?
                    .as_str(),
                format!("{api}/extensions?q=C%2B%2B")
            );
        }
        Ok(())
    }
}
