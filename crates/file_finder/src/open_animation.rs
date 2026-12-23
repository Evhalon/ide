//! The finder's entrance: the panel fades in while rising into place and its
//! rows follow in a short cascade.
//!
//! GPUI keeps an animation's start time for as long as its element stays on
//! screen, so re-rendering never replays these, and it honors `reduce_motion`
//! by rendering the end state right away.

use std::time::Duration;

use gpui::{Animation, AnimationElement, AnimationExt as _, ease_out_quint};
use ui::prelude::*;

const PANEL_DURATION: Duration = Duration::from_millis(200);
const PANEL_RISE: f32 = 14.;
const ROW_DURATION: Duration = Duration::from_millis(180);
const ROW_DELAY: Duration = Duration::from_millis(22);
const ROW_RISE: f32 = 8.;
const MAX_DELAYED_ROWS: usize = 8;

/// How long after opening new rows may still join the cascade. Leaves slack for
/// a slow first frame; the cascade itself lasts well under half of this.
pub(crate) const CASCADE_WINDOW: Duration = Duration::from_millis(800);

pub(crate) fn animate_panel(panel: Div) -> AnimationElement<Div> {
    panel.with_animation(
        "file-finder-open",
        Animation::new(PANEL_DURATION).with_easing(ease_out_quint()),
        |panel, progress| {
            panel
                .opacity(progress)
                .top(px(PANEL_RISE * (1. - progress)))
        },
    )
}

pub(crate) fn animate_row(row: Div, index: usize) -> AnimationElement<Div> {
    let delay = ROW_DELAY * index.min(MAX_DELAYED_ROWS) as u32;
    row.with_animation(
        ("file-finder-row-open", index),
        Animation::new(delay + ROW_DURATION)
            .with_easing(move |elapsed| delayed_ease_out(elapsed, delay)),
        |row, progress| row.opacity(progress).top(px(ROW_RISE * (1. - progress))),
    )
}

/// Holds at zero for `delay`, then eases out over [`ROW_DURATION`]. `elapsed` is
/// the fraction of both together.
fn delayed_ease_out(elapsed: f32, delay: Duration) -> f32 {
    let elapsed = (delay + ROW_DURATION).mul_f32(elapsed);
    let progress = elapsed.saturating_sub(delay).as_secs_f32() / ROW_DURATION.as_secs_f32();
    ease_out_quint()(progress.clamp(0., 1.))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_wait_for_their_turn_and_settle() {
        let delay = ROW_DELAY * 4;
        assert_eq!(delayed_ease_out(0., delay), 0.);
        assert_eq!(delayed_ease_out(0.2, delay), 0.);
        assert!(delayed_ease_out(0.6, delay) > 0.5);
        assert!((delayed_ease_out(1., delay) - 1.).abs() < 0.001);
    }
}
