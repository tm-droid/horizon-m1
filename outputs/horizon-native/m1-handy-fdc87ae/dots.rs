// M1 Handy in the locator bar's own file: which players the bar's dots stand for this frame, and
// where. `ClientWaypoints::draw` knows both and gives out neither.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(false);

thread_local! {
    static DOTS: RefCell<Vec<Dot>> = const { RefCell::new(Vec::new()) };
}

/// A dot the bar draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub player: u128,
    /// Squared, from the camera's player: infinite when the server only gives a direction.
    pub distance_sq: f64,
    /// The corner of its 9 pixel cell.
    pub left: i32,
    pub top: i32,
}

pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// Forgets the last frame's dots. False when nobody asks for this frame's.
pub fn begin() -> bool {
    if !ON.load(Ordering::Relaxed) {
        return false;
    }
    DOTS.with_borrow_mut(Vec::clear);
    true
}

pub fn add(dot: Dot) {
    DOTS.with_borrow_mut(|dots| dots.push(dot));
}

/// Hands out this frame's dots, the farthest first as the bar draws them.
pub fn drain(mut each: impl FnMut(Dot)) {
    // Taken out while the caller draws. Its memory is kept for the next frame.
    let mut dots = DOTS.take();
    dots.sort_unstable_by(|a, b| b.distance_sq.total_cmp(&a.distance_sq));
    for dot in dots.drain(..) {
        each(dot);
    }
    DOTS.set(dots);
}

/// Where the bar draws the dot of a waypoint `angle` degrees off the view; `None` past its ends.
/// A waypoint without a place has no angle (NaN) and sits in the middle.
pub fn left(gui_width: i32, angle: f64) -> Option<i32> {
    if angle <= -60.0 || angle > 60.0 {
        return None;
    }
    let middle = ((gui_width - 9) as f32 / 2.0).ceil() as i32;
    Some(middle + (angle * 173.0 / 2.0 / 60.0).floor() as i32)
}

/// The style of ordinary players. A server that picked another icon keeps it.
pub fn plain_style(style: &str) -> bool {
    matches!(style, "default" | "minecraft:default")
}

impl Dot {
    /// The head's square: over the whole dot it replaces, and clear of the arrows. It shrinks
    /// where vanilla's dot turns into its smallest.
    pub fn head(self) -> [f32; 4] {
        let far = self.distance_sq >= 332.0 * 332.0;
        let side = if far { 5 } else { 7 };
        let inset = (9 - side) / 2;
        [(self.left + inset) as f32, (self.top + inset) as f32, side as f32, side as f32]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(player: u128, distance_sq: f64) -> Dot {
        Dot { player, distance_sq, left: 100, top: 200 }
    }

    #[test]
    fn the_bar_ends_at_sixty_degrees() {
        assert_eq!(left(320, -60.0), None);
        assert_eq!(left(320, 60.1), None);
        assert_eq!(left(320, 0.0), Some(156));
        assert_eq!(left(320, 60.0), Some(156 + 86));
        assert_eq!(left(320, -59.9), Some(156 - 87));
        assert_eq!(left(320, f64::NAN), Some(156));
    }

    #[test]
    fn heads_stay_inside_the_dots_cell() {
        assert_eq!(dot(1, 4.0).head(), [101.0, 201.0, 7.0, 7.0]);
        assert_eq!(dot(1, f64::INFINITY).head(), [102.0, 202.0, 5.0, 5.0]);
        assert_eq!(dot(1, f64::NAN).head(), [101.0, 201.0, 7.0, 7.0]);
    }

    // One test, as `ON` is shared.
    #[test]
    fn dots_come_out_once_and_far_to_near() {
        assert!(!begin());
        set(true);
        assert!(begin());
        add(dot(1, 9.0));
        add(dot(2, f64::INFINITY));
        add(dot(3, 100.0));
        let mut players = Vec::new();
        drain(|dot| players.push(dot.player));
        assert_eq!(players, [2, 3, 1]);
        drain(|_| panic!("drained already"));
        add(dot(4, 1.0));
        assert!(begin());
        drain(|_| panic!("last frame's"));
        set(false);
        assert!(!begin());
    }

    #[test]
    fn only_plain_dots_become_heads() {
        assert!(plain_style("minecraft:default"));
        assert!(!plain_style("minecraft:bowtie"));
    }
}
