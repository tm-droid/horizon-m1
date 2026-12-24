// M1 Moments' small body effects: when and where breath, drips and sparks appear. A budget of
// particles, filled a little each tick, caps them however many reasons there are at once.

/// The most particles in one tick, and what the budget gets back each tick.
pub const MOST: usize = 6;
const REFILL: usize = 3;
/// How long the player drips after water, in ticks.
const DRIPPING: u16 = 80;
/// How far to the side of a cart's middle its sparks start.
const WHEEL: f64 = 0.56;
/// The slowest cart that sparks, in blocks a tick (a cart's top speed is 0.4).
pub const FAST: f64 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Breath seen from outside.
    Breath,
    /// Breath seen by who breathes it: a wisp at the bottom of the view.
    Wisp,
    Drip,
    Spark,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Puff {
    pub kind: Kind,
    pub at: [f64; 3],
    pub velocity: [f64; 3],
}

/// The player this tick.
#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub feet: [f64; 3],
    pub eye: f64,
    pub height: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub first_person: bool,
    /// In a snowy biome.
    pub cold: bool,
    pub in_water: bool,
    pub under_water: bool,
    pub sprinting: bool,
}

/// A cart on rails: where it is and how far it moved this tick.
#[derive(Clone, Copy, Debug)]
pub struct Cart {
    pub at: [f64; 3],
    pub moved: [f64; 3],
}

impl Cart {
    pub fn fast(&self) -> bool {
        let speed = self.moved[0].hypot(self.moved[2]);
        // A longer step is a teleport.
        speed >= FAST && speed < 4.0
    }
}

#[derive(Debug)]
pub struct Body {
    left: usize,
    random: u32,
    /// Ticks to the next breath, and puffs left of this one.
    rest: u16,
    puffs: u8,
    wet: bool,
    dripping: u16,
}

impl Body {
    pub const fn new() -> Self {
        Self { left: MOST, random: 0x9E37_79B9, rest: 40, puffs: 0, wet: false, dripping: 0 }
    }

