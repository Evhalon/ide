//! The index of the history: a small SQLite database that can be lost.

use std::{fs, path::Path};

use anyhow::{Context as _, Result, ensure};
use sqlez::connection::Connection;

const FILE_NAME: &str = "index.sqlite";

/// Prepared one at a time, because the index needs the table to exist.
const SCHEMA: [&str; 3] = [
    "CREATE TABLE IF NOT EXISTS entries (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        path TEXT NOT NULL,
        kind INTEGER NOT NULL,
        time_ms INTEGER NOT NULL,
        hash TEXT NOT NULL,
        bytes INTEGER NOT NULL,
        windows_line_endings INTEGER NOT NULL,
        name TEXT NOT NULL
    )",
    "CREATE INDEX IF NOT EXISTS entries_by_path ON entries (path, id)",
    "CREATE TABLE IF NOT EXISTS cleanups (time_ms INTEGER NOT NULL)",
];

/// Opens the index. A damaged one is thrown away: the history starts again.
pub fn open(directory: &Path) -> Result<Connection> {
    create_private_dir(directory)?;
    match try_open(directory) {
        Ok(connection) => Ok(connection),
        Err(error) => {
            log::error!("the local history is damaged and starts again: {error:#}");
            for suffix in ["", "-journal", "-wal", "-shm"] {
                let path = directory.join(format!("{FILE_NAME}{suffix}"));
                if path.exists() {
                    fs::remove_file(path)?;
                }
            }
            try_open(directory)
        }
    }
}

fn try_open(directory: &Path) -> Result<Connection> {
    let path = directory.join(FILE_NAME);
    create_private_file(&path)?;
    let uri = path.to_str().context("the data folder isn't UTF-8")?;
    let connection = Connection::open_file(uri);
    ensure!(connection.persistent(), "can't open {uri}");
    let check = connection.select_row::<String>("PRAGMA quick_check(1)")?()?;
    ensure!(check.as_deref() == Some("ok"), "failed the integrity check");
    for statement in SCHEMA {
        connection.exec(statement)?()?;
    }
    Ok(connection)
}

pub fn create_private_dir(path: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder
        .create(path)
        .with_context(|| format!("can't create {}", path.display()))
}

/// SQLite would create the file readable by everyone; its journal takes the
/// permissions of the database.
fn create_private_file(path: &Path) -> Result<()> {
    let mut options = fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?;
    Ok(())
}
