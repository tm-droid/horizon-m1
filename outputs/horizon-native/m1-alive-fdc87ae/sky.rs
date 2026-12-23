// M1 Alive's sky: a flock of birds that crosses far off by day, and shooting stars at night. Both
// are a handful of lines in the world, worked out anew for each frame from a few numbers.

/// The most birds in a flock, and the lines each is drawn with.
pub const FLOCK: usize = 9;
pub const BIRD_LINES: usize = 5;
/// The pieces of a shooting star's tail.
pub const TAIL: usize = 6;
/// How far off a flock comes into view and is lost again, in blocks over the ground.
const SIGHT: f64 = 150.0;
/// A bird's size, against a wing span of 2.8 blocks: seen from the ground, true sizes are specks.
const SIZE: f64 = 1.9;
/// Blocks a tick.
const SPEED: f64 = 0.33;
/// Ticks a flock takes to fade when the weather turns.
const LEAVE: f64 = 50.0;
/// Ticks between flocks and between shooting stars: at least, and at most so many more.
const BIRD_WAIT: [f64; 2] = [1200.0, 2400.0];
const STAR_WAIT: [f64; 2] = [1500.0, 4000.0];
/// The wait with the test switch.
const TEST_WAIT: u32 = 40;

const BIRD: u32 = 0x2A_2E35;
const STAR: u32 = 0xF2_F6FF;

/// A line in the world, `width` pixels wide, its colour ARGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub color: u32,
    pub width: f32,
}

/// Who looks at the sky.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub at: [f64; 3],
    pub yaw: f32,
    /// Pixels that one block takes up, one block away.
    pub pixels: f64,
    /// How far things can be drawn.
    pub far: f64,
}

/// What the sky allows this tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct Allowed {
    pub birds: bool,
    pub stars: bool,
    /// The player is under open sky, so something new would be seen.
    pub open: bool,
    /// The test switch: short waits, and everything where the player looks.
    pub test: bool,
}

#[derive(Clone, Copy, Debug)]
struct Bird {
    /// Behind and beside the first bird, and above it.
    behind: f64,
    beside: f64,
    above: f64,
    /// Where it is in its own flapping and drifting.
    phase: f64,
}

#[derive(Clone, Debug)]
struct Flock {
    birds: [Bird; FLOCK],
    count: usize,
    from: [f64; 3],
    /// Its heading over the ground (x, z).
    heading: [f64; 2],
    age: f64,
    /// Ticks it takes to cross.
    life: f64,
    /// 1, and down to 0 once it has to go.
    left: f64,
}

#[derive(Clone, Copy, Debug)]
struct Star {
    /// Where it starts in the sky, and the way it goes: both of length 1, at a right angle.
    from: [f64; 3],
    way: [f64; 3],
    /// How far it goes, in radians.
    arc: f64,
    age: f64,
    life: f64,
}

#[derive(Debug)]
pub struct Sky {
    bird_wait: u32,
    star_wait: u32,
    flock: Option<Flock>,
    star: Option<Star>,
}

