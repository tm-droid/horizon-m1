// M1 Handy in the item tooltips' own file: the grid of a whole bundle and how full it is.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(false);

pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Vanilla's cell, and the width of its four columns and of the bar.
const CELL: f32 = 24.0;
pub const VANILLA_WIDTH: f32 = 96.0;
/// The most rows whose tooltip still fits the smallest GUI, 240 pixels high: with the bar alone
/// under four columns, and with the spacer that widens the others.
const ROWS: usize = 8;
const NARROW: usize = 7 * 4;

/// Cells for a bundle's stacks, filled as vanilla's: from the bottom right, last stack first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    columns: usize,
    rows: usize,
    /// How many of the first stacks are shown. The others are a `+N` in cell 0: only a bundle
    /// made with commands or mods has any.
    pub shown: usize,
}

impl Grid {
    /// `wide` says that the tooltip can be made wider than vanilla's.
    pub fn of(stacks: usize, wide: bool) -> Self {
        let columns = match stacks {
            _ if stacks <= NARROW || !wide => 4,
            _ if stacks <= 9 * ROWS => 9,
            _ => 12,
        };
        let room = if columns == 4 { NARROW } else { columns * ROWS };
        let shown = if stacks > room { room - 1 } else { stacks };
        Self { columns, rows: stacks.min(room).div_ceil(columns), shown }
    }
    pub fn width(self) -> f32 {
        self.columns as f32 * CELL
    }
    pub fn height(self) -> f32 {
        self.rows as f32 * CELL
    }
    /// The corner of cell `cell`, counted from the bottom right.
    pub fn at(self, cell: usize) -> [f32; 2] {
        [
            self.width() - (cell % self.columns + 1) as f32 * CELL,
            self.height() - (cell / self.columns + 1) as f32 * CELL,
        ]
    }
}

static LABELS: LazyLock<Vec<String>> =
    LazyLock::new(|| (0..=64).map(|used| format!("{used}/64")).collect());

/// How full a bundle is, in the space of an ordinary item. `weight` is out of 1. An odd weight
/// is rounded down, but never to an empty or a full bundle that is neither.
pub fn label(weight: f32, full: bool) -> &'static str {
    let used = if weight > 1.0 {
        // Only commands make one.
        return "64+/64";
    } else if full {
        64
    } else {
        ((weight * 64.0 + 0.001) as usize).clamp(1, 63)
    };
    LABELS.get(used).map_or("", String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_read_as_sixty_fourths() {
        assert_eq!(label(37.0 / 64.0, false), "37/64");
        assert_eq!(label(1.0, true), "64/64");
        assert_eq!(label(1.25, true), "64+/64");
        // A 99-stack's items weigh less than one.
        assert_eq!(label(1.0 / 99.0, false), "1/64");
        assert_eq!(label(98.0 / 99.0, false), "63/64");
        assert_eq!(label(f32::NAN, false), "1/64");
        for used in 1..64 {
            assert_eq!(label(used as f32 / 64.0, false), format!("{used}/64"));
        }
    }

    #[test]
    fn a_small_bundle_keeps_vanillas_columns() {
        let grid = Grid::of(13, true);
        assert_eq!([grid.width(), grid.height()], [VANILLA_WIDTH, 96.0]);
        assert_eq!(grid.at(0), [72.0, 72.0]);
        assert_eq!(grid.at(3), [0.0, 72.0]);
        assert_eq!(grid.at(12), [72.0, 0.0]);
        assert_eq!(Grid::of(28, true).height(), 168.0);
    }

    #[test]
    fn the_largest_bundle_fits_the_smallest_screen() {
        let grid = Grid::of(64, true);
        assert_eq!([grid.width(), grid.height()], [216.0, 192.0]);
        assert_eq!(grid.at(63), [216.0 - 24.0, 0.0]);
        assert_eq!(Grid::of(64, true).shown, 64);
        // 99 single items of 99 to a stack are the most that weigh one bundle.
        let grid = Grid::of(99, true);
        assert_eq!([grid.width(), grid.height()], [288.0, 192.0]);
        assert_eq!(grid.shown, 95);
        let grid = Grid::of(64, false);
        assert_eq!([grid.width(), grid.height()], [VANILLA_WIDTH, 168.0]);
        assert_eq!(grid.shown, 27);
    }

    #[test]
    fn every_cell_is_inside_and_its_own() {
        for stacks in 1..=96 {
            let grid = Grid::of(stacks, true);
            assert_eq!(grid.shown, stacks);
            let mut cells: Vec<[u32; 2]> =
                (0..stacks).map(|cell| grid.at(cell).map(|v| v as u32)).collect();
            for cell in 0..stacks {
                let [x, y] = grid.at(cell);
                assert!(x >= 0.0 && y >= 0.0 && x < grid.width() && y < grid.height());
            }
            cells.sort_unstable();
            cells.dedup();
            assert_eq!(cells.len(), stacks);
        }
    }
}
