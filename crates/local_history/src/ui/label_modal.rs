//! Asks for the name of the current moment.

use editor::Editor;
use gpui::{ClickEvent, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable};
use project::Project;
use ui::prelude::*;
use workspace::ModalView;

use super::buttons;
use crate::application::labels::put_label;

pub struct LabelModal {
    name: Entity<Editor>,
    project: Entity<Project>,
}

impl LabelModal {
    pub fn new(project: Entity<Project>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| {
            let mut editor = Editor::single_line(window, cx);
            editor.set_placeholder_text("Before the big refactoring", window, cx);
            editor
        });
        Self { name, project }
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).text(cx).trim().to_owned();
        if name.is_empty() {
            return;
        }
        put_label(self.project.read(cx), name, cx);
        cx.emit(DismissEvent);
    }
}

impl EventEmitter<DismissEvent> for LabelModal {}
impl ModalView for LabelModal {}

impl Focusable for LabelModal {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.name.focus_handle(cx)
    }
}

impl Render for LabelModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let confirm = cx.listener(|this, _: &ClickEvent, _, cx| this.confirm(cx));
        let border = cx.theme().colors().border;
        v_flex()
            .key_context("LocalHistoryLabel")
            .on_action(cx.listener(|this, _: &menu::Confirm, _, cx| this.confirm(cx)))
            .on_action(cx.listener(|_, _: &menu::Cancel, _, cx| cx.emit(DismissEvent)))
            .elevation_3(cx)
            .w(px(440.))
            .p_6()
            .gap_4()
            .rounded_2xl()
            .child(
                v_flex()
                    .gap_1()
                    .child(Headline::new("Put a label").size(HeadlineSize::Small))
                    .child(
                        Label::new("Find this moment again in the local history.")
                            .size(LabelSize::Small)
                            .color(Color::Muted),
                    ),
            )
            .child(
                div()
                    .px_4()
                    .py_2()
                    .rounded_full()
                    .border_1()
                    .border_color(border)
                    .child(self.name.clone()),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel-label", "Cancel")
                            .style(ButtonStyle::OutlinedGhost)
                            .tab_index(0isize)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    )
                    .child(buttons::primary("put-label", "Put label", confirm, cx)),
            )
    }
}
