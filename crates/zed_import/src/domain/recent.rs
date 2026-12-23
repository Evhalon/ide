use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SshTarget {
    pub host: String,
    pub port: Option<u16>,
    pub user: Option<String>,
}

/// A recent project as Zed stores it: paths and order keep the serialized form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentProject {
    pub paths: String,
    pub order: String,
    pub remote: Option<SshTarget>,
    pub timestamp: String,
}

/// Release channels keep separate histories: the most recent entry of each project wins.
pub fn dedupe_recent(mut projects: Vec<RecentProject>) -> Vec<RecentProject> {
    projects.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    let mut seen = HashSet::new();
    projects.retain(|project| seen.insert((project.paths.clone(), project.remote.clone())));
    projects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_latest_entry() {
        let project = |paths: &str, timestamp: &str| RecentProject {
            paths: paths.into(),
            order: "0".into(),
            remote: None,
            timestamp: timestamp.into(),
        };
        let old = project("/a", "2026-01-01 10:00:00");
        let new = project("/a", "2026-02-01 10:00:00");
        let other = project("/b", "2026-01-15 10:00:00");
        assert_eq!(
            dedupe_recent(vec![old, new.clone(), other.clone()]),
            vec![new, other]
        );
    }
}
