use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use anyhow::{Context as _, Result, bail};
use sqlez::connection::Connection;

use super::locations::Locations;

const CHANNELS: &[&str] = &["stable", "preview", "nightly", "dev"];
const DATABASE: &str = "db.sqlite";
const COPY_ATTEMPTS: usize = 3;

/// A private copy of one of Zed's databases: the original is never opened with SQLite,
/// which would lock it and could write to it.
pub struct DatabaseCopy {
    pub connection: Connection,
    _folder: tempfile::TempDir,
}

pub fn databases(source: &Locations) -> Vec<PathBuf> {
    CHANNELS
        .iter()
        .map(|channel| source.data.join(format!("db/0-{channel}")).join(DATABASE))
        .filter(|path| path.is_file())
        .collect()
}

impl DatabaseCopy {
    pub fn new(database: &Path) -> Result<Self> {
        let folder = tempfile::tempdir()?;
        let copy = folder.path().join(DATABASE);
        copy_consistently(database, &copy)?;
        let connection = Connection::open_file(&copy.to_string_lossy());
        Ok(Self {
            connection,
            _folder: folder,
        })
    }

    pub fn columns(&self, table: &str) -> Result<Vec<String>> {
        self.connection
            .select::<String>(&format!("SELECT name FROM pragma_table_info('{table}')"))?()
    }
}

/// Zed may be running: repeats the copy if a file changed in the meantime.
fn copy_consistently(database: &Path, copy: &Path) -> Result<()> {
    for _ in 0..COPY_ATTEMPTS {
        let before = fingerprint(database);
        for suffix in ["", "-wal", "-shm"] {
            let from = with_suffix(database, suffix);
            let to = with_suffix(copy, suffix);
            if from.is_file() {
                fs::copy(&from, &to).context("Could not copy Zed's database")?;
            } else if to.exists() {
                fs::remove_file(&to)?;
            }
        }
        if before == fingerprint(database) {
            return Ok(());
        }
    }
    bail!("Zed is writing to its database, close it and import again")
}

fn fingerprint(database: &Path) -> Vec<Option<(u64, Option<SystemTime>)>> {
    ["", "-wal"]
        .iter()
        .map(|suffix| {
            let metadata = fs::metadata(with_suffix(database, suffix)).ok()?;
            Some((metadata.len(), metadata.modified().ok()))
        })
        .collect()
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut path = path.as_os_str().to_owned();
    path.push(suffix);
    path.into()
}
