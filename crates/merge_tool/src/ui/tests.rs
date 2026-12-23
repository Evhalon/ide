use fs::FakeFs;
use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, point};
use project::{Project, ProjectPath, WorktreeId};
use settings::SettingsStore;
use util::rel_path::rel_path;
use workspace::{Item as _, MultiWorkspace, Workspace};

use super::{merge_view::MergeView, pane::MergePane};
use crate::{
    application::merge_session::{MergeSession, MergeSources},
    domain::chunk::{Decision, Side},
    infrastructure,
};

mod choices;
mod closing;
mod entry_points;
mod next_file;
mod repository;
mod scrolling;

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let settings = SettingsStore::test(cx);
        cx.set_global(settings);
        theme_settings::init(theme::LoadThemes::JustBase, cx);
        editor::init(cx);
        crate::init(cx);
    });
}

/// Opens a merge in the active pane, with the view already drawn.
async fn open_merge<'a>(
    [base, left, right]: [&str; 3],
    cx: &'a mut TestAppContext,
) -> (
    Entity<MergeView>,
    Entity<Workspace>,
    &'a mut VisualTestContext,
) {
    init(cx);
    let sources = MergeSources {
        base: base.into(),
        left: left.into(),
        right: right.into(),
        left_label: "main".into(),
        right_label: "feature".into(),
    };
    let project = Project::test(FakeFs::new(cx.executor()), [], cx).await;
    let (window, cx) =
        cx.add_window_view(|window, cx| MultiWorkspace::test_new(project.clone(), window, cx));
    let workspace = window.read_with(cx, |window, _| window.workspace().clone());
    let view = workspace.update_in(cx, |workspace, window, cx| {
        let session = cx.new(|cx| MergeSession::new(sources, None, None, cx));
        let path = ProjectPath {
            worktree_id: WorktreeId::from_usize(0),
            path: rel_path("src/Book.java").into(),
        };
        let branches = ["main".to_string(), "feature".to_string()];
        let handle = cx.weak_entity();
        let view =
            cx.new(|cx| MergeView::new(session, branches, path, project, handle, window, cx));
        workspace.add_item_to_active_pane(Box::new(view.clone()), None, true, window, cx);
        view
    });
    cx.run_until_parked();
    (view, workspace, cx)
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(selector).expect("the button is on screen");
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

fn result_text(view: &Entity<MergeView>, cx: &VisualTestContext) -> String {
    view.read_with(cx, |view, cx| view.session.read(cx).result_text(cx))
}

fn decision(
    view: &Entity<MergeView>,
    chunk: usize,
    side: Side,
    cx: &VisualTestContext,
) -> Decision {
    view.read_with(cx, |view, cx| view.session.read(cx).decision(chunk, side))
}
