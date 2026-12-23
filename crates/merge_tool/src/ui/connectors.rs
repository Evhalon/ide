use std::ops::Range;

use gpui::{
    Bounds, Hsla, IntoElement, PathBuilder, Pixels, Styled as _, Window, canvas, point, px,
};

/// Joins the rows of a chunk in two neighbouring panes. The heights are relative to the panes' top.
pub struct Connector {
    pub left: Range<Pixels>,
    pub right: Range<Pixels>,
    pub color: Hsla,
}

/// An empty side still shows a thin line, at the point where the other side's rows would go.
pub fn visible(range: &Range<Pixels>) -> Range<Pixels> {
    range.start..range.end.max(range.start + px(2.))
}

fn paint(connector: &Connector, bounds: Bounds<Pixels>, window: &mut Window) {
    let left = visible(&connector.left);
    let right = visible(&connector.right);
    let is_below = left.start > bounds.size.height && right.start > bounds.size.height;
    let is_above = left.end < px(0.) && right.end < px(0.);
    if is_below || is_above {
        return;
    }
    let (start, end) = (bounds.left(), bounds.right());
    let middle = bounds.center().x;
    let y = |offset: Pixels| bounds.top() + offset;

    let mut path = PathBuilder::fill();
    path.move_to(point(start, y(left.start)));
    path.cubic_bezier_to(
        point(end, y(right.start)),
        point(middle, y(left.start)),
        point(middle, y(right.start)),
    );
    path.line_to(point(end, y(right.end)));
    path.cubic_bezier_to(
        point(start, y(left.end)),
        point(middle, y(right.end)),
        point(middle, y(left.end)),
    );
    path.close();
    // A shape too thin to be filled has nothing to show.
    if let Ok(path) = path.build() {
        window.paint_path(path, connector.color);
    }
}

pub fn connectors(connectors: Vec<Connector>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            for connector in &connectors {
                paint(connector, bounds, window);
            }
        },
    )
    .absolute()
    .size_full()
}
