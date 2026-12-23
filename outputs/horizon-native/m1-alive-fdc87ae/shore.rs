// M1 Alive's shore waves: where beaches meet the sea near the player, and where each wave's foam
// lies. Edges are found a row at a time, one row a tick; foam is a few flat strips for each.

/// How far edges are looked for, in blocks either way.
pub const RADIUS: i32 = 24;
const SPAN: i32 = RADIUS * 2 + 1;
/// The most edges kept, and the most strips each draws.
pub const MOST: usize = 64;
pub const STRIPS: usize = 8;
/// Nearer than this an edge's foam is in four pieces, and beyond in two.
const NEAR: f64 = 14.0;
/// Ticks from one wave to the next.
const PERIOD: f64 = 130.0;
/// The part of a wave that comes in; the rest runs back out.
const RISE: f64 = 0.45;
/// Heights of still water and of a beach over the block's foot, with room above both for the
/// depth test.
const WATER: f64 = 8.0 / 9.0 + 0.03;
const BEACH: f64 = 1.0 + 0.01;

/// The ground in one column at the sea's height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// Still water under air.
    Water,
    /// Sand or gravel under air.
    Beach,
    Other,
}

/// From a beach block to the water beside it.
pub const SIDES: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];

/// One side of a beach block with the sea against it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    /// The beach block.
    pub at: [i32; 3],
    /// Which of `SIDES` the water is on.
    pub side: usize,
    /// There is water for two blocks out.
    pub open: bool,
    /// The light on it, (block, sky).
    pub light: (u8, u8),
}

/// Foam lying flat: a box without height, and its strength from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub alpha: f32,
}

/// Where a wave's front is: blocks past the edge, onto the beach when positive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Front {
    pub reach: f64,
    pub alpha: f64,
    wave: f64,
}

impl Edge {
    /// The middle of the edge.
    pub fn middle(&self) -> [f64; 3] {
        let [dx, dz] = SIDES[self.side].map(f64::from);
        let [x, y, z] = self.at.map(f64::from);
        [x + 0.5 + dx * 0.5, y + 1.0, z + 0.5 + dz * 0.5]
    }

    /// The wave at the middle of this edge at `time`, in ticks.
    pub fn front(&self, time: f64) -> Front {
        self.front_at(time, 0.5)
    }

    /// The wave at `along` of this edge. It bends along the coast without a break from one edge
    /// to the next, and some waves come further up than others.
    fn front_at(&self, time: f64, along: f64) -> Front {
        let side = SIDES[self.side];
        let part = |axis: usize, d: i32| {
            f64::from(self.at[axis]) + if d == 0 { along } else { 0.5 }
        };
        let (x, z) = (part(0, side[0]), part(2, side[1]));
        let turn = time / PERIOD + 0.16 * (x * 0.11 + z * 0.07).sin() + 0.1 * (z * 0.19).cos();
        let (wave, u) = (turn.floor(), turn.rem_euclid(1.0));
        let top = 0.45 + 0.27 * (x * 0.37 + z * 0.41 + wave * 2.4).sin();
        let from = if self.open { -1.7 } else { -0.8 };
        if u < RISE {
            let t = u / RISE;
            let ease = 1.0 - (1.0 - t) * (1.0 - t);
            Front { reach: from + (top - from) * ease, alpha: (t * 3.0).min(1.0), wave }
        } else {
            let t = (u - RISE) / (1.0 - RISE);
            Front { reach: top - (top + 0.35) * t * t, alpha: 1.0 - t, wave }
        }
    }

    /// Whether the wave passes from the water onto the beach in the tick up to `time`.
    pub fn lands(&self, time: f64) -> bool {
        self.front(time - 1.0).reach < 0.0 && self.front(time).reach >= 0.0
    }

