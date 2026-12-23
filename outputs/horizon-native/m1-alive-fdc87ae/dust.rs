// M1 Alive's small particles: when and where dust hangs in caves, water splashes at a wave's
// front and leaves fly up behind a sprint. Each has a pace of its own, which caps how many of
// them can be alive at once.

/// The least ticks between two motes. The engine's motes live 100 ticks at most, so no more
/// than 20 hang in the air.
pub const DUST_PACE: u32 = 5;
/// The least ticks between two splashes, which live 40 ticks at most.
pub const SPLASH_PACE: u32 = 3;
/// The least ticks between two leaves, which fall for about 30 ticks.
pub const LEAF_PACE: u32 = 3;
/// The least ticks between two wash sounds, and how near the player a wave must be for one.
pub const WASH_PACE: u32 = 70;
pub const WASH_REACH: f64 = 12.0;

/// Lets something through once every so many ticks.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    rest: u32,
}

impl Pace {
    pub const fn new() -> Self {
        Self { rest: 0 }
    }

    pub fn tick(&mut self) {
        self.rest = self.rest.saturating_sub(1);
    }

    pub fn ready(&self) -> bool {
        self.rest == 0
    }

    pub fn spend(&mut self, ticks: u32) {
        self.rest = ticks;
    }
}

/// A place for a mote around `eye`: near enough to be seen by a torch, and not in the face.
pub fn mote(eye: [f64; 3], roll: &mut impl FnMut() -> f64) -> [f64; 3] {
    let turn = roll() * std::f64::consts::TAU;
    let away = 1.6 + 6.0 * roll();
    [eye[0] + turn.cos() * away, eye[1] - 1.5 + 3.5 * roll(), eye[2] + turn.sin() * away]
}

/// A place for a leaf behind feet that run toward `yaw`.
pub fn leaf(feet: [f64; 3], yaw: f32, roll: &mut impl FnMut() -> f64) -> [f64; 3] {
    let yaw = f64::from(yaw).to_radians();
    let (x, z) = (-yaw.sin(), yaw.cos());
    let (behind, side) = (0.1 + 0.5 * roll(), roll() - 0.5);
    [
        feet[0] - x * behind - z * side,
        feet[1] + 0.2 + 0.45 * roll(),
        feet[2] - z * behind + x * side,
    ]
}

/// A colour (0xRRGGBB) as a particle takes it, a little lighter or darker by `roll`.
pub fn tint(rgb: u32, roll: f64) -> [f32; 4] {
    let shade = 0.8 + 0.2 * roll as f32;
    let part = |shift: u32| (rgb >> shift & 255) as f32 / 255.0 * shade;
    [part(16), part(8), part(0), 1.0]
}

/// The most motes in the air.
pub const MOTES: usize = 20;

/// A speck that hangs in the air and catches the light where it is.
#[derive(Clone, Copy, Debug)]
pub struct Mote {
    at: [f64; 3],
    pub light: (u8, u8),
    phase: f64,
    age: f64,
    life: f64,
}

/// The motes near the player, in a fixed number of places.
#[derive(Debug)]
pub struct Motes {
    places: [Option<Mote>; MOTES],
}

impl Motes {
    pub const fn new() -> Self {
        Self { places: [None; MOTES] }
    }

    pub fn is_empty(&self) -> bool {
        self.places.iter().all(Option::is_none)
    }

    pub fn tick(&mut self) {
        for place in &mut self.places {
            if let Some(mote) = place {
                mote.age += 1.0;
                if mote.age >= mote.life {
                    *place = None;
                }
            }
        }
    }

    /// Nothing when every place is taken.
    pub fn add(&mut self, at: [f64; 3], light: (u8, u8), roll: &mut impl FnMut() -> f64) {
        if let Some(place) = self.places.iter_mut().find(|place| place.is_none()) {
            let (phase, life) = (roll() * 100.0, 80.0 + 60.0 * roll());
            *place = Some(Mote { at, light, phase, age: 0.0, life });
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Mote> {
        self.places.iter().flatten()
    }
}

impl Mote {
    /// Where it is and how strong, 0 to 1: it drifts, sinks a little, and turns in the light.
    pub fn show(&self, partial: f64) -> ([f64; 3], f64) {
        let age = self.age + partial;
        let turn = age * 0.03 + self.phase;
        let at = [
            self.at[0] + 0.22 * turn.sin(),
            self.at[1] - 0.003 * age + 0.06 * (turn * 1.7).sin(),
            self.at[2] + 0.22 * (turn * 0.8).cos(),
        ];
        let ends = (age / 20.0).min((self.life - age) / 25.0).clamp(0.0, 1.0);
        (at, ends * (0.65 + 0.35 * (turn * 3.1).sin()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rolls(seed: u32) -> impl FnMut() -> f64 {
        let mut s = seed;
        move || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            f64::from(s) / f64::from(u32::MAX)
        }
    }

    #[test]
    fn a_pace_caps_what_comes_through() {
        let mut pace = Pace::new();
        let mut count = 0;
        for _ in 0..100 {
            pace.tick();
            if pace.ready() {
                pace.spend(DUST_PACE);
                count += 1;
            }
        }
        // As many as can be alive: the engine's motes are gone after 100 ticks.
        assert_eq!(count, 20);
    }

    #[test]
    fn motes_are_near_but_not_in_the_face() {
        let (eye, mut roll) = ([10.0, -20.0, 5.0], rolls(1));
        for _ in 0..1000 {
            let at = mote(eye, &mut roll);
            let away = (at[0] - eye[0]).hypot(at[2] - eye[2]);
            assert!((1.6..=7.7).contains(&away));
            assert!((-1.5..=2.0).contains(&(at[1] - eye[1])));
        }
    }

    #[test]
    fn leaves_come_up_behind_the_runner() {
        let mut roll = rolls(2);
        for _ in 0..1000 {
            // Yaw 0 runs to +z, yaw 90 to -x.
            let at = leaf([0.0; 3], 0.0, &mut roll);
            assert!(at[2] < 0.0 && at[0].abs() <= 0.5 && (0.2..=0.65).contains(&at[1]));
            assert!(leaf([0.0; 3], 90.0, &mut roll)[0] > 0.0);
        }
    }

    #[test]
    fn a_tint_keeps_its_channels() {
        assert_eq!(tint(0xFF_8000, 1.0), [1.0, 128.0 / 255.0, 0.0, 1.0]);
        assert!(tint(0xFF_FFFF, 0.0)[0] < 0.81);
    }

    #[test]
    fn motes_drift_fade_and_go() {
        let (mut motes, mut roll) = (Motes::new(), rolls(3));
        for _ in 0..MOTES + 5 {
            motes.add([0.0; 3], (8, 0), &mut roll);
        }
        assert_eq!(motes.iter().count(), MOTES);
        assert!(motes.iter().all(|m| m.show(0.0).1 == 0.0), "they fade in");
        let mut most: f64 = 0.0;
        for _ in 0..140 {
            for m in motes.iter() {
                let (was, now) = (m.show(0.0), m.show(1.0));
                assert!((0.0..=1.0).contains(&now.1) && (now.1 - was.1).abs() < 0.12);
                assert!(now.0.iter().all(|v| v.abs() < 1.0));
                most = most.max(now.1);
            }
            motes.tick();
        }
        assert!(most > 0.6 && motes.is_empty());
    }
}
