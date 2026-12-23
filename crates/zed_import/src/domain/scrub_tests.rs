use super::*;
use pretty_assertions::assert_eq;
use serde_json::json;

#[test]
fn drops_zed_account_and_services() {
    let mut settings = json!({
        "server_url": "https://zed.dev",
        "telemetry": {"metrics": true},
        "vim_mode": true,
        "language_models": {"zed.dev": {}, "ollama": {"api_url": "http://localhost"}},
        "edit_predictions": {"provider": "zed"},
        "agent": {
            "default_model": {"provider": "zed.dev", "model": "x"},
            "inline_assistant_model": {"provider": "anthropic", "model": "y"},
            "favorite_models": [{"provider": "zed.dev"}, {"provider": "openai"}]
        },
        "preview": {"telemetry": {}, "tab_size": 3}
    });
    remove_zed_services(&mut settings);
    assert_eq!(
        settings,
        json!({
            "vim_mode": true,
            "language_models": {"ollama": {"api_url": "http://localhost"}},
            "agent": {
                "inline_assistant_model": {"provider": "anthropic", "model": "y"},
                "favorite_models": [{"provider": "openai"}]
            },
            "preview": {"tab_size": 3}
        })
    );
}

#[test]
fn keeps_other_edit_prediction_providers() {
    let mut settings = json!({"edit_predictions": {"provider": "copilot"}});
    let before = settings.clone();
    remove_zed_services(&mut settings);
    assert_eq!(settings, before);
}

#[test]
fn drops_secrets_but_not_lookalikes() {
    let mut settings = json!({
        "context_servers": {"github": {
            "command": "mcp",
            "env": {"GITHUB_TOKEN": "t", "SOME_KEY": "k", "HOME_URL": "u"},
            "headers": {"Authorization": "Bearer t"}
        }},
        "max_tokens": 10,
        "semantic_tokens": "combined",
        "leader_key": "space",
        "proxy": "http://user:pass@host"
    });
    assert_eq!(remove_secrets(&mut settings), 4);
    assert_eq!(
        settings,
        json!({
            "context_servers": {"github": {
                "command": "mcp",
                "env": {"HOME_URL": "u"},
                "headers": {}
            }},
            "max_tokens": 10,
            "semantic_tokens": "combined",
            "leader_key": "space"
        })
    );
}
