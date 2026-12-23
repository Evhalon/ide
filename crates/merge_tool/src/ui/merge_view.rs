use editor::{Editor, EditorEvent};
use gpui::{
    Context, Entity, EventEmitter, FocusHandle, Focusable, SharedString, Subscription, WeakEntity,
    Window,
};
use project::{Project, ProjectPath};
use ui::prelude::*;
use workspace::Workspace;

use super::{
    chunk_tone::ChunkTone,
    highlights::highlight_chunks,
    pane::{ChunkRows, MergePane},
    pane_editor::{build_editor, pane_label},
};
use crate::{application::merge_session::MergeSession, domain::chunk::Side};

pub enum MergeViewEvent {
    Changed,
    Close,
}

pub struct MergeView {
    pub(super) session: Entity<MergeSession>,
    pub(super) project: Entity<Project>,
    pub(super) workspace: WeakEntity<Workspace>,
    pub(super) path: ProjectPath,
    /// One editor per pane, in the order of `MergePane::ALL`.
    pub(super) editors: [Entity<Editor>; 3],
    pub(super) labels: [SharedString; 3],
    /// Where each pane was last put by the synchronised scroll.
    pub(super) synced_scroll: [f64; 3],
    pub(super) scroll_leader: MergePane,
    pub(super) current_chunk: Option<usize>,
    pub(super) result_edited: bool,
    pub(super) applying: bool,
    pub(super) applied: bool,
    _subscriptions: Vec<Subscription>,
}

impl MergeView {
    pub fn new(
        session: Entity<MergeSession>,
        branches: [String; 2],
        path: ProjectPath,
        project: Entity<Project>,
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = session.read(cx);
        let (left, right) = (state.left.clone(), state.right.clone());
        let result = state.result.clone();
        let editors = [
            build_editor(left, MergePane::Left, window, cx),
            build_editor(result, MergePane::Result, window, cx),
            build_editor(right, MergePane::Right, window, cx),
        ];
        let mut subscriptions = vec![cx.observe_in(&session, window, |this, _, window, cx| {
            this.refresh(window, cx);
        })];
        for pane in MergePane::ALL {
            subscriptions.push(cx.subscribe_in(
                &editors[pane.index()],
                window,
                move |this, _, event, window, cx| this.on_editor_event(pane, event, window, cx),
            ));
        }
        let [left_branch, right_branch] = branches;
        let mut this = Self {
            session,
            project,
            workspace,
            path,
            editors,
            labels: [
                pane_label(left_branch),
                "Result".into(),
                pane_label(right_branch),
            ],
            synced_scroll: [0.; 3],
            scroll_leader: MergePane::Result,
            current_chunk: None,
            result_edited: false,
            applying: false,
            applied: false,
            _subscriptions: subscriptions,
        };
        this.refresh(window, cx);
        this.go_to_chunk(true, window, cx);
        this
    }

    fn on_editor_event(
        &mut self,
        pane: MergePane,
        event: &EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            EditorEvent::ScrollPositionChanged { .. } => self.follow_scroll(pane, window, cx),
            EditorEvent::BufferEdited if pane == MergePane::Result => {
                self.result_edited = true;
                self.refresh(window, cx);
            }
            _ => {}
        }
    }

    pub(super) fn chunk_rows(&self, cx: &App) -> Vec<ChunkRows> {
        let session = self.session.read(cx);
        let chunks = session.chunks().iter().enumerate();
        chunks
            .map(|(index, chunk)| ChunkRows::new(chunk, session.result_rows(index, cx)))
            .collect()
    }

    /// Brings colours, scroll and tab in line with the session.
    pub(super) fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.chunk_rows(cx);
        for pane in MergePane::ALL {
            let session = self.session.read(cx);
            let tones = rows.iter().enumerate().filter_map(|(index, rows)| {
                let tone = match pane {
                    MergePane::Left => ChunkTone::of_side(session, index, Side::Left)?,
                    MergePane::Result => ChunkTone::of_result(session, index),
                    MergePane::Right => ChunkTone::of_side(session, index, Side::Right)?,
                };
                Some((rows.in_pane(pane).clone(), tone))
            });
            let tones = tones.collect::<Vec<_>>();
            self.editors[pane.index()].update(cx, |editor, cx| highlight_chunks(editor, tones, cx));
        }
        self.align_panes(window, cx);
        cx.emit(MergeViewEvent::Changed);
        cx.notify();
    }
}

impl EventEmitter<MergeViewEvent> for MergeView {}

impl Focusable for MergeView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editors[MergePane::Result.index()].focus_handle(cx)
    }
}
