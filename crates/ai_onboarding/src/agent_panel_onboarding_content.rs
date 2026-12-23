use std::sync::Arc;

use gpui::{IntoElement, ParentElement};
use ui::{Tooltip, prelude::*};

use crate::{AgentPanelOnboardingCard, ApiKeysWithoutProviders};

pub struct AgentPanelOnboarding {
    dismiss: Arc<dyn Fn(&mut Window, &mut App)>,
}

impl AgentPanelOnboarding {
    pub fn new(dismiss: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Self {
            dismiss: Arc::new(dismiss),
        }
    }
}

impl Render for AgentPanelOnboarding {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let dismiss = self.dismiss.clone();
        AgentPanelOnboardingCard::new()
            .child(
                h_flex()
                    .justify_between()
                    .child(Headline::new("Choose an AI provider").size(HeadlineSize::Small))
                    .child(
                        IconButton::new("dismiss_onboarding", IconName::Close)
                            .icon_size(IconSize::Small)
                            .tooltip(Tooltip::text("Dismiss"))
                            .on_click(move |_, window, cx| dismiss(window, cx)),
                    ),
            )
            .child(ApiKeysWithoutProviders::new())
    }
}
