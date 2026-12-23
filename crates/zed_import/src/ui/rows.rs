use gpui::Div;
use ui::prelude::*;

use crate::domain::{plan::ImportPlan, report::ImportReport};

pub fn plan_rows(plan: &ImportPlan) -> Div {
    v_flex().gap_1p5().children(plan.items.iter().map(|item| {
        let detail =
            (item.conflicts > 0).then_some("Yours are kept, only what is missing is added");
        row(
            IconName::Circle,
            Color::Muted,
            item.kind.label(item.found),
            detail.map(SharedString::from),
        )
    }))
}

pub fn report_rows(report: &ImportReport) -> Div {
    let secrets = report.secrets_left_out();
    v_flex()
        .gap_1p5()
        .children(report.outcomes.iter().map(|outcome| {
            let (icon, color) = if !outcome.errors.is_empty() {
                (IconName::Warning, Color::Error)
            } else if outcome.imported > 0 {
                (IconName::Check, Color::Success)
            } else {
                (IconName::Dash, Color::Muted)
            };
            v_flex()
                .gap_0p5()
                .child(row(
                    icon,
                    color,
                    outcome.title(),
                    Some(outcome.status().into()),
                ))
                .children(outcome.errors.iter().map(|error| {
                    div().pl_6().child(
                        Label::new(error.clone())
                            .size(LabelSize::Small)
                            .color(Color::Error),
                    )
                }))
        }))
        .when(secrets > 0, |this| {
            this.child(row(
                IconName::Info,
                Color::Muted,
                "Passwords and tokens found in the files".into(),
                Some(format!("{secrets} left out, add them again").into()),
            ))
        })
}

fn row(icon: IconName, color: Color, title: String, detail: Option<SharedString>) -> Div {
    h_flex()
        .w_full()
        .min_w_0()
        .gap_2()
        .child(Icon::new(icon).size(IconSize::Small).color(color))
        .child(Label::new(title))
        .children(detail.map(|detail| {
            Label::new(detail)
                .size(LabelSize::Small)
                .color(Color::Muted)
        }))
}
