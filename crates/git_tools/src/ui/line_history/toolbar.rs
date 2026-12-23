use gpui::{ClickEvent, Context};
use settings::DiffViewStyle;
use ui::{ToggleButtonGroup, ToggleButtonGroupStyle, ToggleButtonSimple, Tooltip, prelude::*};

use super::{Diff, LineHistoryView};

impl LineHistoryView {
    pub(super) fn render_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let modes = [
            ("Side-by-side", DiffViewStyle::Split),
            ("Unified", DiffViewStyle::Unified),
        ];
        let current = self.current_style(cx);
        let selected = modes.iter().position(|(_, style)| *style == current);
        let buttons = modes.map(|(label, style)| {
            let select = cx.listener(move |this: &mut Self, _: &ClickEvent, window, cx| {
                this.set_style(style, window, cx);
            });
            ToggleButtonSimple::new(label, select)
        });
        h_flex()
            .flex_none()
            .px_4()
            .py_3()
            .gap_3()
            .border_b_1()
            .border_color(cx.theme().colors().border_variant)
            .child(
                ToggleButtonGroup::single_row("line-history-mode", buttons)
                    .style(ToggleButtonGroupStyle::Outlined)
                    .auto_width()
                    .selected_index(selected.unwrap_or_default())
                    .tab_index(&mut 0),
            )
            .child(
                Button::new("collapse-unchanged", "Collapse unchanged")
                    .style(ButtonStyle::OutlinedGhost)
                    .start_icon(Icon::new(IconName::ListCollapse).size(IconSize::Small))
                    .toggle_state(self.is_collapsed)
                    .tab_index(0isize)
                    .tooltip(Tooltip::text("Show only the lines near a change"))
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_collapsed(window, cx))),
            )
            .into_any_element()
    }

    /// The editor goes back to the style of the settings when they change.
    fn current_style(&self, cx: &App) -> DiffViewStyle {
        match &self.diff {
            Diff::Shown { pane, .. } => pane.editor.read(cx).diff_view_style(),
            Diff::Loading | Diff::Message(_) => self.style,
        }
    }

    /// Names the revision of each side.
    pub(super) fn render_sides(&self, cx: &App) -> AnyElement {
        let revision = self.list().and_then(|list| list.selected());
        let new = revision.map(|revision| format!("Revision {}", revision.sha));
        let old = match revision.and_then(|revision| revision.parent.as_ref()) {
            Some(sha) => format!("Revision {sha}"),
            None => "No earlier revision".into(),
        };
        let border = cx.theme().colors().border_variant;
        let side = |id: &'static str, text: String| {
            h_flex()
                .id(id)
                .flex_1()
                .min_w_0()
                .px_4()
                .py_2()
                .gap_2()
                .child(
                    Icon::new(IconName::Lock)
                        .size(IconSize::Small)
                        .color(Color::Muted),
                )
                .child(
                    Label::new(text.clone())
                        .size(LabelSize::Small)
                        .color(Color::Muted)
                        .truncate(),
                )
                .tooltip(Tooltip::text(text))
        };
        h_flex()
            .flex_none()
            .border_b_1()
            .border_color(border)
            .child(side("older-revision", old))
            .child(
                side("newer-revision", new.unwrap_or_default())
                    .border_l_1()
                    .border_color(border),
            )
            .into_any_element()
    }
}
