use git::repository::Branch;
use gpui::{TestAppContext, VisualContext as _};
use language::Point;
use project::{FakeFs, Project};
use settings::SettingsStore;
use workspace::MultiWorkspace;
use zed_actions::git_tools::CreateGist;

use super::{branch_actions::selectable_branches, commit_rows::selected_rows, share::shared_text};

#[test]
fn offers_other_branches_with_local_ones_first() {
    let branch = |name: &'static str, is_head| Branch {
        is_head,
        ref_name: name.into(),
        upstream: None,
        most_recent_commit: None,
    };
    let branches = selectable_branches(vec![
        branch("refs/remotes/origin/HEAD", false),
        branch("refs/remotes/origin/main", false),
        branch("refs/heads/main", true),
        branch("refs/heads/feature", false),
    ]);
    let names: Vec<_> = branches.iter().map(Branch::name).collect();
    assert_eq!(names, ["feature", "origin/main"]);
}

#[gpui::test]
async fn uses_the_selection_and_never_uploads_without_asking(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let settings = SettingsStore::test(cx);
        cx.set_global(settings);
        theme_settings::init(theme::LoadThemes::JustBase, cx);
        editor::init(cx);
        crate::init(cx);
    });
    let project = Project::test(FakeFs::new(cx.executor()), [], cx).await;
    let (window, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project.clone(), window, cx));
    let workspace = window.read_with(cx, |window, _| window.workspace().clone());
    workspace.update_in(cx, |_, window, cx| {
        window.dispatch_action(Box::new(CreateGist), cx);
    });
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt(), "there is no file to share");

    let editor = cx.new_window_entity(|window, cx| {
        let mut editor = editor::Editor::multi_line(window, cx);
        editor.set_text("one\ntwo\nthree\n", window, cx);
        editor
    });
    editor.update_in(cx, |editor, window, cx| {
        editor.change_selections(Default::default(), window, cx, |selections| {
            selections.select_ranges([Point::new(1, 0)..Point::new(2, 0)]);
        });
    });
    cx.update(|_, cx| {
        let (name, text) = shared_text(&editor, cx).expect("has text");
        assert_eq!((name.as_str(), text.as_str()), ("snippet.txt", "two\n"));
        let (_, rows) = selected_rows(&editor, cx).expect("has rows");
        assert_eq!(rows, 1..2);
    });
}
