mod edit_prediction_button;
mod edit_prediction_context_view;
pub mod rate_prediction_modal;

use command_palette_hooks::CommandPaletteFilter;
use edit_prediction_context_view::EditPredictionContextView;
use gpui::actions;
use project::DisableAiSettings;
use settings::{Settings as _, SettingsStore};
use std::any::TypeId;
use ui::{App, prelude::*};
use workspace::{SplitDirection, Workspace};

pub use edit_prediction_button::{
    EditPredictionButton, ToggleMenu, get_available_providers, set_completion_provider,
};

actions!(
    dev,
    [
        /// Opens the edit prediction context view.
        OpenEditPredictionContextView,
    ]
);

actions!(
    edit_prediction,
    [
        /// Opens the rate completions modal.
        RatePredictions,
    ]
);

pub fn init(cx: &mut App) {
    hide_unavailable_actions(cx);

    cx.observe_new(move |workspace: &mut Workspace, _, _cx| {
        workspace.register_action_renderer(|div, _, _, cx| {
            div.on_action(cx.listener(
                move |workspace, _: &OpenEditPredictionContextView, window, cx| {
                    let project = workspace.project();
                    workspace.split_item(
                        SplitDirection::Right,
                        Box::new(cx.new(|cx| {
                            EditPredictionContextView::new(
                                project.clone(),
                                workspace.client(),
                                workspace.user_store(),
                                window,
                                cx,
                            )
                        })),
                        window,
                        cx,
                    );
                },
            ))
        });
    })
    .detach();
}

fn hide_unavailable_actions(cx: &mut App) {
    // Ratings can only be sent to Zed's cloud, which this app doesn't use.
    let rating_action_types = [
        TypeId::of::<RatePredictions>(),
        TypeId::of::<rate_prediction_modal::ThumbsUpActivePrediction>(),
        TypeId::of::<rate_prediction_modal::ThumbsDownActivePrediction>(),
        TypeId::of::<rate_prediction_modal::NextEdit>(),
        TypeId::of::<rate_prediction_modal::PreviousEdit>(),
    ];
    let clear_history_action_types = [TypeId::of::<edit_prediction::ClearHistory>()];

    CommandPaletteFilter::update_global(cx, |filter, _cx| {
        filter.hide_action_types(&rating_action_types);
    });

    cx.observe_global::<SettingsStore>(move |cx| {
        if DisableAiSettings::get_global(cx).disable_ai {
            CommandPaletteFilter::update_global(cx, |filter, _cx| {
                filter.hide_action_types(&clear_history_action_types);
            });
        }
    })
    .detach();
}
