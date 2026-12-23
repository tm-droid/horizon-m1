// The camera easing up a step: which ticks were a step up, and how far the view lags behind the
// player's own height. No engine types.

/// How long a step takes, in ticks: 100 ms. The game itself takes one tick.
pub const EASE_TICKS: f64 = 2.0;
/// The highest rise that counts as a step, in blocks.
pub const MAX_STEP: f64 = 1.0;
/// Below this a rise is rounding, not a step.
const MIN_STEP: f64 = 0.01;
/// The player is somewhere else (a teleport) when further than this from where it was, in blocks.
const ELSEWHERE: f64 = 1.0;

/// The player's own movement in one client tick, without what pushed or teleported it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub on_ground: bool,
    /// On foot: not flying, gliding, swimming, climbing, riding or lying down.
    pub walking: bool,
}

struct Step {
    age: u32,
    height: f64,
}

pub struct Steps {
    last: Option<Tick>,
    active: Vec<Step>,
}

impl Steps {
    pub const fn new() -> Self {
        Self { last: None, active: Vec::new() }
    }
    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    /// The client tick that just ended; `None` without a player or with the feature off.
    pub fn tick(&mut self, now: Option<Tick>) {
        // The player did not tick (paused, its chunk still loading) in the middle of a rise: the
        // camera is still between the same two heights, so the step must not age either.
        if now.is_some_and(|now| self.last == Some(now) && now.from != now.to) {
            return;
        }
        for step in &mut self.active {
            step.age += 1;
        }
        self.active.retain(|s| f64::from(s.age) < EASE_TICKS);
        let last = std::mem::replace(&mut self.last, now);
        let (Some(last), Some(now)) = (last, now) else {
            self.active.clear();
            return;
        };
        // The player did not tick (paused, its chunk still loading): not the same step again.
        if last == now {
            return;
        }
        if !now.walking || far(last.to, now.from) {
            self.active.clear();
            return;
        }
        if let Some(height) = step_height(&last, &now) {
            self.active.push(Step { age: 0, height });
        }
    }

    /// What to add to the camera's height `partial` ticks past the last tick, with the player at
    /// `player` and its eyes `eye` blocks up: never above its own height, and never so far below
    /// that the view of a small player sinks into the step.
    pub fn offset(&self, partial: f64, player: [f64; 3], eye: f64) -> f64 {
        if self.last.is_none_or(|last| far(last.to, player)) {
            return 0.0;
        }
        let lag: f64 =
            self.active.iter().map(|s| s.height * step_curve(f64::from(s.age) + partial)).sum();
        lag.clamp(-MAX_STEP.min(eye * 0.5).max(0.0), 0.0)
    }
}

/// How far the eased step is behind the game's own rise `ticks` after it began, as a part of the
/// step's height: the game rises evenly over the first tick.
pub fn step_curve(ticks: f64) -> f64 {
    let t = (ticks / EASE_TICKS).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t) - ticks.clamp(0.0, 1.0)
}

/// The height of the step `now` went up, if it did: on the ground before and after, so neither a
/// jump, a fall nor a landing is one.
pub fn step_height(last: &Tick, now: &Tick) -> Option<f64> {
    let rise = now.to[1] - now.from[1];
    let on_foot = last.on_ground && now.on_ground && last.walking && now.walking;
    // The slack is for the rounding of a full block's step at large heights.
    (on_foot && rise > MIN_STEP && rise <= MAX_STEP + 1e-6).then_some(rise.min(MAX_STEP))
}

