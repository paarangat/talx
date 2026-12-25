//! Where the pill goes. Plain arithmetic, in whatever unit the desktop uses for its screens.

use talx_core::PillAnchor;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The part of a screen that is free of docks and bars.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub rect: Rect,
    /// Units of `rect` per pixel of the page.
    pub scale: f64,
}

/// Room between the pill and the edge, in pixels of the page.
pub const GAP: f64 = 24.0;

/// `size` is in pixels of the page. Never leaves the area, not even with a pill larger than that.
pub fn place(area: Area, size: (f64, f64), anchor: PillAnchor) -> Rect {
    let Area { rect: free, scale } = area;
    let width = (size.0 * scale).ceil().min(free.width);
    let height = (size.1 * scale).ceil().min(free.height);
    let (left, right) = (free.x, free.x + free.width - width);
    let (top, bottom) = (free.y, free.y + free.height - height);
    let gap = GAP * scale;
    let x = match anchor {
        PillAnchor::Bottom | PillAnchor::Top => (left + right) / 2.0,
        PillAnchor::BottomLeft => left + gap,
        PillAnchor::BottomRight => right - gap,
    };
    let y = if anchor == PillAnchor::Top { top + gap } else { bottom - gap };
    Rect { x: x.clamp(left, right).round(), y: y.clamp(top, bottom).round(), width, height }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: f64, y: f64, width: f64, height: f64, scale: f64) -> Area {
        Area { rect: Rect { x, y, width, height }, scale }
    }

    #[test]
    fn sits_at_its_anchor() {
        let screen = area(0.0, 25.0, 1440.0, 800.0, 1.0);
        let at = |anchor| {
            let r = place(screen, (100.0, 40.0), anchor);
            (r.x, r.y)
        };
        assert_eq!(at(PillAnchor::Bottom), (670.0, 761.0));
        assert_eq!(at(PillAnchor::Top), (670.0, 49.0));
        assert_eq!(at(PillAnchor::BottomLeft), (24.0, 761.0));
        assert_eq!(at(PillAnchor::BottomRight), (1316.0, 761.0));
    }

    #[test]
    fn works_on_a_screen_left_of_the_main_one_with_its_own_scale() {
        let r = place(area(-2560.0, -300.0, 2560.0, 1392.0, 1.5), (100.5, 40.0), PillAnchor::BottomRight);
        assert_eq!(r, Rect { x: -187.0, y: 996.0, width: 151.0, height: 60.0 });
    }

    #[test]
    fn never_leaves_the_screen() {
        let r = place(area(10.0, 10.0, 200.0, 50.0, 1.0), (400.0, 90.0), PillAnchor::Bottom);
        assert_eq!(r, Rect { x: 10.0, y: 10.0, width: 200.0, height: 50.0 });
    }
}
