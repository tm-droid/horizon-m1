// M1 Moments' ears: thunder that waits for its distance, and dulled hearing after a blast.
// It lives in the client library, beside the sound hook that calls it on the game thread.
// Other threads (a server's) have a state of their own, in which both stay off.

use std::cell::RefCell;

pub const THUNDER: &str = "minecraft:entity.lightning_bolt.thunder";

/// Sound's speed, in blocks a second.
const SPEED: f64 = 340.0;
/// The longest wait, in ticks: 8 seconds.
const LONGEST: f64 = 160.0;
/// The most claps kept at once; more play as vanilla plays them.
const MOST: usize = 8;
/// How long past its time a clap is still expected, in ticks.
const LATE: i32 = 200;
/// Ticks of full dullness after a blast, and until hearing is back.
const DULL: f32 = 10.0;
const CLEAR: f32 = 50.0;

/// A clap to play `delay` ticks from now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clap {
    pub at: [f64; 3],
    pub volume: f32,
    pub pitch: f32,
    pub delay: i32,
}

/// What the sound hook tells of a sound.
pub struct Heard<'a> {
    pub event: &'a str,
    pub source: usize,
    pub at: [f64; 3],
    pub relative: bool,
    pub starting: bool,
}

/// How a clap `distance` blocks away is heard; `None` when it's too near to wait.
fn clap(at: [f64; 3], distance: f64, pitch: f32) -> Option<Clap> {
    if !(distance.is_finite() && pitch.is_finite()) {
        return None;
    }
    let delay = (distance / SPEED * 20.0).round().min(LONGEST) as i32;
    if delay <= 0 {
        return None;
    }
    // The engine clamps the gain to 1 and fades it over 16 blocks times the volume, so the
    // volume that is heard as `loud` from here is the one whose range puts us that far along.
    let loud = (-distance / 450.0).exp().max(0.3);
    let volume = (distance / (16.0 * (1.0 - loud))) as f32;
    let low = 1.0 - 0.3 * (distance / 600.0).min(1.0) as f32;
    Some(Clap { at, volume, pitch: (pitch * low).max(0.5), delay })
}

struct Sent {
    at: [f64; 3],
    pitch: u32,
    /// Ticks until it's no longer expected.
    left: i32,
    /// Its world is gone.
    stale: bool,
}

struct Ears {
    thunder: bool,
    muffle: bool,
    listener: [f64; 3],
    /// Claps taken from the game, to be handed back with their delay.
    waiting: Vec<Clap>,
    /// Claps handed back, which the hook sees once more when they start.
    sent: Vec<Sent>,
    /// The last blast's strength, 0 to 1, and its age in ticks.
    dulled: f32,
    age: f32,
}

impl Ears {
    const fn new() -> Self {
        Self {
            thunder: false,
            muffle: false,
            listener: [0.0; 3],
            waiting: Vec::new(),
            sent: Vec::new(),
            dulled: 0.0,
            age: 0.0,
        }
    }

    /// How dull hearing is now, 0 to 1.
    fn dullness(&self) -> f32 {
        if !self.muffle || self.dulled <= 0.0 {
            return 0.0;
        }
        let back = ((self.age - DULL) / (CLEAR - DULL)).clamp(0.0, 1.0);
        self.dulled * (1.0 - back * back * (3.0 - 2.0 * back))
    }

    fn switch(&mut self, thunder: bool, muffle: bool) {
        (self.thunder, self.muffle) = (thunder, muffle);
        if !muffle {
            self.dulled = 0.0;
        }
    }

    fn tick(&mut self, listener: [f64; 3]) {
        self.listener = listener;
        self.sent.retain_mut(|s| {
            s.left -= 1;
            s.left > 0
        });
        self.age += 1.0;
        if self.age >= CLEAR {
            self.dulled = 0.0;
        }
    }

    fn blast(&mut self, strength: f32) {
        if self.muffle && strength.is_finite() && strength > self.dullness() {
            self.dulled = strength.min(1.0);
            self.age = 0.0;
        }
    }

    fn forget(&mut self) {
        self.waiting.clear();
        self.sent.iter_mut().for_each(|s| s.stale = true);
        self.dulled = 0.0;
    }

    fn take(&mut self) -> Option<Clap> {
        let clap = self.waiting.pop()?;
        self.sent.push(Sent {
            at: clap.at,
            pitch: clap.pitch.to_bits(),
            left: clap.delay + LATE,
            stale: false,
        });
        Some(clap)
    }

