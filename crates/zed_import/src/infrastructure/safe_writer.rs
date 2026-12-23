use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result, bail};

use super::locations::Locations;

/// Writes Asteriden's files: backs up what it changes and refuses to reach into Zed's folders.
pub struct SafeWriter {
    protected: Vec<PathBuf>,
    timestamp: String,
}

impl SafeWriter {
    pub fn new(source: &Locations, timestamp: impl Into<String>) -> Self {
        Self {
            protected: [&source.config, &source.data]
                .into_iter()
                .filter_map(|path| fs::canonicalize(path).ok())
                .collect(),
            timestamp: timestamp.into(),
        }
    }

    pub fn write(&self, path: &Path, content: &[u8]) -> Result<()> {
        let path = self.resolve(path)?;
        let folder = path.parent().context("The file has no folder")?;
        fs::create_dir_all(folder)?;
        let mut file = tempfile::NamedTempFile::new_in(folder)?;
        file.write_all(content)?;
        if path.exists() {
            self.back_up(&path)?;
            file.as_file()
                .set_permissions(fs::metadata(&path)?.permissions())?;
        }
        file.persist(&path)?;
        Ok(())
    }

    /// Real location of `path`: a symlinked dotfile is updated in place, not replaced, and
    /// a link that leads to Zed's own files is an error.
    pub fn resolve(&self, path: &Path) -> Result<PathBuf> {
        let mut existing = path;
        let mut missing = Vec::new();
        while fs::symlink_metadata(existing).is_err() {
            missing.push(existing.file_name().context("Invalid path")?);
            existing = existing.parent().context("Invalid path")?;
        }
        let mut resolved = fs::canonicalize(existing)
            .with_context(|| format!("{} is a broken link", existing.display()))?;
        resolved.extend(missing.into_iter().rev());
        if self.protected.iter().any(|root| resolved.starts_with(root)) {
            bail!("{} is a link to Zed's own files", path.display());
        }
        Ok(resolved)
    }

    fn back_up(&self, path: &Path) -> Result<()> {
        let name = path.file_name().context("Invalid path")?.to_string_lossy();
        for attempt in 0..100 {
            let suffix = if attempt == 0 {
                String::new()
            } else {
                format!("-{attempt}")
            };
            let backup = path.with_file_name(format!("{name}.backup-{}{suffix}", self.timestamp));
            if fs::symlink_metadata(&backup).is_err() {
                fs::copy(path, &backup).context("Could not write the backup")?;
                return Ok(());
            }
        }
        bail!("Too many backups of {name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Locations, SafeWriter) {
        let root = tempfile::tempdir().unwrap();
        let zed = Locations {
            config: root.path().join("zed"),
            data: root.path().join("zed-data"),
        };
        fs::create_dir_all(&zed.config).unwrap();
        let writer = SafeWriter::new(&zed, "20260101-100000");
        (root, zed, writer)
    }

    #[test]
    fn backs_up_every_change() {
        let (root, _, writer) = setup();
        let file = root.path().join("new/settings.json");
        for content in ["one", "two", "three"] {
            writer.write(&file, content.as_bytes()).unwrap();
        }
        let read = |name: &str| fs::read_to_string(file.with_file_name(name)).unwrap();
        assert_eq!(read("settings.json"), "three");
        assert_eq!(read("settings.json.backup-20260101-100000"), "one");
        assert_eq!(read("settings.json.backup-20260101-100000-1"), "two");
    }

    #[cfg(unix)]
    #[test]
    fn never_writes_through_a_link_to_zed() {
        let (root, zed, writer) = setup();
        fs::write(zed.config.join("settings.json"), "zed").unwrap();
        let link = root.path().join("asteriden");
        std::os::unix::fs::symlink(&zed.config, &link).unwrap();
        assert!(writer.write(&link.join("settings.json"), b"x").is_err());
        assert!(writer.write(&link.join("new.json"), b"x").is_err());
        assert_eq!(
            fs::read_to_string(zed.config.join("settings.json")).unwrap(),
            "zed"
        );
        assert_eq!(fs::read_dir(&zed.config).unwrap().count(), 1);
    }
}
