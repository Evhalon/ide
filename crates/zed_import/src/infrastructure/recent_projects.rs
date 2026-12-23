use anyhow::{Result, bail};
use util::path_list::{PathList, SerializedPathList};

use super::{
    locations::Locations,
    zed_database::{DatabaseCopy, databases},
};
use crate::domain::recent::{RecentProject, SshTarget, dedupe_recent};

type Row = (
    String,
    Option<String>,
    String,
    Option<String>,
    Option<String>,
    Option<u16>,
    Option<String>,
);

/// Recent projects of every release channel, without the folders that no longer exist.
pub fn read_recent_projects(source: &Locations) -> (Vec<RecentProject>, Vec<String>) {
    let mut projects = Vec::new();
    let mut errors = Vec::new();
    for database in databases(source) {
        match DatabaseCopy::new(&database).and_then(|copy| read(&copy)) {
            Ok(found) => projects.extend(found),
            Err(error) => errors.push(format!("Recent projects: {error:#}")),
        }
    }
    projects.retain(|project| project.remote.is_some() || folders_exist(project));
    (dedupe_recent(projects), errors)
}

/// Selects only the columns needed, so that older and newer schemas work too.
fn read(copy: &DatabaseCopy) -> Result<Vec<RecentProject>> {
    let columns = copy.columns("workspaces")?;
    let has = |name: &str| columns.iter().any(|column| column == name);
    if !has("paths") || !has("timestamp") {
        bail!("this version of Zed is not supported");
    }
    let order = if has("paths_order") {
        "w.paths_order"
    } else {
        "NULL"
    };
    let has_remotes = has("remote_connection_id")
        && ["kind", "host", "port", "user"].iter().all(|name| {
            copy.columns("remote_connections")
                .is_ok_and(|columns| columns.iter().any(|column| column == name))
        });
    let (remote, join) = if has_remotes {
        (
            "CASE WHEN w.remote_connection_id IS NULL THEN NULL ELSE coalesce(r.kind, 'unknown') END, r.host, r.port, r.user",
            "LEFT JOIN remote_connections r ON r.id = w.remote_connection_id",
        )
    } else {
        ("NULL, NULL, NULL, NULL", "")
    };
    let rows = copy.connection.select::<Row>(&format!(
        "SELECT w.paths, {order}, CAST(w.timestamp AS TEXT), {remote}
         FROM workspaces w {join}
         WHERE w.paths IS NOT NULL AND w.paths != '' AND w.timestamp IS NOT NULL"
    ))?()?;
    Ok(rows.into_iter().filter_map(from_row).collect())
}

fn from_row((paths, order, timestamp, kind, host, port, user): Row) -> Option<RecentProject> {
    let remote = match kind.as_deref() {
        None => None,
        Some("ssh") => Some(SshTarget {
            host: host?,
            port,
            user,
        }),
        // WSL distributions and containers depend on the state of the machine.
        Some(_) => return None,
    };
    Some(RecentProject {
        paths,
        order: order.unwrap_or_default(),
        remote,
        timestamp,
    })
}

pub fn path_list(project: &RecentProject) -> PathList {
    PathList::deserialize(&SerializedPathList {
        paths: project.paths.clone(),
        order: project.order.clone(),
    })
}

fn folders_exist(project: &RecentProject) -> bool {
    let paths = path_list(project);
    let paths = paths.paths();
    paths.iter().all(|path| path.exists()) && paths.iter().any(|path| path.is_dir())
}