    /// True cancels the sound.
    fn play(&mut self, sound: &Heard<'_>, volume: &mut f32, pitch: &mut f32) -> bool {
        if sound.event.strip_prefix("minecraft:").unwrap_or(sound.event) == &THUNDER[10..] {
            return sound.starting && !sound.relative && self.thunder(sound.at, *pitch);
        }
        let dull = self.dullness();
        // The world's sounds: weather, blocks, creatures, players and ambience. Music, records,
        // voices and the interface stay clear.
        if dull > 0.0 && (3..=8).contains(&sound.source) && *volume > 0.0 {
            // Loudness past 1 is reach, which goes first.
            let reach = *volume + (volume.min(1.0) - *volume) * dull;
            *volume = reach * (1.0 - 0.75 * dull);
            *pitch *= 1.0 - 0.15 * dull;
        }
        false
    }

    fn thunder(&mut self, at: [f64; 3], pitch: f32) -> bool {
        let bits = pitch.to_bits();
        if let Some(i) = self.sent.iter().position(|s| s.at == at && s.pitch == bits) {
            return self.sent.swap_remove(i).stale;
        }
        if !self.thunder
            || self.waiting.len() + self.sent.len() >= MOST
            || !at.iter().all(|v| v.is_finite() && v.abs() <= 30_000_000.0)
        {
            return false;
        }
        let away = (0..3).map(|i| (at[i] - self.listener[i]).powi(2)).sum::<f64>().sqrt();
        let Some(clap) = clap(at, away, pitch) else {
            return false;
        };
        self.waiting.push(clap);
        true
    }
}

thread_local! {
    static EARS: RefCell<Ears> = const { RefCell::new(Ears::new()) };
}

/// Which of the two run.
pub fn switch(thunder: bool, muffle: bool) {
    EARS.with_borrow_mut(|e| e.switch(thunder, muffle));
}

/// One tick of the game, with the player's ears at `listener`.
pub fn tick(listener: [f64; 3]) {
    EARS.with_borrow_mut(|e| e.tick(listener));
}

/// A blast of `strength`, 0 to 1, dulls hearing from now on.
pub fn blast(strength: f32) {
    EARS.with_borrow_mut(|e| e.blast(strength));
}

/// The world changed: claps on their way from the old one are never heard.
pub fn forget() {
    EARS.with_borrow_mut(Ears::forget);
}

/// The next clap to hand to the engine.
pub fn take() -> Option<Clap> {
    EARS.with_borrow_mut(Ears::take)
}