fn far(a: [f64; 3], b: [f64; 3]) -> bool {
    let squared: f64 = (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum();
    squared > ELSEWHERE * ELSEWHERE
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: f64 = 1.62;

    fn walk(x: f64, from_y: f64, to_y: f64) -> Tick {
        Tick {
            from: [x, from_y, 0.0],
            to: [x + 0.2, to_y, 0.0],
            on_ground: true,
            walking: true,
        }
    }

    fn after(ticks: &[Tick]) -> Steps {
        let mut steps = Steps::new();
        for tick in ticks {
            steps.tick(Some(*tick));
        }
        steps
    }

    /// The height the camera shows, above the step's bottom.
    fn shown(steps: &Steps, tick: &Tick, partial: f64) -> f64 {
        let y = tick.from[1] + (tick.to[1] - tick.from[1]) * partial;
        y + steps.offset(partial, tick.to, EYE)
    }

    #[test]
    fn a_step_rises_smoothly_over_two_ticks() {
        let up = walk(0.2, 64.0, 64.5);
        let mut steps = after(&[walk(0.0, 64.0, 64.0), up]);
        assert!(!steps.is_empty());
        let mut last = shown(&steps, &up, 0.0);
        assert!((last - 64.0).abs() < 1e-9);
        for i in 1..=10 {
            let y = shown(&steps, &up, f64::from(i) / 10.0);
            assert!(y >= last && y - last < 0.05, "{last} to {y}");
            last = y;
        }
        let flat = walk(0.4, 64.5, 64.5);
        steps.tick(Some(flat));
        assert!((shown(&steps, &flat, 0.0) - last).abs() < 1e-9);
        assert!((shown(&steps, &flat, 1.0) - 64.5).abs() < 1e-9);
        steps.tick(Some(walk(0.6, 64.5, 64.5)));
        assert!(steps.is_empty());
    }

    #[test]
    fn stairs_never_jump_between_ticks() {
        let ticks: Vec<Tick> = (0..8)
            .map(|i| {
                let n = f64::from(i);
                walk(n * 0.2, 64.0 + (n / 2.0).floor() * 0.5, 64.0 + ((n + 1.0) / 2.0).floor() * 0.5)
            })
            .collect();
        let mut steps = Steps::new();
        let mut last: Option<f64> = None;
        for tick in &ticks {
            steps.tick(Some(*tick));
            let start = shown(&steps, tick, 0.0);
            if let Some(last) = last {
                assert!((start - last).abs() < 1e-9);
            }
            last = Some(shown(&steps, tick, 1.0));
        }
    }

    #[test]
    fn jumps_falls_and_landings_are_not_steps() {
        let ground = walk(0.0, 64.0, 64.0);
        let jump = Tick { on_ground: false, ..walk(0.2, 64.0, 64.42) };
        let land = walk(0.4, 64.42, 65.0);
        let fall = Tick { on_ground: false, ..walk(0.2, 64.0, 63.9) };
        assert_eq!(step_height(&ground, &jump), None);
        assert_eq!(step_height(&jump, &land), None);
        assert_eq!(step_height(&ground, &fall), None);
        assert_eq!(step_height(&ground, &walk(0.2, 64.0, 63.5)), None);
    }

    #[test]
    fn only_rises_up_to_a_block_count() {
        let ground = walk(0.0, 64.0, 64.0);
        assert_eq!(step_height(&ground, &walk(0.2, 64.0, 65.0)), Some(1.0));
        assert_eq!(step_height(&ground, &walk(0.2, 64.0, 65.25)), None);
        assert_eq!(step_height(&ground, &walk(0.2, 64.0, 64.001)), None);
    }

    #[test]
    fn a_push_between_ticks_is_not_a_step() {
        // A piston lifts the player before it moves: its own tick starts higher and is flat.
        assert!(after(&[walk(0.0, 64.0, 64.0), walk(0.2, 64.5, 64.5)]).is_empty());
    }

    #[test]
    fn leaving_the_ground_on_wings_or_a_vehicle_ends_the_easing() {
        let mut steps = after(&[walk(0.0, 64.0, 64.0), walk(0.2, 64.0, 65.0)]);
        assert!(!steps.is_empty());
        steps.tick(Some(Tick { walking: false, ..walk(0.4, 65.0, 65.0) }));
        assert!(steps.is_empty());
    }

    #[test]
    fn a_teleport_ends_the_easing_at_once() {
        let mut steps = after(&[walk(0.0, 64.0, 64.0), walk(0.2, 64.0, 65.0)]);
        assert!(steps.offset(1.0, [0.4, 65.0, 0.0], EYE) < -0.4);
        assert_eq!(steps.offset(1.0, [900.0, 80.0, 0.0], EYE), 0.0);
        steps.tick(Some(walk(900.0, 80.0, 80.0)));
        assert!(steps.is_empty());
    }

    #[test]
    fn a_tick_the_player_missed_does_not_repeat_the_step() {
        let up = walk(0.2, 64.0, 65.0);
        let mut steps = after(&[walk(0.0, 64.0, 64.0), up]);
        let before = shown(&steps, &up, 0.1);
        steps.tick(Some(up));
        steps.tick(Some(up));
        assert_eq!(shown(&steps, &up, 0.1), before);
        steps.tick(Some(walk(0.4, 65.0, 65.0)));
        steps.tick(Some(walk(0.6, 65.0, 65.0)));
        assert!(steps.is_empty());
    }

    #[test]
    fn the_lag_stays_below_a_block_and_clear_of_small_eyes() {
        let ticks = [walk(0.0, 64.0, 64.0), walk(0.2, 64.0, 65.0), walk(0.4, 65.0, 66.0)];
        let steps = after(&ticks);
        for i in 0..=10 {
            let partial = f64::from(i) / 10.0;
            let lag = steps.offset(partial, [0.6, 66.0, 0.0], EYE);
            assert!((-MAX_STEP..=0.0).contains(&lag), "{lag}");
            assert!(steps.offset(partial, [0.6, 66.0, 0.0], 0.1) >= -0.05);
        }
    }
}
