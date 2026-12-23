//! The two-line row of the finder: icon tile, file name above its path, and a
//! return-key chip on the selected row.

use gpui::{FontWeight, Role};
use ui::{HighlightedLabel, prelude::*};

/// Every row has this height, because the rows live in a uniform list.
const ROW_HEIGHT: Rems = Rems(3.375);
const ROW_RADIUS: Pixels = px(14.);
const TILE_SIZE: Rems = Rems(2.25);
const TILE_RADIUS: Pixels = px(10.);
const CHIP_SIZE: Rems = Rems(1.75);

/// Horizontal space of a row that its path can't use: paddings, tile and chip.
pub(crate) const ROW_CHROME_WIDTH: Rems = Rems(9.);

pub(crate) struct FinderRow {
    pub index: usize,
    pub selected: bool,
    pub checkbox: Option<AnyElement>,
    pub icon: Option<Icon>,
    pub file_name: HighlightedLabel,
    pub path: HighlightedLabel,
    pub is_recent: bool,
}

impl FinderRow {
    pub fn render(self, cx: &App) -> Div {
        let colors = cx.theme().colors();
        let accessible_label = format!("{}, {}", self.file_name.text(), self.path.text());
        let has_path = !self.path.text().is_empty();

        let pill = h_flex()
            .id(("file-finder-row", self.index))
            .role(Role::ListBoxOption)
            .aria_label(accessible_label)
            .aria_selected(self.selected)
            .size_full()
            .px_2p5()
            .gap_3()
            .rounded(ROW_RADIUS)
            .border_1()
            .map(|this| {
                if self.selected {
                    this.bg(colors.element_selected)
                        .border_color(colors.border_selected)
                } else {
                    this.border_color(colors.border_transparent)
                        .hover(|style| style.bg(colors.element_hover))
                }
            })
            .active(|style| style.bg(colors.element_active))
            .children(self.checkbox)
            .children(self.icon.map(|icon| icon_tile(icon, cx)))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        // Highlighted labels take their weight from the parent.
                        div()
                            .min_w_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.file_name.truncate_middle()),
                    )
                    .when(has_path, |this| this.child(self.path.truncate_start())),
            )
            .when(self.is_recent, |this| {
                this.child(
                    Icon::new(IconName::HistoryRerun)
                        .color(Color::Muted)
                        .size(IconSize::Small),
                )
            })
            .child(return_chip(self.selected, cx));

        div()
            .w_full()
            .min_w_0()
            .h(ROW_HEIGHT)
            .px_2()
            .py_px()
            .child(pill)
    }
}

fn icon_tile(icon: Icon, cx: &App) -> Div {
    let text_color = cx.theme().colors().text;
    h_flex()
        .flex_none()
        .justify_center()
        .size(TILE_SIZE)
        .rounded(TILE_RADIUS)
        .border_1()
        .border_color(text_color.opacity(0.06))
        .bg(text_color.opacity(0.06))
        .child(icon.size(IconSize::Custom(rems(1.125))))
}

/// Keeps its space on unselected rows, so moving the selection never reflows
/// the text.
fn return_chip(visible: bool, cx: &App) -> Div {
    h_flex()
        .flex_none()
        .justify_center()
        .size(CHIP_SIZE)
        .when(visible, |this| {
            this.rounded_lg()
                .bg(cx.theme().colors().text.opacity(0.1))
                .child(Icon::new(IconName::Return).size(IconSize::Small))
        })
}