fn between(range: [f64; 2], roll: f64) -> f64 {
    range[0] + range[1] * roll
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn color(rgb: u32, alpha: f64) -> u32 {
    ((alpha.clamp(0.0, 1.0) * 255.0) as u32) << 24 | rgb
}

impl Sky {
    pub const fn new() -> Self {
        Self { bird_wait: 500, star_wait: 700, flock: None, star: None }
    }

    /// Nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.flock.is_none() && self.star.is_none()
    }

    pub fn no_birds(&mut self) {
        self.flock = None;
    }

    pub fn no_stars(&mut self) {
        self.star = None;
    }

    /// One tick. `roll` gives random numbers from 0 to 1.
    pub fn tick(&mut self, eye: &Eye, allowed: Allowed, roll: &mut impl FnMut() -> f64) {
        if let Some(flock) = &mut self.flock {
            flock.age += 1.0;
            if !allowed.birds {
                flock.left -= 1.0 / LEAVE;
            }
            let away = flock.center(flock.age);
            let away = (away[0] - eye.at[0]).hypot(away[2] - eye.at[2]);
            if flock.left <= 0.0 || flock.age >= flock.life || away > 2.0 * SIGHT {
                self.flock = None;
            }
        } else if allowed.birds && allowed.open {
            if allowed.test {
                self.bird_wait = self.bird_wait.min(TEST_WAIT);
            }
            self.bird_wait = self.bird_wait.saturating_sub(1);
            if self.bird_wait == 0 {
                self.bird_wait = between(BIRD_WAIT, roll()) as u32;
                self.flock = Some(Flock::new(eye, allowed.test, roll));
            }
        }
        if let Some(star) = &mut self.star {
            star.age += 1.0;
            if star.age >= star.life {
                self.star = None;
            }
        } else if allowed.stars && allowed.open {
            if allowed.test {
                self.star_wait = self.star_wait.min(TEST_WAIT);
            }
            self.star_wait = self.star_wait.saturating_sub(1);
            if self.star_wait == 0 {
                self.star_wait = between(STAR_WAIT, roll()) as u32;
                self.star = Some(Star::new(eye, allowed.test, roll));
            }
        }
    }

    /// What is in the sky `partial` ticks after the last tick.
    pub fn draw(&self, eye: &Eye, partial: f64, mut out: impl FnMut(Line)) {
        if let Some(flock) = &self.flock {
            flock.draw(eye, partial, &mut out);
        }
        if let Some(star) = &self.star {
            star.draw(eye, partial, &mut out);
        }
    }
}

impl Flock {
    fn new(eye: &Eye, ahead: bool, roll: &mut impl FnMut() -> f64) -> Self {
        // It passes the player at some distance, on the side `side` points to.
        let side = if ahead {
            f64::from(eye.yaw).to_radians() + std::f64::consts::FRAC_PI_2
        } else {
            roll() * std::f64::consts::TAU
        };
        let near = 44.0 + 32.0 * roll();
        let half = (SIGHT * SIGHT - near * near).sqrt();
        let turn = if roll() < 0.5 { 1.0 } else { -1.0 };
        let (out, heading) = ([side.cos(), side.sin()], [-side.sin() * turn, side.cos() * turn]);
        // Over the hills, and over the player wherever they stand.
        let height = (eye.at[1] + 24.0 + 18.0 * roll()).max(108.0);
        let from = [
            eye.at[0] + out[0] * near - heading[0] * half,
            height,
            eye.at[2] + out[1] * near - heading[1] * half,
        ];
        let count = 4 + (roll() * (FLOCK - 3) as f64) as usize;
        let birds = std::array::from_fn(|i| {
            // A loose arrowhead: every second bird to the other side.
            let (rank, wing) = (i.div_ceil(2) as f64, if i % 2 == 0 { 1.0 } else { -1.0 });
            Bird {
                behind: rank * 3.6 + roll() * 2.4,
                beside: wing * (rank * 3.2 + roll() * 2.0),
                above: roll() * 3.0 - 1.5,
                phase: roll() * 400.0,
            }
        });
        Self {
            birds,
            count: count.min(FLOCK),
            from,
            heading,
            age: 0.0,
            life: 2.0 * half / SPEED,
            left: 1.0,
        }
    }

    /// Where the first bird is at `age`.
    fn center(&self, age: f64) -> [f64; 3] {
        let along = age * SPEED;
        let sway = 5.0 * (age * 0.011).sin();
        let [x, z] = self.heading;
        [
            self.from[0] + x * along - z * sway,
            self.from[1] + 1.5 * (age * 0.017).sin(),
            self.from[2] + z * along + x * sway,
        ]
    }

