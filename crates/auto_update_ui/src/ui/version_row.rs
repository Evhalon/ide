use ui::prelude::*;

use crate::domain::update_view::UpdateView;

/// The installed version and, when there is one, the version that was found.
pub fn version_row(view: &UpdateView) -> impl IntoElement + use<> {
    h_flex()
        .gap_4()
        .child(version("Installed", view.installed.clone(), Color::Default))
        .when_some(view.found.clone(), |this, found| {
            this.child(Icon::new(IconName::ArrowRight).color(Color::Muted))
                .child(version("New", found, Color::Accent))
        })
}

fn version(name: &'static str, number: String, color: Color) -> impl IntoElement {
    v_flex()
        .child(Label::new(name).size(LabelSize::Small).color(Color::Muted))
        .child(Label::new(number).color(color))
}
