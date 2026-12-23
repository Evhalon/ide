use gpui::{Context, DragMoveEvent, Empty, Window, relative};
use ui::{Checkbox, ToggleState, prelude::*};

use super::{Diff, History, LineHistoryView};

/// What moves while the user drags the line between the difference and the table.
struct DraggedDivider;

impl Render for DraggedDivider {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

fn notice(text: impl Into<SharedString>, color: Color) -> AnyElement {
    v_flex()
        .size_full()
        .p_6()
        .items_center()
        .justify_center()
        .child(Label::new(text).color(color))
        .into_any_element()
}

impl LineHistoryView {
    fn render_diff(&self) -> AnyElement {
        match &self.diff {
            Diff::Loading => notice("Loading the revision…", Color::Muted),
            Diff::Message(message) => notice(message.clone(), Color::Muted),
            Diff::Shown { pane, .. } => pane.editor.clone().into_any_element(),
        }
    }

    fn render_divider(&self, cx: &App) -> AnyElement {
        let colors = cx.theme().colors();
        let (border, active) = (colors.border_variant, colors.border_focused);
        div()
            .id("line-history-divider")
            .flex_none()
            .w_full()
            .h_2()
            .py(px(3.5))
            .cursor_row_resize()
            .group("line-history-divider")
            .child(
                div()
                    .size_full()
                    .bg(border)
                    .group_hover("line-history-divider", |style| style.bg(active)),
            )
            .on_drag(DraggedDivider, |_, _, _, cx| cx.new(|_| DraggedDivider))
            .into_any_element()
    }

    fn render_revisions(&self, changes_only: bool, cx: &mut Context<Self>) -> AnyElement {
        let toggle = cx.listener(|this, state: &ToggleState, window, cx| {
            this.set_changes_only(state.selected(), window, cx);
        });
        v_flex()
            .flex_none()
            .h(relative(self.table_fraction))
            .min_h_0()
            .pt_2()
            .gap_3()
            .child(
                h_flex().flex_none().px_4().child(
                    Checkbox::new("changes-only", changes_only.into())
                        .label("Changes only")
                        .label_size(LabelSize::Small)
                        .on_click(toggle),
                ),
            )
            .child(self.render_table(cx))
            .child(
                v_flex()
                    .flex_none()
                    .h(relative(0.32))
                    .px_4()
                    .py_3()
                    .gap_2()
                    .border_t_1()
                    .border_color(cx.theme().colors().border_variant)
                    .child(
                        Label::new("Commit Message:")
                            .size(LabelSize::Small)
                            .color(Color::Muted),
                    )
                    .child(div().flex_1().min_h_0().child(self.message_editor.clone())),
            )
            .into_any_element()
    }
}

impl Render for LineHistoryView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = v_flex()
            .size_full()
            .bg(cx.theme().colors().editor_background);
        let (count, changes_only) = match &self.history {
            History::Loaded(list) => (list.len(), list.changes_only()),
            History::Loading => {
                let content = notice("Loading the history…", Color::Muted);
                return root.track_focus(&self.focus_handle).child(content);
            }
            History::Failed(error) => {
                let content = notice(error.clone(), Color::Error);
                return root.track_focus(&self.focus_handle).child(content);
            }
        };
        let resize = cx.listener(|this, event: &DragMoveEvent<DraggedDivider>, _, cx| {
            let bounds = event.bounds;
            let height = bounds.bottom() - event.event.position.y;
            this.table_fraction = (height / bounds.size.height).clamp(0.2, 0.8);
            cx.notify();
        });
        let differences = if count == 0 {
            notice("No commits changed these lines", Color::Muted)
        } else {
            v_flex()
                .size_full()
                .child(self.render_sides(cx))
                .child(div().flex_1().min_h_0().child(self.render_diff()))
                .into_any_element()
        };
        root.child(self.render_toolbar(cx)).child(
            v_flex()
                .flex_1()
                .min_h_0()
                .on_drag_move(resize)
                .child(div().flex_1().min_h_0().child(differences))
                .child(self.render_divider(cx))
                .child(self.render_revisions(changes_only, cx)),
        )
    }
}