    fn draw(&self, eye: &Eye, partial: f64, out: &mut impl FnMut(Line)) {
        let age = self.age + partial;
        let center = self.center(age);
        let ahead = self.center(age + 1.0);
        let (dx, dz) = (ahead[0] - center[0], ahead[2] - center[2]);
        let length = dx.hypot(dz);
        let (x, z) = (dx / length, dz / length);
        // In from nothing and back to it, whatever became of the player since.
        let ends = smooth(age / 60.0) * smooth((self.life - age) / 60.0);
        for bird in &self.birds[..self.count] {
            let drift = age + bird.phase;
            let behind = bird.behind + 0.5 * (drift * 0.021).sin();
            let beside = bird.beside + 0.5 * (drift * 0.016).cos();
            let at = [
                center[0] - x * behind - z * beside,
                center[1] + bird.above + 0.4 * (drift * 0.03).sin(),
                center[2] - z * behind + x * beside,
            ];
            let [ax, ay, az]: [f64; 3] = std::array::from_fn(|i| at[i] - eye.at[i]);
            let over_ground = ax.hypot(az);
            let distance = over_ground.hypot(ay);
            // Haze with distance; a flock the player flies into isn't there.
            let haze = 0.95 - 0.5 * smooth((over_ground - 40.0) / 100.0);
            let alpha = haze
                * smooth((SIGHT + 15.0 - over_ground) / 30.0)
                * smooth((distance - 14.0) / 14.0)
                * ends
                * self.left;
            if alpha < 0.02 {
                continue;
            }
            let pixels = eye.pixels / distance;
            let point = |forward: f64, right: f64, up: f64| {
                let [forward, right, up] = [forward, right, up].map(|v| v * SIZE);
                [
                    at[0] + x * forward - z * right,
                    at[1] + up,
                    at[2] + z * forward + x * right,
                ]
            };
            let mut line = |from, to, blocks: f64| {
                let width = (blocks * SIZE * pixels).clamp(1.0, 24.0) as f32;
                out(Line { from, to, color: color(BIRD, alpha), width });
            };
            let [wrist, tip] = wings(drift);
            line(point(-0.55, 0.0, 0.0), point(0.5, 0.0, 0.03), 0.26);
            for side in [-1.0, 1.0] {
                let elbow = point(0.12, side * 0.62, wrist);
                line(point(0.1, 0.0, 0.03), elbow, 0.24);
                line(elbow, point(-0.2, side * 1.4, tip), 0.15);
            }
        }
    }
}

/// How high a bird holds its wrists and its wing tips: a few beats, then a glide.
fn wings(time: f64) -> [f64; 2] {
    let cycle = (time / 110.0).rem_euclid(1.0);
    let beating = smooth(cycle / 0.08) * smooth((0.45 - cycle) / 0.1);
    let beat = time * 0.72;
    [
        0.14 + beating * 0.32 * beat.sin(),
        0.12 + beating * 0.85 * (beat - 0.6).sin(),
    ]
}

impl Star {
    fn new(eye: &Eye, ahead: bool, roll: &mut impl FnMut() -> f64) -> Self {
        let turn = if ahead {
            f64::from(eye.yaw).to_radians() + std::f64::consts::FRAC_PI_2 + (roll() - 0.5) * 0.5
        } else {
            roll() * std::f64::consts::TAU
        };
        let up = if ahead { 0.45 } else { (35.0 + 32.0 * roll()).to_radians() };
        let from = [turn.cos() * up.cos(), up.sin(), turn.sin() * up.cos()];
        // Down and to one side: `level` and `down` are the sky's own directions there.
        let level = [-turn.sin(), 0.0, turn.cos()];
        let down = [turn.cos() * up.sin(), -up.cos(), turn.sin() * up.sin()];
        let slant = (15.0 + 40.0 * roll()).to_radians();
        let side = if roll() < 0.5 { 1.0 } else { -1.0 };
        Self {
            from,
            way: std::array::from_fn(|i| level[i] * side * slant.cos() + down[i] * slant.sin()),
            arc: (13.0 + 11.0 * roll()).to_radians(),
            age: 0.0,
            life: 11.0 + 7.0 * roll(),
        }
    }

    /// The point `angle` radians along its way.
    fn toward(&self, angle: f64) -> [f64; 3] {
        let (sin, cos) = angle.sin_cos();
        std::array::from_fn(|i| self.from[i] * cos + self.way[i] * sin)
    }

