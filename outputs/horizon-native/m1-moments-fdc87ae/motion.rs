// M1 Moments' view: the roll of a banking glide and the kick of a blast. Both only turn the
// picture. They step with the game's ticks and are read between them, so that the frame rate
// changes nothing and a paused game holds them still.

/// How hard a blast of `radius` is felt from `distance` blocks away, 0 to 1.
pub fn strength(distance: f64, radius: f32) -> f32 {
    if !(distance.is_finite() && radius.is_finite() && radius > 0.0) {
        return 0.0;
    }
    let reach = 2.0 * f64::from(radius.min(10.0)) + 4.0;
    (1.0 - distance / reach).clamp(0.0, 1.0) as f32
}

/// Which side of a view turned to `yaw` something at `(dx, dz)` from the player is on:
/// 1 right, -1 left.
pub fn side(yaw: f32, dx: f64, dz: f64) -> f32 {
    let yaw = f64::from(yaw).to_radians();
    // The view's right hand is (-cos, -sin) in (x, z).
    let along = -yaw.cos() * dx - yaw.sin() * dz;
    let away = dx.hypot(dz);
    if away > 1.0e-3 { (along / away) as f32 } else { 0.0 }
}

/// The steepest bank, in degrees.
pub const STEEPEST: f32 = 20.0;
/// Degrees of bank for each degree turned in a tick.
const LEAN: f32 = 2.2;
/// How much of what's left each of the two smoothing steps covers in a tick.
const EASE: f32 = 0.3;

/// The roll of a glide: positive leans right.
#[derive(Debug, Default)]
pub struct Bank {
    yaw: Option<f32>,
    middle: f32,
    before: f32,
    now: f32,
}

impl Bank {
    pub const fn new() -> Self {
        Self { yaw: None, middle: 0.0, before: 0.0, now: 0.0 }
    }

    /// One tick, with the view's `yaw` while gliding.
    pub fn tick(&mut self, gliding: Option<f32>) {
        let gliding = gliding.filter(|yaw| yaw.is_finite());
        let turned = match (self.yaw, gliding) {
            (Some(from), Some(to)) => (to - from + 180.0).rem_euclid(360.0) - 180.0,
            _ => 0.0,
        };
        self.yaw = gliding;
        let target = (turned * LEAN).clamp(-STEEPEST, STEEPEST);
        self.before = self.now;
        self.middle += (target - self.middle) * EASE;
        self.now += (self.middle - self.now) * EASE;
        if target == 0.0 && self.middle.abs() < 0.01 && self.now.abs() < 0.01 {
            (self.middle, self.now) = (0.0, 0.0);
        }
    }

    /// The roll `partial` of the way from the last tick to the next, in degrees.
    pub fn roll(&self, partial: f32) -> f32 {
        let partial = if partial.is_finite() { partial.clamp(0.0, 1.0) } else { 1.0 };
        self.before + (self.now - self.before) * partial
    }
}

/// How long a kick lasts, in ticks.
const KICK: f32 = 20.0;

/// The jolt of the last blast.
#[derive(Debug)]
pub struct Kick {
    strength: f32,
    side: f32,
    age: f32,
}

impl Kick {
    pub const fn new() -> Self {
        Self { strength: 0.0, side: 0.0, age: KICK }
    }

    pub fn blast(&mut self, strength: f32, side: f32) {
        if strength > self.strength * self.fade(self.age) {
            *self = Self { strength, side, age: 0.0 };
        }
    }

    pub fn tick(&mut self) {
        self.age = (self.age + 1.0).min(KICK);
    }

    fn fade(&self, age: f32) -> f32 {
        if age < KICK { (-age / 4.0).exp() } else { 0.0 }
    }

