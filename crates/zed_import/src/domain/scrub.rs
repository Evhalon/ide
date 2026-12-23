use serde_json::{Map, Value};

const ZED_ONLY_KEYS: &[&str] = &["server_url", "telemetry"];

/// Settings can be repeated per platform and per release channel.
const OVERRIDE_KEYS: &[&str] = &[
    "macos", "linux", "windows", "dev", "nightly", "preview", "stable",
];

const SECRET_SUFFIXES: &[&str] = &[
    "token",
    "secret",
    "password",
    "passphrase",
    "api_key",
    "apikey",
    "access_key",
    "private_key",
    "authorization",
    "credentials",
];

/// Suffixes that are ambiguous in general, but not among environment variables or headers.
const ENVIRONMENT_SECRET_SUFFIXES: &[&str] = &["_key", "_pat", "_auth", "cookie", "_pass"];

/// Drops what only makes sense with a Zed account or with Zed's own servers.
pub fn remove_zed_services(settings: &mut Value) {
    let Value::Object(settings) = settings else {
        return;
    };
    settings.retain(|key, _| !ZED_ONLY_KEYS.contains(&key.as_str()));
    remove_nested(settings, "language_models", |key, _| key == "zed.dev");
    remove_nested(settings, "edit_predictions", |key, value| {
        key == "provider" && value == "zed"
    });
    remove_nested(settings, "features", |key, value| {
        key == "edit_prediction_provider" && value == "zed"
    });
    for key in ["agent", "assistant"] {
        if let Some(agent) = settings.get_mut(key) {
            remove_zed_models(agent);
        }
    }
    for key in OVERRIDE_KEYS {
        if let Some(overrides) = settings.get_mut(*key) {
            remove_zed_services(overrides);
        }
    }
    if let Some(Value::Object(profiles)) = settings.get_mut("profiles") {
        for profile in profiles.values_mut() {
            remove_zed_services(profile);
            if let Some(nested) = profile.get_mut("settings") {
                remove_zed_services(nested);
            }
        }
    }
}

fn remove_nested(
    settings: &mut Map<String, Value>,
    section: &str,
    should_remove: impl Fn(&str, &Value) -> bool,
) {
    if let Some(Value::Object(object)) = settings.get_mut(section) {
        let count = object.len();
        object.retain(|key, value| !should_remove(key, value));
        if object.is_empty() && count > 0 {
            settings.remove(section);
        }
    }
}

fn remove_zed_models(value: &mut Value) {
    let is_zed_model = |value: &Value| value.get("provider").is_some_and(|name| name == "zed.dev");
    match value {
        Value::Object(object) => {
            object.retain(|_, value| !is_zed_model(value));
            object.values_mut().for_each(remove_zed_models);
        }
        Value::Array(array) => {
            array.retain(|value| !is_zed_model(value));
            array.iter_mut().for_each(remove_zed_models);
        }
        _ => {}
    }
}

/// Removes passwords and tokens written in clear text and returns how many there were.
pub fn remove_secrets(value: &mut Value) -> usize {
    remove_secrets_in(value, false)
}

fn remove_secrets_in(value: &mut Value, in_environment: bool) -> usize {
    match value {
        Value::Object(object) => {
            let count = object.len();
            object.retain(|key, value| !is_secret(key, value, in_environment));
            let removed = count - object.len();
            let nested = object.iter_mut().map(|(key, value)| {
                remove_secrets_in(value, matches!(key.as_str(), "env" | "headers"))
            });
            removed + nested.sum::<usize>()
        }
        Value::Array(array) => array
            .iter_mut()
            .map(|value| remove_secrets_in(value, false))
            .sum(),
        _ => 0,
    }
}

fn is_secret(key: &str, value: &Value, in_environment: bool) -> bool {
    let Some(text) = value.as_str() else {
        return false;
    };
    let key = key.to_lowercase().replace('-', "_");
    let has_suffix = |suffixes: &[&str]| suffixes.iter().any(|suffix| key.ends_with(suffix));
    has_suffix(SECRET_SUFFIXES)
        || (in_environment && has_suffix(ENVIRONMENT_SECRET_SUFFIXES))
        || (key == "proxy" && text.contains('@'))
}

#[cfg(test)]
#[path = "scrub_tests.rs"]
mod tests;
