use fuzzy::StringMatch;
use ui::{HighlightedLabel, ListItem, ListItemSpacing, prelude::*};

use super::{timeline_list::icon, when::Clock};
use crate::domain::entry::Entry;

/// A row of the recent changes: the path, what happened and when.
pub fn recent_entry(
    index: usize,
    is_selected: bool,
    found: &StringMatch,
    entry: &Entry,
    clock: &Clock,
) -> ListItem {
    let details = format!("{}, {}", entry.title(), clock.relative(entry.time_ms));
    ListItem::new(index)
        .inset(true)
        .spacing(ListItemSpacing::Sparse)
        .toggle_state(is_selected)
        .start_slot(Icon::new(icon(entry.kind)).color(Color::Muted))
        .child(HighlightedLabel::new(
            found.string.clone(),
            found.positions.clone(),
        ))
        .end_slot(
            Label::new(details)
                .size(LabelSize::Small)
                .color(Color::Muted),
        )
}