    /// The jolt's pitch and roll `partial` ticks past the last one, in degrees.
    pub fn turn(&self, partial: f32) -> Option<(f32, f32)> {
        let age = self.age + if partial.is_finite() { partial.clamp(0.0, 1.0) } else { 0.0 };
        if self.strength <= 0.0 || age >= KICK {
            return None;
        }
        let wave = self.strength * self.fade(age) * (age * 1.1).sin();
        // A push from the right tips the head to the left.
        Some((3.0 * wave, -1.5 * self.side * wave))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blast_fades_with_distance() {
        assert_eq!(strength(0.0, 4.0), 1.0);
        assert_eq!(strength(6.0, 4.0), 0.5);
        assert_eq!(strength(12.0, 4.0), 0.0);
        assert_eq!(strength(500.0, 4.0), 0.0);
        assert!(strength(6.0, 6.0) > strength(6.0, 3.0));
        for (d, r) in [(f64::NAN, 4.0), (1.0, f32::NAN), (1.0, 0.0), (1.0, -3.0)] {
            assert_eq!(strength(d, r), 0.0);
        }
        assert_eq!(strength(30.0, 1.0e9), 0.0);
    }

    #[test]
    fn sides_follow_the_view() {
        // Yaw 0 looks south (+z), with west (-x) to the right.
        assert!(side(0.0, -1.0, 0.0) > 0.99);
        assert!(side(0.0, 1.0, 0.0) < -0.99);
        assert!(side(0.0, 0.0, 5.0).abs() < 1.0e-6);
        // Yaw 90 looks west, with north (-z) to the right.
        assert!(side(90.0, 0.0, -1.0) > 0.99);
        assert_eq!(side(90.0, 0.0, 0.0), 0.0);
    }

    fn turning(bank: &mut Bank, step: f32, ticks: usize) {
        let mut yaw = bank.yaw.unwrap_or(0.0);
        for _ in 0..ticks {
            yaw += step;
            bank.tick(Some(yaw));
        }
    }

    #[test]
    fn a_glide_leans_into_the_turn_and_back() {
        let mut bank = Bank::new();
        turning(&mut bank, 4.0, 1);
        assert!(bank.now.abs() < 0.001, "the first tick only learns the yaw");
        turning(&mut bank, 4.0, 60);
        assert!((bank.now - 8.8).abs() < 0.1);
        turning(&mut bank, 0.0, 60);
        assert_eq!(bank.roll(1.0), 0.0);
        turning(&mut bank, -4.0, 60);
        assert!(bank.now < -8.0);
        for _ in 0..60 {
            bank.tick(None);
        }
        assert_eq!(bank.roll(0.5), 0.0);
    }

    #[test]
    fn a_bank_is_never_steep_or_sudden() {
        let mut bank = Bank::new();
        bank.tick(Some(0.0));
        let mut last = 0.0;
        for i in 0..200 {
            bank.tick(Some(if i % 37 < 20 { i as f32 * 95.0 } else { i as f32 * -60.0 }));
            assert!(bank.now.abs() <= STEEPEST);
            assert!((bank.now - last).abs() <= 6.0, "{last} to {}", bank.now);
            assert_eq!(bank.roll(0.0), last);
            last = bank.now;
        }
        bank.tick(Some(f32::NAN));
        assert!(bank.roll(f32::NAN).is_finite());
    }

    #[test]
    fn crossing_north_is_no_turn() {
        let mut bank = Bank::new();
        bank.tick(Some(179.0));
        bank.tick(Some(-179.0));
        assert!(bank.now > 0.0 && bank.now < 1.0);
    }

    #[test]
    fn a_kick_starts_and_ends_at_rest() {
        let mut kick = Kick::new();
        assert_eq!(kick.turn(0.5), None);
        kick.blast(1.0, 1.0);
        assert_eq!(kick.turn(0.0), Some((0.0, 0.0)));
        let mut most: f32 = 0.0;
        for _ in 0..20 {
            for step in 0..10 {
                if let Some((pitch, roll)) = kick.turn(step as f32 / 10.0) {
                    most = most.max(pitch.abs()).max(roll.abs());
                }
            }
            kick.tick();
        }
        assert!((1.5..3.0).contains(&most), "{most}");
        assert_eq!(kick.turn(0.0), None);
    }

    #[test]
    fn a_weaker_blast_leaves_a_kick_alone() {
        let mut kick = Kick::new();
        kick.blast(1.0, 1.0);
        kick.tick();
        kick.blast(0.3, -1.0);
        assert_eq!((kick.strength, kick.age), (1.0, 1.0));
        for _ in 0..10 {
            kick.tick();
        }
        kick.blast(0.3, -1.0);
        assert_eq!((kick.strength, kick.age), (0.3, 0.0));
    }
}
