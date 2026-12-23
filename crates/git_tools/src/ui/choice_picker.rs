use std::sync::Arc;

use fuzzy::StringMatchCandidate;
use gpui::{App, Context, DismissEvent, Task, Window};
use picker::{Picker, PickerDelegate};
use ui::{ListItem, prelude::*};
use workspace::Workspace;

pub use super::choice::Choice;

const MAX_MATCHES: usize = 500;

type ConfirmHandler = Box<dyn FnOnce(usize, &mut Window, &mut App)>;

/// Two-line rows with a search field. `on_confirm` receives the index in `choices`.
pub struct ChoiceDelegate {
    placeholder: Arc<str>,
    choices: Vec<Choice>,
    matches: Vec<usize>,
    selected: usize,
    on_confirm: Option<ConfirmHandler>,
}

pub fn choose(
    workspace: &mut Workspace,
    placeholder: &str,
    choices: Vec<Choice>,
    window: &mut Window,
    cx: &mut App,
    on_confirm: impl FnOnce(usize, &mut Window, &mut App) + 'static,
) {
    let delegate = ChoiceDelegate {
        placeholder: placeholder.into(),
        matches: (0..choices.len()).collect(),
        choices,
        selected: 0,
        on_confirm: Some(Box::new(on_confirm)),
    };
    workspace.toggle_modal(window, cx, |window, cx| {
        Picker::uniform_list(delegate, window, cx).initial_width(rems(40.))
    });
}

impl PickerDelegate for ChoiceDelegate {
    type ListItem = ListItem;

    fn name() -> &'static str {
        "git tools picker"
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
        self.placeholder.clone()
    }

    fn update_matches(
        &mut self,
        query: String,
        window: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> Task<()> {
        if query.trim().is_empty() {
            self.matches = (0..self.choices.len()).collect();
            self.selected = 0;
            return Task::ready(());
        }
        let candidates: Vec<_> = self
            .choices
            .iter()
            .enumerate()
            .map(|(index, choice)| {
                StringMatchCandidate::new(index, &format!("{} {}", choice.title, choice.detail))
            })
            .collect();
        let executor = cx.background_executor().clone();
        cx.spawn_in(window, async move |picker, cx| {
            let matches = fuzzy::match_strings(
                Arc::new(candidates),
                &query,
                false,
                true,
                MAX_MATCHES,
                Default::default(),
                executor,
            )
            .await;
            picker
                .update(cx, |picker, _| {
                    let delegate = &mut picker.delegate;
                    delegate.matches = matches.iter().map(|found| found.candidate_id).collect();
                    delegate.selected = 0;
                })
                .ok();
        })
    }

    fn confirm(&mut self, _: bool, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        let Some(&index) = self.matches.get(self.selected) else {
            return;
        };
        if let Some(on_confirm) = self.on_confirm.take() {
            // The handler can open another modal, so this one has to close first.
            window.defer(cx, move |window, cx| on_confirm(index, window, cx));
        }
        cx.emit(DismissEvent);
    }

    fn dismissed(&mut self, _: &mut Window, cx: &mut Context<Picker<Self>>) {
        cx.emit(DismissEvent);
    }

    fn render_match(
        &self,
        index: usize,
        selected: bool,
        _: &mut Window,
        _: &mut Context<Picker<Self>>,
    ) -> Option<ListItem> {
        let choice = self.choices.get(*self.matches.get(index)?)?;
        Some(choice.render(index, selected))
    }
}