    /// The foam at `time`, seen from `eye`: a bright line at the front, and behind it a thin
    /// sheet on the beach or a fainter line on the water.
    pub fn foam(&self, time: f64, eye: [f64; 3], mut out: impl FnMut(Strip)) {
        let middle = self.middle();
        let away = (middle[0] - eye[0]).hypot(middle[2] - eye[2]);
        let edge = f64::from(RADIUS);
        let fade = ((edge - away) / 6.0).clamp(0.0, 1.0);
        let pieces = if away < NEAR { 4 } else { 2 };
        for piece in 0..pieces {
            let length = 1.0 / f64::from(pieces);
            let along = f64::from(piece) * length;
            let front = self.front_at(time, along + length * 0.5);
            let alpha = front.alpha * fade;
            if alpha <= 0.02 {
                continue;
            }
            // Edges by whole texture pixels, as everything else here has them.
            let reach = ((front.reach - self.ripple(along + length * 0.5, front.wave)) * 16.0)
                .round()
                / 16.0;
            let thick = (1.0 + self.pick(piece, front.wave)).min(3.0) / 16.0;
            let span = [along, along + length];
            out(self.strip([reach - thick, reach], span, 0.72 * alpha));
            let behind = reach - thick;
            if behind > 0.0 {
                out(self.strip([0.0, behind], span, 0.24 * alpha));
            } else {
                // What the front leaves on the water, wider and fainter.
                let back = behind.min(-0.02);
                out(self.strip([back - 0.25, back], span, 0.2 * alpha));
            }
        }
    }

    /// How far the front lags at `along` of this edge, 0 to 0.45 blocks: smooth along the coast
    /// and different for each wave.
    fn ripple(&self, along: f64, wave: f64) -> f64 {
        let axis = if SIDES[self.side][0] == 0 { 0 } else { 2 };
        let at = f64::from(self.at[axis]) + along;
        0.225 + 0.15 * (at * 1.3 + wave * 2.1).sin() + 0.075 * (at * 2.9 - wave * 1.7).sin()
    }

    /// 0, 1, 2 or 3, the same every time for the same piece and wave.
    fn pick(&self, piece: u32, wave: f64) -> f64 {
        let mut h = (self.at[0] as u32).wrapping_mul(0x9E37_79B1)
            ^ (self.at[2] as u32).wrapping_mul(0x85EB_CA77)
            ^ (wave as i64 as u32).wrapping_mul(0xC2B2_AE3D)
            ^ (piece + 4 * self.side as u32).wrapping_mul(0x27D4_EB2F);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        f64::from((h >> 13) & 3)
    }

    /// A strip from `across[0]` to `across[1]` past the edge, over `along` of its length.
    fn strip(&self, across: [f64; 2], along: [f64; 2], alpha: f64) -> Strip {
        let [dx, dz] = SIDES[self.side];
        let middle = self.middle();
        let foot = f64::from(self.at[1]);
        let y = foot + if across[1] > 0.0 { BEACH } else { WATER };
        // `SIDES` points at the water, so onto the beach is against it.
        let mut min = [0.0, y, 0.0];
        let mut max = [0.0, y, 0.0];
        for (axis, d) in [(0, dx), (2, dz)] {
            let (a, b) = if d == 0 {
                let start = f64::from(self.at[axis]);
                (start + along[0], start + along[1])
            } else {
                let d = f64::from(d);
                (middle[axis] - d * across[0], middle[axis] - d * across[1])
            };
            (min[axis], max[axis]) = (a.min(b), a.max(b));
        }
        Strip { min, max, alpha: alpha as f32 }
    }
}

/// The edges near the player.
#[derive(Debug)]
pub struct Shore {
    edges: Vec<Edge>,
    row: i32,
}

