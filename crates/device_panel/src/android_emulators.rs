use std::path::PathBuf;

use anyhow::{Context as _, Result};
use gpui::BackgroundExecutor;

use crate::android_avdmanager::{avdmanager, avdmanager_output};
use crate::android_images::sdk_root;
use crate::android_images::SystemImage;

const PROFILES: [&str; 5] = ["pixel_9", "pixel_8", "pixel_7", "pixel_6", "pixel"];

/// Creates a phone emulator from an installed image and returns its name.
pub async fn create_emulator(
    image: &SystemImage,
    existing_names: &[String],
    executor: &BackgroundExecutor,
) -> Result<String> {
    let sdk = sdk_root().context("the Android SDK isn't installed")?;
    let tool = avdmanager(&sdk).context(
        "avdmanager is missing: install \"Android SDK Command-line Tools\" from the SDK Manager",
    )?;
    let installed = avdmanager_output(&tool, &["list", "device", "-c"], executor).await?;
    let profile = PROFILES
        .into_iter()
        .find(|profile| installed.lines().any(|line| line.trim() == *profile))
        .context("avdmanager doesn't offer any Pixel profile")?;
    let name = unique_name(profile, image.api_level(), existing_names);
    // Naming a device profile is what stops avdmanager from asking about a custom one.
    avdmanager_output(
        &tool,
        &[
            "create",
            "avd",
            "--name",
            &name,
            "--package",
            &image.package,
            "--device",
            profile,
        ],
        executor,
    )
    .await?;

    let config_path = avd_home().join(format!("{name}.avd")).join("config.ini");
    let config = std::fs::read_to_string(&config_path)
        .with_context(|| format!("reading the settings of {name}"))?;
    // avdmanager turns both off, unlike Android Studio: no typing and slow software rendering.
    let config = with_setting(&config, "hw.keyboard", "yes");
    let config = with_setting(&config, "hw.gpu.enabled", "yes");
    std::fs::write(&config_path, config)
        .with_context(|| format!("saving the settings of {name}"))?;
    Ok(name)
}

fn avd_home() -> PathBuf {
    std::env::var_os("ANDROID_AVD_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("ANDROID_USER_HOME")?).join("avd")))
        .unwrap_or_else(|| util::paths::home_dir().join(".android").join("avd"))
}

fn unique_name(profile: &str, api_level: &str, existing_names: &[String]) -> String {
    let base = format!("{}_API_{api_level}", profile.replacen('p', "P", 1));
    let mut name = base.clone();
    let mut suffix = 2;
    while existing_names
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(&name))
    {
        name = format!("{base}_{suffix}");
        suffix += 1;
    }
    name
}

fn with_setting(config: &str, key: &str, value: &str) -> String {
    config
        .lines()
        .filter(|line| line.split('=').next().map(str::trim) != Some(key))
        .map(|line| format!("{line}\n"))
        .chain([format!("{key}={value}\n")])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn names_are_unique_and_settings_are_replaced() {
        let existing = ["pixel_9_api_36".to_string(), "Pixel_9_API_36_2".to_string()];
        assert_eq!(unique_name("pixel_9", "36", &existing), "Pixel_9_API_36_3");
        assert_eq!(
            with_setting("a=1\nhw.keyboard = no\n", "hw.keyboard", "yes"),
            "a=1\nhw.keyboard=yes\n"
        );
    }
}
