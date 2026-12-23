//! A quick list of the last versions of the project.

use std::{path::Path, sync::Arc};

use fuzzy::{StringMatch, StringMatchCandidate, match_strings};
use gpui::{DismissEvent, Task, WeakEntity};
use picker::{Picker, PickerDelegate};
use ui::{ListItem, prelude::*};
use workspace::Workspace;

use super::{
    history_view::Target, open_history::open_history, recent_entry::recent_entry, when::Clock,
};
use crate::domain::entry::{Entry, EntryKind};

const MAX_MATCHES: usize = 100;

pub struct RecentChanges {
    workspace: WeakEntity<Workspace>,
    entries: Vec<Entry>,
    candidates: Arc<Vec<StringMatchCandidate>>,
    matches: Vec<StringMatch>,
    selected: usize,
    clock: Clock,
}

impl RecentChanges {
    pub fn new(workspace: WeakEntity<Workspace>, entries: Vec<Entry>, roots: &[String]) -> Self {
        let relative_path = |path: &str| {
            let path = Path::new(path);
            let relative = roots.iter().find_map(|root| path.strip_prefix(root).ok());
            relative.unwrap_or(path).to_string_lossy().into_owned()
        };
        let entries = entries
            .into_iter()
            .filter(|entry| entry.kind != EntryKind::Label)
            .collect::<Vec<_>>();
        let candidates = entries
            .iter()
            .enumerate()
            .map(|(id, entry)| StringMatchCandidate::new(id, &relative_path(&entry.path)))
            .collect();
        Self {
            workspace,
            entries,
            candidates: Arc::new(candidates),
            matches: Vec::new(),
            selected: 0,
            clock: Clock::local(),
        }
    }
}

impl PickerDelegate for RecentChanges {
    type ListItem = ListItem;

    fn name() -> &'static str {
        "local history recent changes"
    }

    fn match_count(&self) -> usize {
        self.matches.len()
    }

    fn selected_index(&self) -> usize {
        self.selected
    }

    fn set_selected_index(&mut self, index: usize, _: &mut Window, _: &mut Context<Picker<Self>>) {
        self.selected = index;
    }

    fn placeholder_text(&self, _: &mut Window, _: &mut App) -> Arc<str> {
        "Search the recent changes…".into()
    }

    fn no_matches_text(&self, _: &mut Window, _: &mut App) -> Option<SharedString> {
        Some(if self.entries.is_empty() {
            "No versions yet. They appear here when you save a file.".into()
        } else {
            "No matches".into()
        })
    }

    fn update_matches(
        &mut self,
        query: String,
        window: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> Task<()> {
        let candidates = self.candidates.clone();
        let executor = cx.background_executor().clone();
        cx.spawn_in(window, async move |this, cx| {
            let matches = match_strings(
                candidates,
                &query,
                false,
                true,
                MAX_MATCHES,
                Default::default(),
                executor,
            )
            .await;
            this.update(cx, |this, cx| {
                this.delegate.matches = matches;
                this.delegate.selected = 0;
                cx.notify();
            })
            .ok();
        })
    }

    fn confirm(&mut self, _: bool, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        let entry = self
            .matches
            .get(self.selected)
            .and_then(|found| self.entries.get(found.candidate_id));
        if let Some(entry) = entry {
            let (target, id) = (Target::File(entry.path.clone()), entry.id);
            let workspace = self.workspace.clone();
            window.defer(cx, move |window, cx| {
                workspace
                    .update(cx, |workspace, cx| {
                        open_history(workspace, target, Some(id), window, cx)
                    })
                    .ok();
            });
        }
        cx.emit(DismissEvent);
    }

    fn dismissed(&mut self, _: &mut Window, cx: &mut Context<Picker<Self>>) {
        cx.emit(DismissEvent);
    }

    fn render_match(
        &self,
        index: usize,
        is_selected: bool,
        _: &mut Window,
        _: &mut Context<Picker<Self>>,
    ) -> Option<ListItem> {
        let found = self.matches.get(index)?;
        let entry = self.entries.get(found.candidate_id)?;
        Some(recent_entry(index, is_selected, found, entry, &self.clock))
    }
}
