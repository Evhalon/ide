use std::{collections::BTreeMap, fs, path::Path};

use sqlez::connection::Connection;
use tempfile::TempDir;

use super::locations::Locations;

/// A sample Zed profile and an empty Asteriden one, both in a temporary folder.
pub struct Fixture {
    pub root: TempDir,
    pub zed: Locations,
    pub asteriden: Locations,
}

impl Fixture {
    pub fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let locations = |name: &str| Locations {
            config: root.path().join(name).join("config"),
            data: root.path().join(name).join("data"),
        };
        let fixture = Self {
            zed: locations("zed"),
            asteriden: locations("asteriden"),
            root,
        };
        let config = &fixture.zed.config;
        write(
            &config.join("settings.json"),
            "{\n  // mine\n  \"tab_size\": 3,\n  \"telemetry\": {\"metrics\": false},\n  \"context_servers\": {\"a\": {\"env\": {\"API_TOKEN\": \"top-secret\"}}}\n}",
        );
        write(
            &config.join("keymap.json"),
            "[{\"bindings\": {\"cmd-k\": \"x::Y\"}}]",
        );
        write(
            &config.join("tasks.json"),
            "[{\"label\": \"run\", \"command\": \"ls\"}]",
        );
        write(&config.join("AGENTS.md"), "Use tabs.\n");
        write(&config.join("snippets/rust.json"), "{}");
        write(&config.join("themes/mine.json"), "{\"name\": \"Mine\"}");
        let extensions = fixture.zed.installed_extensions();
        write(&extensions.join("dart/extension.toml"), "id = \"dart\"");
        write(&extensions.join("dart/grammars/dart.wasm"), "wasm");
        write(&extensions.join("broken/readme.txt"), "no manifest");
        fixture.write_database();
        fixture
    }

    fn write_database(&self) {
        let project = self.root.path().join("project");
        fs::create_dir_all(&project).unwrap();
        let folder = self.zed.data.join("db/0-stable");
        fs::create_dir_all(&folder).unwrap();
        let connection = Connection::open_file(&folder.join("db.sqlite").to_string_lossy());
        let project = project.display();
        for statement in [
            "CREATE TABLE remote_connections (id INTEGER PRIMARY KEY, kind TEXT, host TEXT, port INTEGER, user TEXT)".to_string(),
            "CREATE TABLE workspaces (workspace_id INTEGER PRIMARY KEY, paths TEXT, paths_order TEXT, remote_connection_id INTEGER, timestamp TEXT, future_column BLOB)".to_string(),
            "INSERT INTO remote_connections VALUES (1, 'ssh', 'example.com', 2222, 'me'), (2, 'docker', NULL, NULL, 'root')".to_string(),
            format!("INSERT INTO workspaces VALUES
                (1, '{project}', '0', NULL, '2026-01-02 10:00:00', NULL),
                (2, '/this/folder/is/gone', '0', NULL, '2026-01-03 10:00:00', NULL),
                (3, '/srv/app', '0', 1, '2026-01-01 10:00:00', NULL),
                (4, '/srv/app', '0', 2, '2026-01-01 10:00:00', NULL),
                (5, NULL, NULL, NULL, '2026-01-01 10:00:00', NULL)"),
        ] {
            connection.exec(&statement).unwrap()().unwrap();
        }
    }
}

pub fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// Content of every file below `folder`, to compare it before and after.
pub fn snapshot(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                files.insert(path.display().to_string(), fs::read(&path).unwrap());
            }
        }
    }
    files
}