/// The sound hook.
pub fn play(sound: &Heard<'_>, volume: &mut f32, pitch: &mut f32, cancel: &mut bool) {
    if !*cancel && EARS.with_borrow_mut(|e| e.play(sound, volume, pitch)) {
        *cancel = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: [f64; 3] = [0.0, 64.0, 0.0];

    fn ears() -> Ears {
        let mut ears = Ears::new();
        ears.switch(true, true);
        ears.tick(HERE);
        ears
    }

    fn sound(event: &str, source: usize, at: [f64; 3]) -> Heard<'_> {
        Heard { event, source, at, relative: false, starting: true }
    }

    fn hear(ears: &mut Ears, at: [f64; 3], pitch: f32) -> bool {
        let (mut volume, mut p) = (10000.0, pitch);
        let cancelled = ears.play(&sound(THUNDER, 3, at), &mut volume, &mut p);
        let given = (10000.0, pitch.to_bits());
        assert_eq!((volume, p.to_bits()), given, "the hook leaves a clap's own values alone");
        cancelled
    }

    /// The gain `Audio` gives a sound: linear over 16 blocks times the volume.
    fn gain(clap: Clap, distance: f64) -> f64 {
        clap.volume.min(1.0) as f64 * (1.0 - distance / (16.0 * f64::from(clap.volume)))
    }

    #[test]
    fn thunder_waits_for_its_distance() {
        let at = |d: f64| clap([d, 64.0, 0.0], d, 0.9);
        assert_eq!(at(340.0).unwrap().delay, 20);
        assert_eq!(at(1000.0).unwrap().delay, 59);
        assert_eq!(at(1.0e6).unwrap().delay, 160);
        assert_eq!(at(5.0), None);
        assert_eq!(at(f64::NAN), None);
    }

    #[test]
    fn far_thunder_is_quieter_and_lower() {
        let mut last = (1.0, 1.0);
        for d in [20.0, 60.0, 150.0, 340.0, 500.0] {
            let c = clap(HERE, d, 1.0).unwrap();
            let now = (gain(c, d), c.pitch);
            assert!(now.0 < last.0 && now.1 < last.1, "{d}: {now:?} after {last:?}");
            assert!(c.volume > 1.0);
            last = now;
        }
        assert!((gain(clap(HERE, 2000.0, 1.0).unwrap(), 2000.0) - 0.3).abs() < 0.01);
        assert!(clap(HERE, 2000.0, 0.6).unwrap().pitch >= 0.5);
    }

    #[test]
    fn a_clap_is_heard_once() {
        let mut ears = ears();
        let at = [340.0, 64.0, 0.0];
        assert!(hear(&mut ears, at, 0.9), "the first is held back");
        let clap = ears.take().unwrap();
        assert_eq!(ears.take(), None);
        for _ in 0..clap.delay {
            ears.tick(HERE);
        }
        assert!(!hear(&mut ears, clap.at, clap.pitch), "its replay plays");
        assert!(ears.waiting.is_empty() && ears.sent.is_empty());
    }

    #[test]
    fn a_replay_plays_with_the_feature_turned_off() {
        let mut ears = ears();
        assert!(hear(&mut ears, [340.0, 64.0, 0.0], 0.9));
        let clap = ears.take().unwrap();
        ears.switch(false, false);
        assert!(!hear(&mut ears, clap.at, clap.pitch));
    }

    #[test]
    fn a_clap_from_a_world_that_is_gone_is_silent() {
        let mut ears = ears();
        assert!(hear(&mut ears, [340.0, 64.0, 0.0], 0.9));
        let clap = ears.take().unwrap();
        ears.forget();
        assert!(hear(&mut ears, clap.at, clap.pitch));
        assert_eq!(ears.take(), None);
        // One never taken is forgotten too, and one that never came makes room.
        assert!(hear(&mut ears, [340.0, 64.0, 0.0], 0.9));
        ears.forget();
        assert_eq!(ears.take(), None);
    }

    #[test]
    fn claps_that_never_start_make_room() {
        let mut ears = ears();
        for i in 0..MOST {
            assert!(hear(&mut ears, [340.0, 64.0, i as f64], 0.9));
        }
        assert!(!hear(&mut ears, [340.0, 64.0, 99.0], 0.9), "past the cap it plays as vanilla");
        while ears.take().is_some() {}
        assert!(!hear(&mut ears, [340.0, 64.0, 99.0], 0.9));
        for _ in 0..500 {
            ears.tick(HERE);
        }
        assert!(hear(&mut ears, [340.0, 64.0, 99.0], 0.9));
    }

    #[test]
    fn near_strange_and_unwanted_thunder_is_vanilla() {
        let mut ears = ears();
        assert!(!hear(&mut ears, [3.0, 64.0, 0.0], 0.9));
        assert!(!hear(&mut ears, [f64::NAN, 64.0, 0.0], 0.9));
        assert!(!hear(&mut ears, [340.0, 64.0, 0.0], f32::NAN));
        let (mut v, mut p) = (1.0, 1.0);
        let far = [340.0, 64.0, 0.0];
        let preview = Heard { relative: true, ..sound(THUNDER, 3, far) };
        assert!(!ears.play(&preview, &mut v, &mut p));
        let update = Heard { starting: false, ..sound(THUNDER, 3, far) };
        assert!(!ears.play(&update, &mut v, &mut p));
        ears.switch(false, true);
        assert!(!hear(&mut ears, far, 0.9));
    }

    #[test]
    fn a_blast_dulls_the_world_for_a_moment() {
        let mut ears = ears();
        let cow = sound("minecraft:entity.cow.ambient", 6, HERE);
        let quiet = |ears: &mut Ears, volume: f32| {
            let (mut v, mut p) = (volume, 1.0);
            assert!(!ears.play(&cow, &mut v, &mut p));
            (v, p)
        };
        assert_eq!(quiet(&mut ears, 1.0), (1.0, 1.0));
        ears.blast(1.0);
        assert_eq!(quiet(&mut ears, 1.0), (0.25, 0.85));
        assert_eq!(quiet(&mut ears, 4.0), (0.25, 0.85));
        let mut last = 0.25;
        for _ in 0..50 {
            ears.tick(HERE);
            let (v, _) = quiet(&mut ears, 1.0);
            assert!(v >= last);
            last = v;
        }
        assert_eq!(quiet(&mut ears, 1.0), (1.0, 1.0));
    }

    #[test]
    fn music_and_menus_stay_clear() {
        let mut ears = ears();
        ears.blast(1.0);
        for source in [0, 1, 2, 9, 10] {
            let (mut v, mut p) = (0.8, 1.0);
            ears.play(&sound("minecraft:music.game", source, HERE), &mut v, &mut p);
            assert_eq!((v, p), (0.8, 1.0));
        }
    }

    #[test]
    fn a_weak_blast_does_not_shorten_a_strong_one() {
        let mut ears = ears();
        ears.blast(0.9);
        ears.tick(HERE);
        ears.blast(0.2);
        assert_eq!(ears.dullness(), 0.9);
        ears.blast(f32::NAN);
        assert_eq!(ears.dullness(), 0.9);
        ears.switch(true, false);
        assert_eq!(ears.dullness(), 0.0);
        ears.blast(1.0);
        ears.switch(true, true);
        assert_eq!(ears.dullness(), 0.0);
    }
}
