use gpui::{Context, DismissEvent, EventEmitter, FocusHandle, Focusable, Window};
use menu::{Cancel, Confirm};
use ui::{Tooltip, prelude::*};
use workspace::ModalView;

use super::{form, remotes_modal::RemotesModal};
use crate::domain::remote::{Remote, display_url};

impl EventEmitter<DismissEvent> for RemotesModal {}
impl ModalView for RemotesModal {}
impl Focusable for RemotesModal {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.name.focus_handle(cx)
    }
}

impl Render for RemotesModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_editing = self.editing.is_some();
        let save_label = match (self.is_busy, is_editing) {
            (true, _) => "Working…",
            (false, true) => "Save Address",
            (false, false) => "Add Remote",
        };
        let rows: Vec<_> = self
            .remotes
            .iter()
            .enumerate()
            .map(|(index, remote)| render_remote(index, remote, cx))
            .collect();
        let is_empty = rows.is_empty() && !self.is_busy;
        let close = form::secondary_button("Close", cx, |_, _, cx| cx.emit(DismissEvent));
        let stop = form::secondary_button("Cancel Editing", cx, Self::stop_editing);
        let save = form::primary_button(save_label, self.is_busy, cx, Self::save);
        let form_title = match &self.editing {
            Some(name) => format!("Change the address of {name}"),
            None => "Add a remote".to_string(),
        };
        let border = cx.theme().colors().border_variant;

        form::frame(IconName::Server, "Git Remotes", cx)
            .key_context("GitRemotesModal")
            .on_action(cx.listener(|_, _: &Cancel, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|modal, _: &Confirm, window, cx| modal.save(window, cx)))
            .child(
                v_flex()
                    .id("git-remotes")
                    .max_h(rems(16.))
                    .overflow_y_scroll()
                    .gap_1()
                    .children(rows)
                    .when(is_empty, |this| {
                        this.child(
                            Label::new("There are no remotes yet. Add the first one below.")
                                .color(Color::Muted),
                        )
                    }),
            )
            .child(div().h_px().w_full().bg(border))
            .child(Label::new(form_title))
            .when(!is_editing, |this| this.child(self.name.clone()))
            .child(self.url.clone())
            .children(self.error.as_ref().map(form::error_text))
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .map(|this| this.child(if is_editing { stop } else { close }))
                    .child(save),
            )
    }
}

fn render_remote(index: usize, remote: &Remote, cx: &mut Context<RemotesModal>) -> AnyElement {
    let edited = remote.clone();
    let removed = remote.name.clone();
    h_flex()
        .px_2()
        .py_1p5()
        .gap_2()
        .rounded_md()
        .hover(|style| style.bg(cx.theme().colors().element_hover))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(Label::new(remote.name.clone()).truncate())
                .child(
                    Label::new(display_url(&remote.url))
                        .size(LabelSize::Small)
                        .color(Color::Muted)
                        .truncate(),
                ),
        )
        .child(
            IconButton::new(("edit-remote", index), IconName::Pencil)
                .icon_size(IconSize::Small)
                .tab_index(0isize)
                .aria_label("Edit Address")
                .tooltip(Tooltip::text("Edit Address"))
                .on_click(cx.listener(move |modal, _, window, cx| modal.edit(&edited, window, cx))),
        )
        .child(
            IconButton::new(("remove-remote", index), IconName::Trash)
                .icon_size(IconSize::Small)
                .tab_index(0isize)
                .aria_label("Remove Remote")
                .tooltip(Tooltip::text("Remove Remote"))
                .on_click(cx.listener(move |modal, _, window, cx| {
                    modal.remove(removed.clone(), window, cx)
                })),
        )
        .into_any_element()
}
