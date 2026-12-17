//! `the_sift:intro_ready` (serverbound, empty body), as The Sift's `SiftIntroClient.tick` sends
//! it: once per arrival in the Sift dimension, after 20 client ticks in a row with no screen open
//! and ground (a block that is not air) within 8 blocks under the player. The server's only use
//! of it is `SiftTeleportManager.playFirstIntro`: the first time a player's arrival is reported it
//! plays the Sift's intro sound to them and records the first entry. Entering, leaving and
//! everything else in the dimension work without it.
use mod_api::{ClientHost, PayloadBytes, PayloadId, Registrar};
use std::sync::{Mutex, PoisonError};

/// The channel.
pub const CHANNEL: &str = "the_sift:intro_ready";
/// `TheSiftDimension.LEVEL_KEY`.
pub const DIMENSION: &str = "the_sift:the_sift";
/// Ticks in a row the arrival must hold.
pub const READY_TICKS: u32 = 20;

#[derive(Default)]
struct Intro {
    in_sift: bool,
    ready_ticks: u32,
    reported: bool,
}

static INTRO: Mutex<Intro> = Mutex::new(Intro {
    in_sift: false,
    ready_ticks: 0,
    reported: false,
});

/// Declare the channel, which the client only sends on.
pub fn register(registrar: &mut dyn Registrar) {
    let mut payloads = registrar.payload_handlers();
    payloads
        .registrar("1")
        .play_raw(PayloadId(CHANNEL.into()), None);
}

/// A new client level for `dimension`: the count starts again (`trackedLevel` changed).
pub fn level_loaded(dimension: &str) {
    let mut intro = INTRO.lock().unwrap_or_else(PoisonError::into_inner);
    *intro = Intro {
        in_sift: dimension == DIMENSION,
        ..Intro::default()
    };
}

/// One step of `SiftIntroClient.tick`: whether to send now, given whether a screen is open and
/// whether there is ground under the player.
pub fn step(screen_open: bool, ground_below: impl FnOnce() -> bool) -> bool {
    let mut intro = INTRO.lock().unwrap_or_else(PoisonError::into_inner);
    if !intro.in_sift || intro.reported {
        return false;
    }
    if screen_open || !ground_below() {
        intro.ready_ticks = 0;
        return false;
    }
    intro.ready_ticks += 1;
    if intro.ready_ticks >= READY_TICKS {
        intro.reported = true;
        return true;
    }
    false
}

/// Run each client tick.
pub fn tick(host: &mut dyn ClientHost) {
    let screen_open = host.observed_screen_id().is_some();
    let ground = |host: &dyn ClientHost| {
        let Some(camera) = host.camera() else {
            return false;
        };
        let [x, y, z] = camera.position.map(|v| v.floor() as i32);
        // A block with a collision box stands for "not air" (a plant without one is missed).
        (1..=8).any(|down| !host.block_collision([x, y - down, z]).is_empty())
    };
    if step(screen_open, || ground(host))
        && let Err(e) =
            host.send_payload_to_server(&PayloadId(CHANNEL.into()), PayloadBytes(Vec::new()))
    {
        log::warn!("the_sift: could not send {CHANNEL}: {e:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sent_once_after_twenty_settled_ticks_in_the_sift() {
        level_loaded("minecraft:overworld");
        assert!(!step(false, || true));
        level_loaded(DIMENSION);
        for _ in 0..10 {
            assert!(!step(false, || true));
        }
        // A screen resets the count.
        assert!(!step(true, || true));
        for _ in 0..19 {
            assert!(!step(false, || true));
        }
        assert!(step(false, || true));
        assert!(!step(false, || true));
        // A new arrival reports again.
        level_loaded(DIMENSION);
        for _ in 0..19 {
            assert!(!step(false, || true));
        }
        assert!(step(false, || true));
    }
}
