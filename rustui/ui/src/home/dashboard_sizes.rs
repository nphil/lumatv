//! What a card may be sized to beyond its type's smallest cell count: the content has to fit at the person's text size.

use super::{
    grid::Rect,
    onhome::layout::{self as controls, Metrics},
    widgets,
};

/// Whether a card of `kind` drawn in `rect` can hold its content at `metrics`' text size. Only Smart home has a floor that grows with the text:
/// its cells must hold layout C, so a cell is at least `min_w` wide (340 px at 200 %) and `compact_h` high (165 px at 200 %).
pub(super) fn holds(kind: &str, rect: Rect, metrics: &Metrics) -> bool {
    if kind != "onhome" {
        return true;
    }
    let w = (rect.w as f32 - 2.0 * widgets::PAD_SIDE).max(10.0);
    let h = (rect.h as f32 - 2.0 * widgets::PAD_TOP).max(10.0);
    let g = controls::grid(w, h, false, metrics);
    g.cell.0 >= metrics.min_w && g.cell.1 >= metrics.compact_h()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(cols: i32, rows: i32) -> Rect {
        // the editor's grid at 12 columns and 16 rows: 131 px wide cells and 37 px rows, 20 px apart
        Rect { x: 0, y: 0, w: cols * 151 - 20, h: rows * 57 - 20 }
    }

    #[test]
    fn smart_home_needs_a_cell_that_holds_layout_c_at_the_text_size() {
        let at = |scale: f32, cols, rows| holds("onhome", card(cols, rows), &Metrics::nominal(scale));
        assert!(at(1.0, 6, 5));
        assert!(at(2.0, 6, 5), "a 6x5 card fits two columns of one row at 200 %");
        assert!(!at(2.0, 3, 3), "the smallest size at 100 % is too small at 200 %");
        assert!(!at(2.0, 6, 3));
        assert!(holds("weather", card(1, 1), &Metrics::nominal(2.0)));
    }
}
