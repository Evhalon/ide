use std::{path::Path, process::Command};

use fs::RealFs;
use gpui::{AppContext as _, Entity, TestAppContext};
use project::{Project, ProjectPath};
use serde_json::json;
use settings::SettingsStore;
use util::{rel_path::rel_path, test::TempTree};

use super::{apply, load_sources};
use crate::application::merge_session::MergeSession;
use crate::domain::chunk::Side;

#[allow(clippy::disallowed_methods)]
fn git(directory: &Path, arguments: &[&str]) -> (bool, String) {
    let mut command = Command::new("git");
    command.current_dir(directory).args(arguments);
    for name in ["GIT_CONFIG_GLOBAL", "GIT_CONFIG_SYSTEM"] {
        command.env(name, "/dev/null");
    }
    for role in ["AUTHOR", "COMMITTER"] {
        command.env(format!("GIT_{role}_NAME"), "test");
        command.env(format!("GIT_{role}_EMAIL"), "test@example.com");
    }
    let output = command.output().expect("git runs");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    (output.status.success(), stdout)
}

fn commit(directory: &Path, text: Option<&str>) {
    let file = directory.join("a.txt");
    match text {
        Some(text) => std::fs::write(file, text).expect("writes the file"),
        None => std::fs::remove_file(file).expect("removes the file"),
    }
    assert!(git(directory, &["add", "-A"]).0);
    assert!(git(directory, &["commit", "-m", "change"]).0);
}

/// `main` and `feature` both start from `a b c`; `operation` must stop on a conflict.
async fn conflicted_project(
    main: Option<&str>,
    feature: Option<&str>,
    operation: &[&str],
    cx: &mut TestAppContext,
) -> (TempTree, Entity<Project>, ProjectPath) {
    cx.executor().allow_parking();
    cx.update(|cx| {
        let settings = SettingsStore::test(cx);
        cx.set_global(settings);
    });
    let root = TempTree::new(json!({}));
    assert!(git(root.path(), &["init", "-b", "main"]).0);
    commit(root.path(), Some("a\nb\nc\n"));
    assert!(git(root.path(), &["checkout", "-b", "feature"]).0);
    commit(root.path(), feature);
    assert!(git(root.path(), &["checkout", "main"]).0);
    commit(root.path(), main);
    assert!(!git(root.path(), operation).0, "expected a conflict");

    let project = Project::test(RealFs::new(None, cx.executor()), [root.path()], cx).await;
    project
        .update(cx, |project, cx| project.git_scans_complete(cx))
        .await;
    let worktree_id = project.read_with(cx, |project, cx| {
        let worktree = project.worktrees(cx).next().expect("one worktree");
        worktree.read(cx).id()
    });
    let path = ProjectPath {
        worktree_id,
        path: rel_path("a.txt").into(),
    };
    (root, project, path)
}

#[gpui::test]
async fn merges_and_marks_as_resolved(cx: &mut TestAppContext) {
    let (root, project, path) = conflicted_project(
        Some("a\nmain\nc\n"),
        Some("a\nfeature\nc\n"),
        &["merge", "feature"],
        cx,
    )
    .await;
    let sources = cx
        .update(|cx| load_sources(&project, &path, cx))
        .await
        .expect("loads the conflict");
    assert_eq!(sources.base, "a\nb\nc\n");
    assert_eq!(sources.left, "a\nmain\nc\n");
    assert_eq!(sources.right, "a\nfeature\nc\n");
    assert_eq!(sources.left_label, "main");
    assert_eq!(sources.right_label, "feature");

    let session = cx.new(|cx| MergeSession::new(sources, None, None, cx));
    session.update(cx, |session, cx| {
        session.accept(0, Side::Left, cx);
        session.accept(0, Side::Right, cx);
    });
    let (_, unmerged) = git(root.path(), &["ls-files", "-u"]);
    assert_eq!(unmerged.lines().count(), 3, "nothing written before Apply");

    let buffer = project.update(cx, |project, cx| project.open_buffer(path.clone(), cx));
    let buffer = buffer.await.expect("opens the file");
    cx.update(|cx| apply(&session, &project, &path, cx))
        .await
        .expect("applies the merge");
    let written = std::fs::read_to_string(root.path().join("a.txt")).expect("reads the file");
    assert_eq!(written, "a\nmain\nfeature\nc\n");
    assert_eq!(git(root.path(), &["ls-files", "-u"]).1, "");
    assert_eq!(git(root.path(), &["show", ":a.txt"]).1, written);

    buffer.update(cx, |buffer, cx| {
        assert_eq!(buffer.text(), written);
        buffer.undo(cx);
        assert!(buffer.text().contains("<<<<<<< HEAD"));
    });

    let error = cx.update(|cx| load_sources(&project, &path, cx)).await;
    let error = error.expect_err("no conflict anymore").to_string();
    assert_eq!(error, "a.txt has no conflict to resolve");
}

#[gpui::test]
async fn our_work_stays_on_the_left_while_rebasing(cx: &mut TestAppContext) {
    let (_root, project, path) = conflicted_project(
        Some("a\nmain\nc\n"),
        Some("a\nfeature\nc\n"),
        &["rebase", "main", "feature"],
        cx,
    )
    .await;
    let sources = cx
        .update(|cx| load_sources(&project, &path, cx))
        .await
        .expect("loads the conflict");
    assert_eq!(sources.left, "a\nfeature\nc\n");
    assert_eq!(sources.left_label, "feature");
    assert_eq!(sources.right, "a\nmain\nc\n");
    assert_eq!(sources.right_label, "main");
}

#[gpui::test]
async fn says_who_deleted_the_file(cx: &mut TestAppContext) {
    let (_root, project, path) =
        conflicted_project(Some("a\nmain\nc\n"), None, &["merge", "feature"], cx).await;
    let error = cx.update(|cx| load_sources(&project, &path, cx)).await;
    let error = error.expect_err("one side is missing").to_string();
    assert!(error.starts_with("feature deleted a.txt"), "{error}");
}
