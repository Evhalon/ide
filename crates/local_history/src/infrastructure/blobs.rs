//! Compressed contents, each in a file named after its hash.

use std::{collections::HashSet, fs, io::Write as _, path::PathBuf};

use anyhow::{Context as _, Result, ensure};
use sha2::{Digest as _, Sha256};

use super::database::create_private_dir;

const COMPRESSION_LEVEL: i32 = 3;

pub struct BlobDirectory {
    root: PathBuf,
}

impl BlobDirectory {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn hash(text: &str) -> String {
        format!("{:x}", Sha256::digest(text.as_bytes()))
    }

    fn path(&self, hash: &str) -> Result<PathBuf> {
        let prefix = hash.get(..2).context("not the hash of a content")?;
        Ok(self.root.join(prefix).join(hash))
    }

    /// Returns the size on disk and whether the content is new.
    pub fn write(&self, hash: &str, text: &str) -> Result<(u64, bool)> {
        let path = self.path(hash)?;
        if let Ok(metadata) = fs::metadata(&path) {
            return Ok((metadata.len(), false));
        }
        let directory = path.parent().context("a blob has no folder")?;
        create_private_dir(directory)?;
        let compressed = zstd::encode_all(text.as_bytes(), COMPRESSION_LEVEL)?;
        // Temporary files are readable only by the user, and the rename keeps
        // a crash from leaving half a content behind.
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        file.write_all(&compressed)?;
        file.persist(&path)?;
        Ok((compressed.len() as u64, true))
    }

    pub fn read(&self, hash: &str) -> Result<String> {
        let compressed = fs::read(self.path(hash)?)
            .context("The content of this version is no longer available")?;
        let bytes = zstd::decode_all(compressed.as_slice())?;
        let text = String::from_utf8(bytes)?;
        ensure!(
            Self::hash(&text) == hash,
            "The content of this version is damaged"
        );
        Ok(text)
    }

    /// Deletes every file that isn't one of the contents in use.
    pub fn retain(&self, hashes: &HashSet<String>) -> Result<()> {
        if !self.root.exists() {
            return Ok(());
        }
        for directory in fs::read_dir(&self.root)? {
            let directory = directory?;
            if !directory.file_type()?.is_dir() {
                continue;
            }
            for file in fs::read_dir(directory.path())? {
                let file = file?;
                if !hashes.contains(file.file_name().to_string_lossy().as_ref()) {
                    fs::remove_file(file.path())?;
                }
            }
        }
        Ok(())
    }
}