    fn draw(&self, eye: &Eye, partial: f64, out: &mut impl FnMut(Line)) {
        let t = ((self.age + partial) / self.life).min(1.0);
        let head = self.arc * t;
        let tail = (head - self.arc * 0.55).max(0.0);
        let glow = smooth(t / 0.2) * smooth((1.0 - t) / 0.45);
        // On the sky's far side, so clouds pass in front of it.
        let point = |angle| {
            let way = self.toward(angle);
            std::array::from_fn(|i| eye.at[i] + way[i] * eye.far)
        };
        let step = (head - tail) / TAIL as f64;
        if step <= 0.0 || glow < 0.02 {
            return;
        }
        for i in 0..TAIL {
            let near = 1.0 - i as f64 / TAIL as f64;
            let angle = head - step * i as f64;
            out(Line {
                from: point(angle),
                to: point(angle - step),
                color: color(STAR, 0.9 * glow * near * near),
                width: ((0.0026 * eye.pixels) * (0.4 + 0.6 * near)).clamp(1.0, 6.0) as f32,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: Eye = Eye { at: [100.0, 70.0, -40.0], yaw: 0.0, pixels: 1285.0, far: 900.0 };
    const DAY: Allowed = Allowed { birds: true, stars: false, open: true, test: false };
    const NIGHT: Allowed = Allowed { birds: false, stars: true, open: true, test: false };

    fn rolls(seed: u32) -> impl FnMut() -> f64 {
        let mut s = seed;
        move || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            f64::from(s) / f64::from(u32::MAX)
        }
    }

    fn lines(sky: &Sky, partial: f64) -> Vec<Line> {
        let mut out = Vec::new();
        sky.draw(&EYE, partial, |l| out.push(l));
        for l in &out {
            assert!(l.from.iter().chain(&l.to).all(|v| v.is_finite()) && l.from != l.to);
            assert!((1.0..=24.0).contains(&l.width));
        }
        out
    }

    fn until(sky: &mut Sky, allowed: Allowed, roll: &mut impl FnMut() -> f64) -> usize {
        (1..20_000)
            .find(|_| {
                sky.tick(&EYE, allowed, roll);
                !sky.is_empty()
            })
            .expect("something comes")
    }

    #[test]
    fn a_flock_crosses_and_is_gone() {
        for seed in 1..40 {
            let (mut sky, mut roll) = (Sky::new(), rolls(seed));
            until(&mut sky, DAY, &mut roll);
            assert!(lines(&sky, 0.0).is_empty(), "it fades in");
            let (mut ticks, mut most, mut nearest) = (0, 0, f64::MAX);
            while !sky.is_empty() {
                sky.tick(&EYE, DAY, &mut roll);
                ticks += 1;
                let drawn = lines(&sky, 0.5);
                most = most.max(drawn.len());
                for l in drawn {
                    assert!(l.from[1] > 95.0, "{l:?}");
                    let away = (l.from[0] - EYE.at[0]).hypot(l.from[2] - EYE.at[2]);
                    nearest = nearest.min(away);
                    assert!(away < SIGHT + 30.0);
                }
            }
            assert!((600..1100).contains(&ticks), "{ticks}");
            assert!((4 * BIRD_LINES..=FLOCK * BIRD_LINES).contains(&most), "{most}");
            assert!(nearest > 20.0, "{nearest}");
        }
    }

    #[test]
    fn flocks_are_minutes_apart() {
        let (mut sky, mut roll) = (Sky::new(), rolls(5));
        until(&mut sky, DAY, &mut roll);
        while !sky.is_empty() {
            sky.tick(&EYE, DAY, &mut roll);
        }
        assert!((1199..=3600).contains(&until(&mut sky, DAY, &mut roll)));
    }

    #[test]
    fn birds_leave_when_the_weather_turns() {
        let (mut sky, mut roll) = (Sky::new(), rolls(9));
        until(&mut sky, DAY, &mut roll);
        for _ in 0..300 {
            sky.tick(&EYE, DAY, &mut roll);
        }
        let before = lines(&sky, 0.0)[0].color >> 24;
        for _ in 0..25 {
            sky.tick(&EYE, Allowed::default(), &mut roll);
        }
        assert!(lines(&sky, 0.0)[0].color >> 24 < before);
        for _ in 0..30 {
            sky.tick(&EYE, Allowed::default(), &mut roll);
        }
        assert!(sky.is_empty());
    }

    #[test]
    fn nothing_comes_when_nothing_may_or_under_a_roof() {
        let (mut sky, mut roll) = (Sky::new(), rolls(3));
        for _ in 0..20_000 {
            sky.tick(&EYE, Allowed::default(), &mut roll);
            sky.tick(&EYE, Allowed { open: false, ..DAY }, &mut roll);
            sky.tick(&EYE, Allowed { open: false, ..NIGHT }, &mut roll);
        }
        assert!(sky.is_empty());
    }

    #[test]
    fn birds_move_smoothly_between_ticks() {
        let (mut sky, mut roll) = (Sky::new(), rolls(7));
        until(&mut sky, DAY, &mut roll);
        for _ in 0..300 {
            sky.tick(&EYE, DAY, &mut roll);
        }
        let end = lines(&sky, 1.0);
        sky.tick(&EYE, DAY, &mut roll);
        for (a, b) in end.iter().zip(lines(&sky, 0.0)) {
            assert!((0..3).all(|i| (a.from[i] - b.from[i]).abs() < 1.0e-6));
        }
    }

    #[test]
    fn wings_beat_and_rest() {
        let tips: Vec<f64> = (0..1100).map(|t| wings(f64::from(t))[1]).collect();
        let gliding = tips.iter().filter(|t| (**t - 0.12).abs() < 1.0e-9).count();
        assert!((500..700).contains(&gliding), "{gliding}");
        assert!(tips.iter().any(|t| *t > 0.8) && tips.iter().any(|t| *t < -0.5));
    }

    #[test]
    fn a_star_is_short_and_stays_up() {
        for seed in 1..200 {
            let (mut sky, mut roll) = (Sky::new(), rolls(seed));
            until(&mut sky, NIGHT, &mut roll);
            let (mut ticks, mut seen) = (0, 0);
            while !sky.is_empty() {
                let drawn = lines(&sky, 0.5);
                assert!(drawn.len() <= TAIL);
                seen += usize::from(!drawn.is_empty());
                for l in drawn {
                    let way: [f64; 3] = std::array::from_fn(|i| (l.from[i] - EYE.at[i]) / EYE.far);
                    let length = way.iter().map(|v| v * v).sum::<f64>().sqrt();
                    assert!((length - 1.0).abs() < 1.0e-9);
                    assert!(way[1] > 0.17, "{way:?}");
                }
                sky.tick(&EYE, NIGHT, &mut roll);
                ticks += 1;
            }
            assert!((11..=19).contains(&ticks), "{ticks}");
            assert!(seen >= 8);
        }
    }

    #[test]
    fn stars_are_rare() {
        let (mut sky, mut roll) = (Sky::new(), rolls(11));
        let mut count = 0;
        for _ in 0..100_000 {
            let before = sky.is_empty();
            sky.tick(&EYE, NIGHT, &mut roll);
            count += usize::from(before && !sky.is_empty());
        }
        assert!((18..=66).contains(&count), "{count}");
    }

    #[test]
    fn the_test_switch_brings_both_at_once_in_view() {
        let (mut sky, mut roll) = (Sky::new(), rolls(13));
        let test = Allowed { birds: true, stars: true, open: true, test: true };
        for _ in 0..TEST_WAIT + 5 {
            sky.tick(&EYE, test, &mut roll);
        }
        let star = lines(&sky, 0.5);
        // Yaw 0 looks to +z.
        assert!(!star.is_empty() && star.iter().all(|l| l.from[2] > EYE.at[2] + 400.0));
        for _ in 0..400 {
            sky.tick(&EYE, Allowed { stars: false, ..test }, &mut roll);
        }
        let birds = lines(&sky, 0.0);
        assert!(birds.len() >= 4 * BIRD_LINES);
        assert!(birds.iter().all(|l| l.from[2] > EYE.at[2] + 20.0));
    }
}
