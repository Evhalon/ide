use super::*;

impl WorkspaceDb {
    /// Adds a project of another editor to the recent ones, with the time it was last used.
    /// Returns false, changing nothing, when the project is already there.
    pub async fn import_recent_project(
        &self,
        location: SerializedWorkspaceLocation,
        paths: PathList,
        timestamp: String,
    ) -> Result<bool> {
        let paths = paths.serialize();
        let timestamp = parse_timestamp(&timestamp)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string();
        self.write(move |connection| {
            connection.with_savepoint("import_recent_project", || {
                let remote_connection_id = match &location {
                    SerializedWorkspaceLocation::Local => None,
                    SerializedWorkspaceLocation::Remote(options) => {
                        Some(Self::get_or_create_remote_connection_internal(connection, options)?.0)
                    }
                };
                let existing: Option<WorkspaceId> =
                    connection.select_row_bound(sql!(
                        SELECT workspace_id
                        FROM workspaces
                        WHERE paths IS ? AND remote_connection_id IS ?
                        LIMIT 1
                    ))?((paths.paths.clone(), remote_connection_id))?;
                if existing.is_some() {
                    return Ok(false);
                }
                connection.exec_bound(sql!(
                    INSERT INTO workspaces(paths, paths_order, remote_connection_id, timestamp)
                    VALUES (?, ?, ?, ?)
                ))?((
                    paths.paths.clone(),
                    paths.order.clone(),
                    remote_connection_id,
                    timestamp.clone(),
                ))?;
                Ok(true)
            })
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    async fn test_import_recent_project_once() {
        let db = WorkspaceDb::open_test_db("test_import_recent_project_once").await;
        let remote = SerializedWorkspaceLocation::Remote(RemoteConnectionOptions::Ssh(
            SshConnectionOptions {
                host: "example.com".into(),
                ..Default::default()
            },
        ));
        let paths = PathList::new(&["/tmp/project"]);
        for location in [SerializedWorkspaceLocation::Local, remote] {
            for expected in [true, false] {
                let imported = db
                    .import_recent_project(
                        location.clone(),
                        paths.clone(),
                        "2026-01-02 10:00:00".into(),
                    )
                    .await
                    .unwrap();
                assert_eq!(imported, expected);
            }
        }
        let recent = db.recent_workspaces().unwrap();
        assert_eq!(recent.len(), 2);
        for (_, recent_paths, _, _, session_id, _, timestamp) in recent {
            assert_eq!(recent_paths, paths);
            assert_eq!(session_id, None);
            assert_eq!(timestamp, parse_timestamp("2026-01-02 10:00:00"));
        }
    }
}