impl Shore {
    pub const fn new() -> Self {
        Self { edges: Vec::new(), row: 0 }
    }

    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// Looks at the next row of columns around `center` (x, z), at height `y`. `look` tells what
    /// a column holds, and `light` gives the light over one, or none where no wave belongs.
    pub fn scan(
        &mut self,
        center: [i32; 2],
        y: i32,
        look: impl Fn(i32, i32) -> Ground,
        light: impl Fn(i32, i32) -> Option<(u8, u8)>,
    ) {
        self.row = (self.row + 1) % SPAN;
        // The one row in reach that is this one of every `SPAN`, wherever the player goes.
        let z = center[1] - RADIUS + (self.row - (center[1] - RADIUS)).rem_euclid(SPAN);
        let far = |e: &Edge| (e.at[0] - center[0]).pow(2) + (e.at[2] - center[1]).pow(2);
        let reach = RADIUS * RADIUS;
        self.edges.retain(|e| e.at[2] != z && e.at[1] == y && far(e) <= reach);
        for x in center[0] - RADIUS..=center[0] + RADIUS {
            if look(x, z) != Ground::Beach {
                continue;
            }
            for (side, [dx, dz]) in SIDES.into_iter().enumerate() {
                if look(x + dx, z + dz) != Ground::Water {
                    continue;
                }
                let Some(light) = light(x, z) else {
                    break;
                };
                let open = look(x + 2 * dx, z + 2 * dz) == Ground::Water;
                let edge = Edge { at: [x, y, z], side, open, light };
                if far(&edge) > reach {
                    break;
                }
                if self.edges.len() < MOST {
                    self.edges.push(edge);
                } else if let Some(last) = self.edges.iter_mut().max_by_key(|e| far(e))
                    && far(last) > far(&edge)
                {
                    *last = edge;
                }
            }
        }
    }
}

