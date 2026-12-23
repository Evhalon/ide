use auto_update::{AutoUpdateStatus, AutoUpdater, Check};
use gpui::{ClickEvent, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable};
use ui::{ProgressBar, prelude::*};
use workspace::{ModalView, Workspace};

use super::{update_buttons, version_row::version_row};
use crate::domain::update_view::{UpdateAction, UpdateView};

pub struct UpdateModal {
    updater: Entity<AutoUpdater>,
    is_enabled: bool,
    focus_handle: FocusHandle,
}

pub fn open(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let Some(updater) = AutoUpdater::get(cx) else {
        auto_update::check(&Check, window, cx);
        return;
    };
    let needs_check = matches!(
        updater.read(cx).status(),
        AutoUpdateStatus::Idle | AutoUpdateStatus::Checking | AutoUpdateStatus::Errored { .. }
    );
    let is_enabled = !needs_check || auto_update::check(&Check, window, cx);
    workspace.toggle_modal(window, cx, |_, cx| {
        cx.observe(&updater, |_, _, cx| cx.notify()).detach();
        UpdateModal {
            updater,
            is_enabled,
            focus_handle: cx.focus_handle(),
        }
    });
}

impl UpdateModal {
    fn view(&self, cx: &App) -> UpdateView {
        let updater = self.updater.read(cx);
        if self.is_enabled {
            UpdateView::new(&updater.status(), &updater.current_version())
        } else {
            UpdateView::disabled(&updater.current_version())
        }
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.view(cx).action {
            Some(UpdateAction::Search | UpdateAction::Check) => {
                auto_update::check(&Check, window, cx);
            }
            Some(UpdateAction::Install) => {
                self.updater.update(cx, |updater, cx| updater.install(cx))
            }
            Some(UpdateAction::Restart) => workspace::reload(cx),
            None => {}
        }
    }
}

impl EventEmitter<DismissEvent> for UpdateModal {}
impl ModalView for UpdateModal {}

impl Focusable for UpdateModal {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for UpdateModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = self.view(cx);
        let status = self.updater.read(cx).status();
        let confirm = cx.listener(|this, _: &ClickEvent, window, cx| this.confirm(window, cx));
        let close_label = if view.progress.is_some() {
            "Hide"
        } else {
            "Close"
        };
        let versions = version_row(&view);
        let colors = cx.theme().colors();
        let bar = view.progress.map(|progress| {
            ProgressBar::new("update-progress", progress, 1., cx)
                .bg_color(colors.element_background)
                .fg_color(colors.text_accent)
        });
        v_flex()
            .key_context("UpdateModal")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &menu::Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &menu::Cancel, _, cx| cx.emit(DismissEvent)))
            .elevation_3(cx)
            .w(px(440.))
            .p_6()
            .gap_4()
            .rounded_2xl()
            .child(
                v_flex()
                    .gap_1()
                    .child(Headline::new(view.title).size(HeadlineSize::Small))
                    .child(
                        Label::new(view.detail)
                            .size(LabelSize::Small)
                            .color(Color::Muted),
                    ),
            )
            .child(versions)
            .children(bar)
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .children(update_buttons::notes_link(&status))
                    .child(
                        Button::new("close-updates", close_label)
                            .style(ButtonStyle::OutlinedGhost)
                            .tab_index(0isize)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    )
                    .children(
                        view.action
                            .map(|action| update_buttons::primary(action, confirm, cx)),
                    ),
            )
    }
}
