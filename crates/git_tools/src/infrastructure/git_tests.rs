use std::{path::Path, process::Command};

use fs::RealFs;
use git::repository::RepoPath;
use gpui::{Entity, TestAppContext};
use project::{Project, git_store::Repository};
use serde_json::json;
use settings::SettingsStore;
use util::test::TempTree;

use super::{history, integrate, remotes, reset, tag};
use crate::domain::{
    integration::{Integration, Outcome, Step},
    remote::Remote,
    reset::ResetMode,
};

#[allow(clippy::disallowed_methods)]
fn git(directory: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(directory)
        .args(arguments)
        .output()
        .expect("git runs");
    assert!(output.status.success(), "{arguments:?}: {output:?}");
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn commit(directory: &Path, text: &str, message: &str) {
    std::fs::write(directory.join("a.txt"), text).expect("writes the file");
    git(directory, &["add", "-A"]);
    git(directory, &["commit", "-m", message]);
}

async fn repository(cx: &mut TestAppContext) -> (TempTree, Entity<Project>, Entity<Repository>) {
    cx.executor().allow_parking();
    cx.update(|cx| {
        let settings = SettingsStore::test(cx);
        cx.set_global(settings);
    });
    let root = TempTree::new(json!({}));
    let path = root.path();
    git(path, &["init", "-b", "main"]);
    for (key, value) in [
        ("user.name", "test"),
        ("user.email", "test@example.com"),
        ("commit.gpgsign", "false"),
        ("tag.gpgsign", "false"),
    ] {
        git(path, &["config", key, value]);
    }
    commit(path, "a\nb\nc\n", "first");
    git(path, &["checkout", "-b", "feature"]);
    commit(path, "a\nfeature\nc\n", "on feature");
    git(path, &["checkout", "main"]);
    commit(path, "a\nmain\nc\n", "second");

    let project = Project::test(RealFs::new(None, cx.executor()), [path], cx).await;
    project
        .update(cx, |project, cx| project.git_scans_complete(cx))
        .await;
    let repository = project.read_with(cx, |project, cx| project.active_repository(cx));
    (root, project, repository.expect("one repository"))
}

#[gpui::test]
async fn reads_the_history_of_a_file_and_of_new_lines(cx: &mut TestAppContext) {
    let (_root, _project, repository) = repository(cx).await;
    let path = RepoPath::new("a.txt").expect("valid path");
    let commits = cx.update(|cx| history::file_commits(&repository, &path, 10, cx));
    let commits = commits.await.expect("reads the history");
    let subjects: Vec<_> = commits.iter().map(|commit| &*commit.subject).collect();
    assert_eq!(subjects, ["second", "first"]);
    let old = cx.update(|cx| {
        history::text_at_revision(&repository, commits[1].sha.clone(), "a.txt".into(), cx)
    });
    assert_eq!(old.await.expect("reads the text"), "a\nb\nc\n");

    let edited = "new\na\nmain\nc\n".to_string();
    let lines =
        cx.update(|cx| history::selection_commits(&repository, &path, 1..2, edited.clone(), cx));
    let lines = lines.await.expect("reads the history of a line");
    assert_eq!(lines.len(), 1, "only the first commit wrote this line");
    let new = cx.update(|cx| history::selection_commits(&repository, &path, 0..1, edited, cx));
    let error = new.await.expect_err("the line is new").to_string();
    assert!(error.contains("aren't committed yet"), "{error}");
}

#[gpui::test]
async fn stops_on_conflicts_and_aborts(cx: &mut TestAppContext) {
    let (root, _project, repository) = repository(cx).await;
    for integration in [Integration::Merge, Integration::Rebase] {
        let head = git(root.path(), &["rev-parse", "HEAD"]);
        let step = Step::Start("refs/heads/feature".into());
        let outcome = cx.update(|cx| integrate::integrate(&repository, integration, step, cx));
        assert_eq!(
            outcome.await.expect("runs"),
            Outcome::Conflicts(vec!["a.txt".into()])
        );
        let current = cx.update(|cx| integrate::in_progress(&repository, cx));
        assert_eq!(current.await.expect("checks"), Some(integration));
        let aborted =
            cx.update(|cx| integrate::integrate(&repository, integration, Step::Abort, cx));
        aborted.await.expect("aborts");
        assert_eq!(git(root.path(), &["rev-parse", "HEAD"]), head);
    }
}

#[gpui::test]
async fn plans_and_does_a_hard_reset(cx: &mut TestAppContext) {
    let (root, _project, repository) = repository(cx).await;
    std::fs::write(root.path().join("a.txt"), "edited\n").expect("writes the file");
    let bad = cx.update(|cx| reset::plan(&repository, "--hard".into(), cx));
    bad.await.expect_err("options aren't commits");
    let plan = cx.update(|cx| reset::plan(&repository, "HEAD~1".into(), cx));
    let plan = plan.await.expect("plans the reset");
    assert_eq!(plan.changed_files, ["a.txt"]);
    assert_eq!(plan.commits.len(), 1);
    let done = cx.update(|cx| reset::reset(&repository, plan.sha, ResetMode::Hard, cx));
    done.await.expect("resets");
    assert_eq!(git(root.path(), &["show", "-s", "--format=%s"]), "first");
    assert_eq!(git(root.path(), &["status", "--porcelain"]), "");
}

#[gpui::test]
async fn manages_tags_and_remotes(cx: &mut TestAppContext) {
    let (root, _project, repository) = repository(cx).await;
    for (name, message) in [("v1", ""), ("v2", "Second release")] {
        let created = cx.update(|cx| tag::create(&repository, name.into(), message.into(), cx));
        created.await.expect("creates the tag");
        let again = cx.update(|cx| tag::create(&repository, name.into(), message.into(), cx));
        let error = again.await.expect_err("the tag exists").to_string();
        assert!(error.contains("already exists"), "{error}");
    }
    assert_eq!(git(root.path(), &["cat-file", "-t", "v2"]), "tag");

    let remote = |url: &str| Remote {
        name: "team".into(),
        url: url.into(),
    };
    let added = cx.update(|cx| remotes::add(&repository, remote("https://a.test/x"), cx));
    added.await.expect("adds");
    let changed = cx.update(|cx| remotes::set_url(&repository, remote("https://b.test/x"), cx));
    changed.await.expect("changes the address");
    let list = cx.update(|cx| remotes::list(&repository, cx)).await;
    assert!(list.expect("lists").contains(&remote("https://b.test/x")));
    let removed = cx.update(|cx| remotes::remove(&repository, "team".into(), cx));
    removed.await.expect("removes");
    assert_eq!(git(root.path(), &["remote"]), "");
}