/// Whether something at `at` may be in a view from `eye` that looks along `yaw` and `pitch`:
/// false only when it is behind the viewer, with two blocks to spare.
pub fn ahead(at: [f64; 3], eye: [f64; 3], yaw: f32, pitch: f32) -> bool {
    let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    let look = [-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()];
    (0..3).map(|i| (at[i] - eye[i]) * look[i]).sum::<f64>() > -2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: [f64; 3] = [0.5, 64.6, 0.5];

    /// A straight coast: beach up to x = 3, then the sea.
    fn coast(x: i32, _: i32) -> Ground {
        if x <= 3 { Ground::Beach } else { Ground::Water }
    }

    fn swept(center: [i32; 2], look: impl Fn(i32, i32) -> Ground) -> Shore {
        let mut shore = Shore::new();
        for _ in 0..SPAN {
            shore.scan(center, 62, &look, |_, _| Some((0, 15)));
        }
        shore
    }

    fn strips(edge: &Edge, time: f64) -> Vec<Strip> {
        let mut out = Vec::new();
        edge.foam(time, EYE, |s| out.push(s));
        out
    }

    #[test]
    fn a_sweep_finds_the_coast_once() {
        let shore = swept([0, 0], coast);
        assert!((45..=49).contains(&shore.edges().len()), "{}", shore.edges().len());
        assert!(shore.edges().iter().all(|e| e.at[0] == 3 && e.side == 0 && e.open));
        let mut rows: Vec<_> = shore.edges().iter().map(|e| e.at[2]).collect();
        rows.sort();
        rows.dedup();
        assert_eq!(rows.len(), shore.edges().len());
    }

    #[test]
    fn a_second_sweep_changes_nothing_and_a_move_drops_the_old() {
        let mut shore = swept([0, 0], coast);
        let count = shore.edges().len();
        for _ in 0..SPAN {
            shore.scan([0, 0], 62, coast, |_, _| Some((0, 15)));
        }
        assert_eq!(shore.edges().len(), count);
        for _ in 0..SPAN {
            shore.scan([0, -500], 62, coast, |_, _| Some((0, 15)));
        }
        assert_eq!(shore.edges().len(), count);
        assert!(shore.edges().iter().all(|e| (e.at[2] + 500).abs() <= RADIUS));
        shore.scan([5000, 0], 62, |_, _| Ground::Other, |_, _| None);
        assert!(shore.edges().is_empty());
    }

    #[test]
    fn no_waves_without_sea_or_away_from_its_biomes() {
        assert!(swept([0, 0], |_, _| Ground::Beach).edges().is_empty());
        assert!(swept([0, 0], |_, _| Ground::Water).edges().is_empty());
        let mut shore = Shore::new();
        for _ in 0..SPAN {
            shore.scan([0, 0], 62, coast, |_, _| None);
        }
        assert!(shore.edges().is_empty());
    }

    #[test]
    fn the_nearest_edges_win_when_there_are_too_many() {
        let board = |x: i32, z: i32| {
            if (x + z) & 1 == 0 { Ground::Beach } else { Ground::Water }
        };
        let shore = swept([0, 0], board);
        assert_eq!(shore.edges().len(), MOST);
        let far = shore.edges().iter().map(|e| e.at[0].pow(2) + e.at[2].pow(2)).max();
        assert!(far < Some(100), "{far:?}");
        assert!(shore.edges().iter().all(|e| !e.open));
    }

    #[test]
    fn a_wave_comes_in_goes_out_and_never_jumps_while_seen() {
        for edge in swept([0, 0], coast).edges() {
            let (mut high, mut low, mut landed) = (f64::MIN, f64::MAX, 0);
            for tick in 1..=1300 {
                let (was, is) = (edge.front(f64::from(tick - 1)), edge.front(f64::from(tick)));
                high = high.max(is.reach);
                low = low.min(is.reach);
                landed += usize::from(edge.lands(f64::from(tick)));
                assert!((0.0..=1.0).contains(&is.alpha));
                assert!(is.reach < 1.0 && is.reach > -1.8);
                assert!((is.reach - was.reach).abs() < 0.12 || is.alpha + was.alpha < 0.12);
                assert!((is.alpha - was.alpha).abs() < 0.06);
            }
            assert!(high > 0.15 && low < -1.2, "{high} {low}");
            assert_eq!(landed, 10);
        }
    }

    #[test]
    fn foam_lies_flat_near_its_edge_and_within_its_cap() {
        for side in 0..4 {
            let edge = Edge { at: [-6, 62, 4], side, open: true, light: (0, 15) };
            let middle = edge.middle();
            let mut seen = 0;
            for tick in 0..260 {
                let strips = strips(&edge, f64::from(tick));
                assert!(strips.len() <= STRIPS);
                seen += strips.len();
                for s in strips {
                    assert!(s.min[1] == s.max[1] && (s.min[1] - 63.0).abs() < 0.1);
                    assert!(s.min[0] < s.max[0] && s.min[2] < s.max[2], "{s:?}");
                    assert!(s.alpha > 0.0 && s.alpha <= 0.8);
                    for axis in [0, 2] {
                        assert!((s.min[axis] - middle[axis]).abs() < 3.0);
                        assert!((s.max[axis] - middle[axis]).abs() < 3.0);
                    }
                }
            }
            assert!(seen > 260);
        }
    }

    #[test]
    fn foam_on_the_beach_is_on_the_beach_side() {
        // Water at +x: the beach block spans 3 to 4.
        let edge = Edge { at: [3, 62, 0], side: 0, open: true, light: (0, 15) };
        for tick in 0..130 {
            for s in strips(&edge, f64::from(tick)) {
                if s.min[1] > 63.0 {
                    assert!(s.min[0] >= 3.0 && s.max[0] <= 4.13, "{s:?}");
                } else {
                    assert!(s.min[0] >= 4.0, "{s:?}");
                }
            }
        }
    }

    #[test]
    fn far_foam_fades_out() {
        let edge = Edge { at: [0, 62, 24], side: 0, open: true, light: (0, 15) };
        assert!((0..130).all(|t| strips(&edge, f64::from(t)).is_empty()));
    }

    #[test]
    fn only_what_is_behind_the_viewer_is_left_out() {
        // Yaw 0 looks to +z.
        assert!(ahead([0.0, 63.0, 10.0], EYE, 0.0, 0.0));
        assert!(!ahead([0.0, 63.0, -10.0], EYE, 0.0, 0.0));
        assert!(ahead([0.0, 63.0, -10.0], EYE, 180.0, 0.0));
        assert!(ahead([-10.0, 63.0, 0.0], EYE, 90.0, 0.0));
        assert!(ahead([0.0, 63.0, 0.0], EYE, 0.0, 0.0));
        assert!(ahead([0.0, 63.0, -1.0], EYE, 0.0, 90.0));
    }
}