    /// The next random number, 0 to 1.
    fn roll(&mut self) -> f64 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        f64::from(self.random) / f64::from(u32::MAX)
    }

    /// The same, -1 to 1.
    fn spread(&mut self) -> f64 {
        self.roll() * 2.0 - 1.0
    }

    fn emit(&mut self, puff: Puff, out: &mut impl FnMut(Puff)) {
        if self.left > 0 {
            self.left -= 1;
            out(puff);
        }
    }

    /// One tick: `out` gets each particle to add.
    pub fn tick(
        &mut self,
        player: Option<&Player>,
        carts: impl IntoIterator<Item = Cart>,
        mut out: impl FnMut(Puff),
    ) {
        self.left = (self.left + REFILL).min(MOST);
        match player {
            Some(player) => {
                self.breathe(player, &mut out);
                self.drip(player, &mut out);
            }
            None => (self.puffs, self.wet, self.dripping) = (0, false, 0),
        }
        for cart in carts {
            if cart.fast() {
                self.spark(cart, &mut out);
                self.spark(cart, &mut out);
            }
        }
    }

    fn breathe(&mut self, p: &Player, out: &mut impl FnMut(Puff)) {
        if !p.cold || p.under_water {
            self.puffs = 0;
            return;
        }
        if self.puffs == 0 {
            // Out of breath, it comes faster.
            self.rest = self.rest.saturating_sub(if p.sprinting { 2 } else { 1 });
            if self.rest == 0 {
                self.puffs = 3;
                self.rest = 60 + (self.roll() * 25.0) as u16;
            }
            return;
        }
        self.puffs -= 1;
        let (yaw, pitch) = (f64::from(p.yaw).to_radians(), f64::from(p.pitch).to_radians());
        let (x, z) = (-yaw.sin(), yaw.cos());
        let [fx, fy, fz] = p.feet;
        let jitter = [self.spread() * 0.05, self.spread() * 0.03, self.spread() * 0.05];
        let puff = if p.first_person {
            // Half a block under the eyes: at the edge of a level view, and in the middle of
            // one that looks down, where there is none.
            if p.pitch > 5.0 {
                return;
            }
            Puff {
                kind: Kind::Wisp,
                at: [fx + x * 0.9 + jitter[0], fy + p.eye - 0.5 + jitter[1], fz + z * 0.9 + jitter[2]],
                velocity: [x * 0.2, 0.0, z * 0.2],
            }
        } else {
            let ahead = 0.4 * pitch.cos();
            Puff {
                kind: Kind::Breath,
                at: [
                    fx + x * ahead + jitter[0],
                    fy + p.eye - 0.12 - 0.4 * pitch.sin() + jitter[1],
                    fz + z * ahead + jitter[2],
                ],
                velocity: [x * 0.03, 0.005, z * 0.03],
            }
        };
        self.emit(puff, out);
    }

    fn drip(&mut self, p: &Player, out: &mut impl FnMut(Puff)) {
        if p.in_water {
            (self.wet, self.dripping) = (true, 0);
            return;
        }
        if std::mem::take(&mut self.wet) {
            self.dripping = DRIPPING;
        }
        if self.dripping == 0 {
            return;
        }
        self.dripping -= 1;
        let every = if self.dripping > DRIPPING / 2 { 2 } else { 5 };
        if self.dripping % every != 0 {
            return;
        }
        let turn = self.roll() * std::f64::consts::TAU;
        // Below the chest for the one who drips, whose eyes would be in the way.
        let top = if p.first_person { 0.5 } else { 0.85 };
        let up = 0.1 + self.roll() * (p.height * top - 0.1).max(0.0);
        let [x, y, z] = p.feet;
        let at = [x + turn.cos() * 0.32, y + up, z + turn.sin() * 0.32];
        self.emit(Puff { kind: Kind::Drip, at, velocity: [0.0; 3] }, out);
    }

    /// A spark from one of the cart's wheels, thrown back from where it's going. It starts outside
    /// the cart's body, half a block to each side: a spark lives 2 or 3 ticks and never leaves it.
    fn spark(&mut self, cart: Cart, out: &mut impl FnMut(Puff)) {
        let [mx, _, mz] = cart.moved;
        let speed = mx.hypot(mz);
        let (x, z) = (mx / speed, mz / speed);
        let side = if self.roll() < 0.5 { -WHEEL } else { WHEEL };
        let along = if self.roll() < 0.5 { -0.35 } else { 0.35 };
        let at = [
            cart.at[0] + x * along - z * side,
            cart.at[1] + 0.05,
            cart.at[2] + z * along + x * side,
        ];
        let velocity = [
            -x * 0.8 + self.spread() * 0.3,
            0.3 + self.roll() * 0.4,
            -z * 0.8 + self.spread() * 0.3,
        ];
        self.emit(Puff { kind: Kind::Spark, at, velocity }, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player() -> Player {
        Player {
            feet: [100.0, 64.0, -30.0],
            eye: 1.62,
            height: 1.8,
            yaw: 0.0,
            pitch: 0.0,
            first_person: false,
            cold: false,
            in_water: false,
            under_water: false,
            sprinting: false,
        }
    }

    fn run(body: &mut Body, player: Option<Player>, carts: &[Cart], ticks: usize) -> Vec<Puff> {
        let mut out = Vec::new();
        for _ in 0..ticks {
            let before = out.len();
            body.tick(player.as_ref(), carts.iter().copied(), |p| out.push(p));
            assert!(out.len() - before <= MOST);
        }
        for p in &out {
            assert!(p.at.iter().chain(&p.velocity).all(|v| v.is_finite()));
        }
        out
    }

    #[test]
    fn a_warm_dry_walk_shows_nothing() {
        assert!(run(&mut Body::new(), Some(player()), &[], 500).is_empty());
    }

    #[test]
    fn breath_shows_in_the_cold_now_and_then() {
        let cold = Player { cold: true, ..player() };
        let puffs = run(&mut Body::new(), Some(cold), &[], 600);
        assert!(puffs.iter().all(|p| p.kind == Kind::Breath));
        assert!((15..=33).contains(&puffs.len()), "{}", puffs.len());
        // In front of the mouth: yaw 0 looks to +z.
        assert!(puffs.iter().all(|p| p.at[2] > -29.8 && p.at[1] < 65.62));
        let runner = Player { sprinting: true, ..cold };
        assert!(run(&mut Body::new(), Some(runner), &[], 600).len() > puffs.len());
        let diver = Player { under_water: true, in_water: true, ..cold };
        assert!(run(&mut Body::new(), Some(diver), &[], 600).is_empty());
    }

    #[test]
    fn own_breath_stays_out_of_the_view() {
        let cold = Player { cold: true, first_person: true, ..player() };
        let puffs = run(&mut Body::new(), Some(cold), &[], 600);
        assert!(!puffs.is_empty());
        for p in &puffs {
            assert_eq!(p.kind, Kind::Wisp);
            let (down, ahead) = (64.0 + 1.62 - p.at[1], p.at[2] + 30.0);
            assert!(down.atan2(ahead).to_degrees() > 24.0);
        }
        let down = Player { pitch: 30.0, ..cold };
        assert!(run(&mut Body::new(), Some(down), &[], 600).is_empty());
    }

    #[test]
    fn a_swimmer_drips_for_a_few_seconds() {
        let mut body = Body::new();
        let swimming = Player { in_water: true, ..player() };
        assert!(run(&mut body, Some(swimming), &[], 50).is_empty());
        let drips = run(&mut body, Some(player()), &[], 80);
        assert!((15..=40).contains(&drips.len()), "{}", drips.len());
        assert!(drips.iter().all(|p| p.kind == Kind::Drip && p.at[1] < 64.0 + 1.8));
        assert!(run(&mut body, Some(player()), &[], 200).is_empty());
        run(&mut body, Some(swimming), &[], 5);
        assert!(run(&mut body, None, &[], 5).is_empty());
        assert!(run(&mut body, Some(player()), &[], 200).is_empty());
    }

    #[test]
    fn own_drips_fall_below_the_eyes() {
        let mut body = Body::new();
        let me = Player { first_person: true, ..player() };
        run(&mut body, Some(Player { in_water: true, ..me }), &[], 5);
        let drips = run(&mut body, Some(me), &[], 80);
        assert!(drips.iter().all(|p| p.at[1] < 64.0 + 1.0));
    }

    #[test]
    fn only_fast_carts_spark() {
        let cart = |x: f64| Cart { at: [0.0, 64.0, 0.0], moved: [x, 0.0, 0.0] };
        assert!(run(&mut Body::new(), None, &[cart(0.1), cart(0.0), cart(50.0)], 50).is_empty());
        assert!(run(&mut Body::new(), None, &[cart(f64::NAN)], 50).is_empty());
        let sparks = run(&mut Body::new(), None, &[cart(0.4)], 50);
        assert_eq!(sparks.len(), 100);
        for s in sparks {
            assert!(s.kind == Kind::Spark && s.velocity[0] < 0.0);
            assert!((s.at[2].abs() - WHEEL).abs() < 1.0e-9);
        }
    }

    #[test]
    fn the_budget_caps_everything() {
        let cart = Cart { at: [0.0; 3], moved: [0.4, 0.0, 0.0] };
        let puffs = run(&mut Body::new(), Some(player()), &[cart; 40], 100);
        assert!(puffs.len() <= MOST + 100 * REFILL);
    }
}
