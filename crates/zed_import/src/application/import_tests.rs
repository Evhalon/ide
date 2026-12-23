use std::fs;

use pretty_assertions::assert_eq;

use super::import::{detect, import_files};
use crate::{
    domain::{kind::ImportKind, recent::SshTarget},
    infrastructure::{
        locations::Locations,
        test_fixture::{Fixture, snapshot, write},
    },
};

const TIMESTAMP: &str = "20260101-100000";

#[test]
fn detects_what_zed_has() {
    let fixture = Fixture::new();
    let plan = detect(&fixture.zed, &fixture.asteriden);
    let labels: Vec<String> = plan
        .items
        .iter()
        .map(|item| item.kind.label(item.found))
        .collect();
    assert_eq!(
        labels,
        [
            "Settings",
            "Keymap",
            "Tasks",
            "Agent instructions",
            "1 snippet file",
            "1 theme",
            "1 extension",
            "2 recent projects",
        ]
    );
    assert!(!fixture.asteriden.config.exists());
}

#[test]
fn missing_zed_is_not_found() {
    let fixture = Fixture::new();
    let missing = Locations {
        config: fixture.root.path().join("none"),
        data: fixture.root.path().join("none"),
    };
    assert!(!detect(&missing, &fixture.asteriden).zed_found);
}

#[test]
fn imports_without_touching_zed_and_only_once() {
    let fixture = Fixture::new();
    let zed_before = snapshot(&fixture.root.path().join("zed"));

    let first = import_files(&fixture.zed, &fixture.asteriden, TIMESTAMP);
    assert_eq!(first.project_errors, Vec::<String>::new());
    for outcome in &first.report.outcomes {
        assert_eq!((outcome.imported, outcome.kept), (1, 0), "{outcome:?}");
        assert_eq!(outcome.errors, Vec::<String>::new());
    }
    assert_eq!(first.report.outcomes.len(), 7);
    assert_eq!(first.report.secrets_left_out(), 1);

    let settings = fs::read_to_string(fixture.asteriden.config.join("settings.json")).unwrap();
    assert!(settings.contains("// mine"));
    assert!(!settings.contains("telemetry") && !settings.contains("top-secret"));
    let dart = fixture.asteriden.installed_extensions().join("dart");
    assert!(dart.join("grammars/dart.wasm").is_file());

    let asteriden_before = snapshot(&fixture.root.path().join("asteriden"));
    let second = import_files(&fixture.zed, &fixture.asteriden, TIMESTAMP);
    assert!(second.report.outcomes.iter().all(|o| o.imported == 0));
    assert_eq!(
        snapshot(&fixture.root.path().join("asteriden")),
        asteriden_before
    );
    assert_eq!(snapshot(&fixture.root.path().join("zed")), zed_before);
}

#[test]
fn reads_existing_and_remote_projects() {
    let fixture = Fixture::new();
    let projects = import_files(&fixture.zed, &fixture.asteriden, TIMESTAMP).projects;
    assert_eq!(projects.len(), 2);
    assert!(projects[0].paths.ends_with("project") && projects[0].remote.is_none());
    assert_eq!(
        projects[1].remote,
        Some(SshTarget {
            host: "example.com".into(),
            port: Some(2222),
            user: Some("me".into()),
        })
    );
}

#[test]
fn keeps_user_choices_and_backs_them_up() {
    let fixture = Fixture::new();
    let settings = fixture.asteriden.config.join("settings.json");
    let theme = fixture.asteriden.config.join("themes/mine.json");
    write(&settings, "{\"tab_size\": 8}");
    write(&theme, "{\"name\": \"Ours\"}");

    let report = import_files(&fixture.zed, &fixture.asteriden, TIMESTAMP).report;
    assert_eq!(report.imported(ImportKind::Settings), 1);
    assert_eq!(report.imported(ImportKind::Themes), 0);

    let read = |path| fs::read_to_string(path).unwrap();
    let merged = read(settings.clone());
    assert!(merged.contains("\"tab_size\": 8") && merged.contains("context_servers"));
    assert_eq!(read(theme), "{\"name\": \"Ours\"}");
    let backup = settings.with_file_name(format!("settings.json.backup-{TIMESTAMP}"));
    assert_eq!(read(backup), "{\"tab_size\": 8}");
}
