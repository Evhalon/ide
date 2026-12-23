use std::{path::Path, process::Command};

use fs::RealFs;
use serde_json::json;
use util::test::TempTree;

use super::*;

#[allow(clippy::disallowed_methods)]
fn git(directory: &Path, arguments: &[&str]) -> bool {
    let identity = ["-c", "user.name=test", "-c", "user.email=test@example.com"];
    Command::new("git")
        .current_dir(directory)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .args(identity)
        .args(arguments)
        .output()
        .expect("git runs")
        .status
        .success()
}

/// A real repository where merging `feature` into `main` stopped on a conflict in each of `files`.
pub fn conflicted_repository(files: &[&str]) -> TempTree {
    let root = TempTree::new(json!({}));
    let directory = root.path();
    let commit = |text: &str| {
        for file in files {
            std::fs::write(directory.join(file), text).expect("writes the file");
        }
        assert!(git(directory, &["add", "-A"]));
        assert!(git(directory, &["commit", "-m", "change"]));
    };
    assert!(git(directory, &["init", "-b", "main"]));
    commit("a\nb\nc\n");
    assert!(git(directory, &["checkout", "-b", "feature"]));
    commit("a\nright\nc\n");
    assert!(git(directory, &["checkout", "main"]));
    commit("a\nleft\nc\n");
    assert!(
        !git(directory, &["merge", "feature"]),
        "expected a conflict"
    );
    root
}

pub async fn open_project<'a>(
    root: &TempTree,
    cx: &'a mut TestAppContext,
) -> (Entity<Workspace>, &'a mut VisualTestContext) {
    cx.executor().allow_parking();
    init(cx);
    let fs = RealFs::new(None, cx.executor());
    let project = Project::test(fs, [root.path()], cx).await;
    let scan = project.update(cx, |project, cx| project.git_scans_complete(cx));
    scan.await;
    let (window, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
    let workspace = window.read_with(cx, |window, _| window.workspace().clone());
    (workspace, cx)
}

pub async fn wait_for_merge(
    workspace: &Entity<Workspace>,
    cx: &mut VisualTestContext,
) -> Entity<MergeView> {
    let merge = |workspace: &Workspace, cx: &gpui::App| workspace.active_item_as::<MergeView>(cx);
    cx.condition(workspace, move |workspace, cx| {
        merge(workspace, cx).is_some()
    })
    .await;
    cx.run_until_parked();
    workspace
        .read_with(cx, merge)
        .expect("the merge tool is open")
}

/// Waits until Git reports `expected` conflicted files. Its processes run in real time, which the
/// clock of the test doesn't follow.
pub fn wait_for_conflicts(
    workspace: &Entity<Workspace>,
    expected: usize,
    cx: &mut VisualTestContext,
) {
    let count = |cx: &VisualTestContext| {
        workspace.read_with(cx, |workspace, cx| {
            infrastructure::conflicted_files(workspace.project().read(cx), cx).len()
        })
    };
    for _ in 0..200 {
        cx.run_until_parked();
        if count(cx) == expected {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("expected {expected} conflicted files, found {}", count(cx));
}
