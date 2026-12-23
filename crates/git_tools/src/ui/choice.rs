use ui::{ListItem, ListItemSpacing, prelude::*};

pub struct Choice {
    pub icon: IconName,
    pub title: SharedString,
    pub detail: SharedString,
}

impl Choice {
    pub fn render(&self, index: usize, selected: bool) -> ListItem {
        let detail = Label::new(self.detail.clone())
            .size(LabelSize::Small)
            .color(Color::Muted);
        ListItem::new(("git-tools-choice", index))
            .inset(true)
            .spacing(ListItemSpacing::Sparse)
            .toggle_state(selected)
            .start_slot(Icon::new(self.icon).color(Color::Muted))
            .child(
                v_flex()
                    .min_w_0()
                    .py_0p5()
                    .child(Label::new(self.title.clone()).truncate())
                    .child(detail.truncate()),
            )
    }
}
