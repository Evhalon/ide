use auto_update::{AutoUpdateStatus, AutoUpdater, Check};
use gpui::{ClickEvent, Entity};
use release_channel::AppVersion;
use ui::{ProgressBar, prelude::*};

use super::{update_buttons, version_row::version_row};
use crate::domain::update_view::{UpdateAction, UpdateView};

/// The versions and the search for updates, inside the settings.
pub struct UpdateSettings {
    updater: Option<Entity<AutoUpdater>>,
    has_checked: bool,
}

impl UpdateSettings {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let updater = AutoUpdater::get(cx);
        if let Some(updater) = &updater {
            cx.observe(updater, |_, _, cx| cx.notify()).detach();
        }
        Self {
            updater,
            has_checked: false,
        }
    }

    fn view(&self, cx: &App) -> UpdateView {
        let Some(updater) = &self.updater else {
            return UpdateView::disabled(&AppVersion::global(cx));
        };
        let updater = updater.read(cx);
        let status = updater.status();
        if matches!(status, AutoUpdateStatus::Idle) && !self.has_checked {
            UpdateView::not_checked(&updater.current_version())
        } else {
            UpdateView::new(&status, &updater.current_version())
        }
    }

    fn run(&mut self, action: UpdateAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            UpdateAction::Search | UpdateAction::Check => {
                self.has_checked = auto_update::check(&Check, window, cx);
            }
            UpdateAction::Install => {
                if let Some(updater) = &self.updater {
                    updater.update(cx, |updater, cx| updater.install(cx));
                }
            }
            UpdateAction::Restart => workspace::reload(cx),
        }
        cx.notify();
    }
}

impl Render for UpdateSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = self.view(cx);
        let button = view.action.map(|action| {
            let run = cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.run(action, window, cx);
            });
            update_buttons::primary(action, run, cx)
        });
        let colors = cx.theme().colors();
        let bar = view.progress.map(|progress| {
            ProgressBar::new("settings-update-progress", progress, 1., cx)
                .bg_color(colors.element_background)
                .fg_color(colors.text_accent)
        });
        let versions = version_row(&view);
        v_flex()
            .w_full()
            .gap_3()
            .child(
                h_flex()
                    .w_full()
                    .gap_4()
                    .justify_between()
                    .child(
                        v_flex().min_w_0().child(Label::new(view.title)).child(
                            Label::new(view.detail)
                                .size(LabelSize::Small)
                                .color(Color::Muted),
                        ),
                    )
                    .children(button),
            )
            .child(versions)
            .children(bar)
    }
}
