use std::path::{Path, PathBuf};

/// Folders of an installation. Both editors use the same layout inside them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Locations {
    pub config: PathBuf,
    pub data: PathBuf,
}

impl Locations {
    pub fn asteriden() -> Self {
        Self {
            config: paths::config_dir().clone(),
            data: paths::data_dir().clone(),
        }
    }

    pub fn zed() -> Self {
        Self::zed_in(paths::home_dir(), |name| {
            std::env::var_os(name).map(PathBuf::from)
        })
    }

    fn zed_in(home: &Path, env: impl Fn(&str) -> Option<PathBuf>) -> Self {
        if cfg!(target_os = "windows") {
            let app_data = home.join("AppData");
            Self {
                config: env("APPDATA")
                    .unwrap_or_else(|| app_data.join("Roaming"))
                    .join("Zed"),
                data: env("LOCALAPPDATA")
                    .unwrap_or_else(|| app_data.join("Local"))
                    .join("Zed"),
            }
        } else if cfg!(target_os = "macos") {
            Self {
                config: home.join(".config/zed"),
                data: home.join("Library/Application Support/Zed"),
            }
        } else {
            Self {
                config: env("XDG_CONFIG_HOME")
                    .unwrap_or_else(|| home.join(".config"))
                    .join("zed"),
                data: env("XDG_DATA_HOME")
                    .unwrap_or_else(|| home.join(".local/share"))
                    .join("zed"),
            }
        }
    }

    pub fn exists(&self) -> bool {
        self.config.is_dir() || self.data.is_dir()
    }

    pub fn installed_extensions(&self) -> PathBuf {
        self.data.join("extensions/installed")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn zed_folders_on_macos() {
        let zed = Locations::zed_in(Path::new("/home/me"), |_| None);
        assert_eq!(zed.config, Path::new("/home/me/.config/zed"));
        assert_eq!(
            zed.data,
            Path::new("/home/me/Library/Application Support/Zed")
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn zed_folders_follow_xdg() {
        let zed = Locations::zed_in(Path::new("/home/me"), |name| {
            (name == "XDG_DATA_HOME").then(|| PathBuf::from("/data"))
        });
        assert_eq!(zed.config, Path::new("/home/me/.config/zed"));
        assert_eq!(zed.data, Path::new("/data/zed"));
    }
}
