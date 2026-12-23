use gpui::{Animation, AnimationExt as _, Context, IntoElement, ease_out_quint, px};
use ui::{AnimationDuration, prelude::*};

use super::{
    button::{ClickHandler, primary},
    merge_view::MergeView,
};

/// What is left in the other files, for example "Next: book.dart. 2 files still have conflicts."
fn what_comes_next(next: Option<&str>, files_left: usize) -> String {
    match (next, files_left) {
        (Some(next), 1) => format!("Next: {next}, the last file with conflicts."),
        (Some(next), _) => format!("Next: {next}. {files_left} files still have conflicts."),
        (None, _) => "Apply the result to finish the merge of this file.".into(),
    }
}

/// The green strip shown once every change of the file is handled. An undo takes it away.
pub fn completion_banner(
    view: &MergeView,
    cx: &mut Context<MergeView>,
) -> Option<impl IntoElement + use<>> {
    if view.session.read(cx).remaining() != (0, 0) {
        return None;
    }
    let next = view.next_conflicted_file(cx);
    let next_name = next.as_ref().and_then(|next| next.path.file_name());
    let detail = what_comes_next(next_name, view.other_conflicted_files(cx).len());
    let (label, tooltip) = match next {
        Some(_) => (
            "Apply and Open Next",
            "Write the result, mark the file as resolved and go to the next one",
        ),
        None => (
            "Apply",
            "Write the result to the file and mark it as resolved",
        ),
    };
    let green = cx.theme().status().success;
    let on_click: ClickHandler = |view, window, cx| view.apply_and_open_next(window, cx);
    let button = primary(
        "apply-completed",
        label,
        tooltip,
        view.applying,
        on_click,
        cx,
    );
    let banner = h_flex()
        .debug_selector(|| "merge-completed".into())
        .flex_none()
        .mx_3()
        .my_2()
        .pl_4()
        .pr_2()
        .py_2()
        .gap_3()
        .rounded_xl()
        .border_1()
        .border_color(green.opacity(0.45))
        .bg(green.opacity(0.16))
        .child(
            Icon::new(IconName::Check)
                .size(IconSize::Medium)
                .color(Color::Success),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(Label::new("All changes have been resolved"))
                .child(
                    Label::new(detail)
                        .size(LabelSize::Small)
                        .color(Color::Muted)
                        .truncate(),
                ),
        )
        .child(
            div()
                .debug_selector(|| "apply-completed".into())
                .child(button),
        );
    let entrance = Animation::new(AnimationDuration::Fast.into()).with_easing(ease_out_quint());
    Some(
        banner.with_animation("merge-completed", entrance, |banner, progress| {
            banner.opacity(progress).mt(px(8. * progress))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_is_left() {
        let last = "Next: a.dart, the last file with conflicts.";
        assert_eq!(what_comes_next(Some("a.dart"), 1), last);
        let more = "Next: a.dart. 3 files still have conflicts.";
        assert_eq!(what_comes_next(Some("a.dart"), 3), more);
        assert!(what_comes_next(None, 0).starts_with("Apply"));
    }
}
