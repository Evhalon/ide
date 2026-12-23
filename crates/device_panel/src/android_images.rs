use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemImage {
    /// The `sdkmanager` package name, for example `system-images;android-36;google_apis;arm64-v8a`.
    pub package: String,
    pub label: String,
}

impl SystemImage {
    /// The API level as the SDK writes it, such as `36`, `36.1` or `Baklava` for a preview.
    pub fn api_level(&self) -> &str {
        self.package
            .split(';')
            .nth(1)
            .and_then(|platform| platform.strip_prefix("android-"))
            .unwrap_or_default()
    }
}

/// Lists the phone images in the Android SDK that this computer can run, newest first.
pub fn installed_images() -> Vec<SystemImage> {
    sdk_root()
        .map(|sdk| images_in(&sdk.join("system-images")))
        .unwrap_or_default()
}

pub fn sdk_root() -> Option<PathBuf> {
    ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
        .into_iter()
        .filter_map(|variable| std::env::var_os(variable).map(PathBuf::from))
        .chain(
            [
                "Library/Android/sdk",
                "Android/Sdk",
                "AppData/Local/Android/Sdk",
            ]
            .map(|path| util::paths::home_dir().join(path)),
        )
        .find(|path| path.is_dir())
}

fn images_in(directory: &Path) -> Vec<SystemImage> {
    let mut images = Vec::new();
    for platform in child_names(directory) {
        for tag in child_names(&directory.join(&platform)) {
            for abi in child_names(&directory.join(&platform).join(&tag)) {
                let image_directory = directory.join(&platform).join(&tag).join(&abi);
                // An interrupted download leaves the folder behind without this file.
                if image_directory.join("source.properties").is_file() {
                    images.extend(parse_image(&platform, &tag, &abi));
                }
            }
        }
    }
    images.sort_by(|(left, _), (right, _)| right.cmp(left));
    images.into_iter().map(|(_, image)| image).collect()
}

fn child_names(directory: &Path) -> Vec<String> {
    std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect()
}

type ImageOrder = (Vec<u32>, bool);

fn parse_image(platform: &str, tag: &str, abi: &str) -> Option<(ImageOrder, SystemImage)> {
    let runs_here = match std::env::consts::ARCH {
        "aarch64" => abi == "arm64-v8a",
        _ => matches!(abi, "x86_64" | "x86"),
    };
    let services = match tag {
        "default" => "AOSP",
        _ if tag.starts_with("google_apis_playstore") => "Google Play",
        _ if tag.starts_with("google_apis") => "Google APIs",
        // TV, Wear OS, Automotive and XR images don't boot with a phone profile.
        _ => return None,
    };
    if !runs_here {
        return None;
    }
    let level = platform.strip_prefix("android-")?;
    let version = level
        .split(['.', '-'])
        .map_while(|part| part.parse().ok())
        .collect::<Vec<u32>>();
    let name = match version.first() {
        Some(32) => format!("Android 12L (API {level})"),
        Some(api @ 28..=31) => format!("Android {} (API {level})", api - 19),
        Some(api @ 33..) => format!("Android {} (API {level})", api - 20),
        Some(_) => format!("Android API {level}"),
        None => format!("Android {level} preview"),
    };
    let page_size = tag
        .ends_with("_ps16k")
        .then_some(", 16 KB pages")
        .unwrap_or_default();
    Some((
        (version, services == "Google APIs"),
        SystemImage {
            package: format!("system-images;{platform};{tag};{abi}"),
            label: format!("{name}, {services}{page_size}"),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn labels(platforms: &[(&str, &str)]) -> Vec<String> {
        let sdk = tempfile::tempdir().expect("temporary folder");
        let abi = match std::env::consts::ARCH {
            "aarch64" => "arm64-v8a",
            _ => "x86_64",
        };
        for (platform, tag) in platforms {
            let image = sdk.path().join(platform).join(tag).join(abi);
            std::fs::create_dir_all(&image).expect("image folder");
            std::fs::write(image.join("source.properties"), "").expect("image properties");
        }
        images_in(sdk.path())
            .into_iter()
            .map(|image| image.label)
            .collect()
    }

    #[test]
    fn lists_phone_images_newest_first() {
        assert_eq!(
            labels(&[
                ("android-31", "google_apis"),
                ("android-36", "google_apis_playstore"),
                ("android-36", "google_apis"),
                ("android-36", "android-tv"),
                ("android-36.1", "google_apis_playstore_ps16k"),
            ]),
            [
                "Android 16 (API 36.1), Google Play, 16 KB pages",
                "Android 16 (API 36), Google APIs",
                "Android 16 (API 36), Google Play",
                "Android 12 (API 31), Google APIs",
            ]
        );
    }
}
