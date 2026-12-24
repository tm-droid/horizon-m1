// M1 Moments' side of the game: reads `Game`, keeps the mod's state, and plays, draws and turns
// what the other files decide. The state is the window thread's; servers run on threads of their
// own, where every feature stays off. Splitscreen's guest shares the window's thread, so it has
// none of the features.

use super::m1_moments::{
    self as moments, BANK, BODY, EARS, FEATURES, ID, KICK, MENTION, MENTION_WAIT, PET_KEY,
    PET_REACH, PET_WAIT, PETS, PLACES, THUNDER,
};
use super::m1_moments_body::{self as body, Body, Cart, Kind, Puff};
use super::m1_moments_motion::{self as motion, Bank, Kick};
use super::m1_moments_places::{self as places, Places};
use super::native_hooks::{NativeMod, NativeShake};
use super::Game;
use horizon_client::hud::{HudBatch, rgba};
use horizon_client::m1_moments_sound as sound;
use horizon_client::mobs::finalize::variant_sound;
use horizon_client::mod_api::ClientboundPlayPacket;
use horizon_client::particles::{ParticleOptions, ParticleType};
use horizon_client::text::Text;
use std::cell::{Cell, RefCell};

type Switches = [bool; FEATURES.len()];

/// How often the biome is asked for, in ticks.
const LOOK: u64 = 5;
/// How far sparks show, in blocks, and the most carts that throw them.
const CARTS_WITHIN: f64 = 24.0;
const CARTS: usize = 3;
/// Soft: a nudge, not an alarm.
const MENTION_VOLUME: f32 = 0.6;

thread_local! {
    /// The features that run: all off until the first client tick, and with the mod turned off.
    static ON: Cell<Switches> = const { Cell::new([false; FEATURES.len()]) };
    /// The settings page's switches, once read.
    static CHOSEN: Cell<Option<Switches>> = const { Cell::new(None) };
    /// Ticks the window's game has run, not counting those it was paused for.
    static NOW: Cell<u64> = const { Cell::new(0) };
    /// Splitscreen's guest ticked since the window's game last did.
    static GUEST: Cell<bool> = const { Cell::new(false) };
    /// The strength and side of a blast heard since the last tick.
    static BLAST: Cell<Option<(f32, f32)>> = const { Cell::new(None) };
    /// When the next pat and the next mention sound may come.
    static NEXT_PAT: Cell<u64> = const { Cell::new(0) };
    static NEXT_MENTION: Cell<u64> = const { Cell::new(0) };
    static VIEW: RefCell<View> = const { RefCell::new(View::new()) };
    static BODIES: RefCell<Body> = const { RefCell::new(Body::new()) };
    static SIGHTS: RefCell<Sights> = const { RefCell::new(Sights::new()) };
}

struct View {
    bank: Bank,
    kick: Kick,
}

impl View {
    const fn new() -> Self {
        Self { bank: Bank::new(), kick: Kick::new() }
    }
}

/// Where the player is, and the name of it that shows.
struct Sights {
    places: Places,
    cold: bool,
    title: Option<Title>,
}

struct Title {
    name: Text,
    width: f32,
    since: u64,
    bars: usize,
}

impl Sights {
    const fn new() -> Self {
        Self { places: Places::new(), cold: false, title: None }
    }
}

fn on(feature: usize) -> bool {
    ON.get()[feature]
}

fn chosen(game: &Game<'_>) -> Switches {
    CHOSEN.get().unwrap_or_else(|| {
        let read = FEATURES.map(|(key, _)| moments::is_on(game.native_setting(ID, key).as_deref()));
        CHOSEN.set(Some(read));
        read
    })
}

/// The level changed: nothing that was under way goes on in the new one.
fn new_level() {
    sound::forget();
    BLAST.set(None);
    VIEW.set(View::new());
    BODIES.set(Body::new());
    SIGHTS.with_borrow_mut(|sights| {
        sights.places.depart();
        sights.cold = false;
        sights.title = None;
    });
}

pub(super) fn level_load(game: &Game<'_>) {
    if game.native_window() && !game.options.split_guest {
        new_level();
    }
}

/// The end of a client tick, which also comes while the game is paused or at the title.
pub(super) fn tick(game: &mut Game<'_>) {
    if game.options.split_guest {
        GUEST.set(true);
        return;
    }
    let switches = if game.native_on(ID) { chosen(game) } else { [false; FEATURES.len()] };
    ON.set(switches);
    // The sound hook can't tell the two players' sounds apart.
    let alone = !GUEST.take();
    sound::switch(switches[THUNDER] && alone, switches[EARS] && alone);
    if game.player.is_none() {
        new_level();
        // A change of dimension has no player for a moment either.
        if game.remote.is_none() {
            SIGHTS.with_borrow_mut(|sights| sights.places = Places::new());
        }
        return;
    }
    // Claps held back are always handed on, with the feature turned off since or not.
    while let Some(clap) = sound::take() {
        game.native_play_local_sound(sound::THUNDER, clap.at, clap.volume, clap.pitch, clap.delay);
    }
    if game.pause {
        return;
    }
    let now = NOW.get() + 1;
    NOW.set(now);
    sound::tick(game.audio.listener);
    let gliding = game
        .player
        .as_ref()
        .is_some_and(|p| switches[BANK] && p.fall_flying)
        .then_some(game.yaw);
    let blast = BLAST.take();
    if let Some((strength, _)) = blast {
        sound::blast(strength);
    }
    VIEW.with_borrow_mut(|view| {
        view.bank.tick(gliding);
        view.kick.tick();
        if let Some((strength, side)) = blast {
            view.kick.blast(strength, side);
        }
    });
    if switches[BODY] || switches[PLACES] {
        look_around(game, now);
    }
    if switches[BODY] {
        body_tick(game);
    } else {
        BODIES.set(Body::new());
    }
}

// Options > Mods.

pub(super) fn list(mods: &mut Vec<NativeMod>) {
    mods.push(NativeMod {
        id: ID.to_owned(),
        title: moments::TITLE.to_owned(),
        description: moments::DESCRIPTION.to_owned(),
        keys: vec![PET_KEY.map(str::to_owned)],
    });
}

pub(super) fn settings(game: &Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    if mod_id == ID {
        buttons.extend(moments::buttons(chosen(game)));
    }
}

pub(super) fn settings_click(game: &Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    let mut switches = chosen(game);
    if let (Some(switch), Some((key, _))) = (switches.get_mut(button), FEATURES.get(button)) {
        *switch = !*switch;
        game.native_set_setting(ID, key, moments::setting(*switch));
        CHOSEN.set(Some(switches));
    }
}

// Blasts.

/// A packet, just before the game handles it: the blast is felt from the next tick on, so its
/// own sound comes through whole.
pub(super) fn packet(game: &Game<'_>, packet: &ClientboundPlayPacket) {
    let ClientboundPlayPacket::Explode(blast) = packet else {
        return;
    };
    // A wind charge's burst scatters no blocks, and is a puff of air.
    if !(on(EARS) || on(KICK)) || game.options.split_guest || blast.block_particles.is_empty() {
        return;
    }
    let Some(eye) = game.eye_position() else {
        return;
    };
    let away: [f64; 3] = std::array::from_fn(|i| blast.center[i] - eye[i]);
    let distance = away.iter().map(|d| d * d).sum::<f64>().sqrt();
    let strength = motion::strength(distance, blast.radius);
    if strength > BLAST.get().map_or(0.0, |(s, _)| s) {
        BLAST.set(Some((strength, motion::side(game.yaw, away[0], away[2]))));
    }
}

/// The kick, added to what other mods ask for. The engine scales it by Distortion Effects.
pub(super) fn shake(game: &Game<'_>, partial: f32, shake: &mut NativeShake) {
    if !on(KICK) || game.options.split_guest {
        return;
    }
    if let Some((pitch, roll)) = VIEW.with_borrow(|view| view.kick.turn(partial)) {
        shake.pitch += pitch;
        shake.roll += roll;
    }
}

// Elytra banking.

/// The view's own pose with the roll over it. Only the picture turns: aim, movement and packets
/// read `yaw` and `pitch`, which stay as they are.
pub(super) fn bank(pose: glam::Mat4, game: &Game<'_>, partial: f32) -> glam::Mat4 {
    if !on(BANK)
        || game.options.split_guest
        || game.player.is_none()
        || !game.camera_type.first_person()
        || game.camera_mob().is_some()
    {
        return pose;
    }
    let roll = VIEW.with_borrow(|view| view.bank.roll(partial));
    if roll == 0.0 {
        return pose;
    }
    let roll = roll * game.screen_effect_scale().clamp(0.0, 1.0);
    glam::Mat4::from_rotation_z(roll.to_radians()) * pose
}

// Breath, drips and sparks.

fn body_tick(game: &mut Game<'_>) {
    let mut puffs: [Option<Puff>; body::MOST] = [None; body::MOST];
    let mut count = 0;
    {
        let game = &*game;
        let first_person = game.camera_type.first_person() && game.camera_mob().is_none();
        let player = game.player.as_ref().filter(|p| {
            !p.health.dead_or_dying()
                && !game.spectator()
                && game.potions.effects.get("invisibility").is_none()
        });
        let player = player.map(|p| body::Player {
            feet: [p.position.x, p.position.y, p.position.z],
            eye: f64::from(p.dimensions.eye_height),
            height: f64::from(p.dimensions.height),
            yaw: game.yaw,
            pitch: game.pitch,
            first_person,
            cold: SIGHTS.with_borrow(|sights| sights.cold),
            in_water: p.fluids.was_touching_water,
            under_water: p.fluids.was_eye_in_water,
            sprinting: p.sprinting,
        });
        let near = game.player.as_ref().map(|p| p.position);
        // The player's own cart first.
        let own = game.carts.iter().filter(|c| Some(c.id) == game.riding);
        let others = game.carts.iter().filter(|c| Some(c.id) != game.riding);
        let carts = own
            .chain(others)
            .map(|c| Cart {
                at: [c.position.x, c.position.y, c.position.z],
                moved: [
                    c.position.x - c.previous.x,
                    c.position.y - c.previous.y,
                    c.position.z - c.previous.z,
                ],
            })
            .filter(|c| c.fast() && near.is_some_and(|p| within(c.at, [p.x, p.y, p.z])))
            .filter(|c| on_rail(game, c.at))
            .take(CARTS);
        BODIES.with_borrow_mut(|body| {
            body.tick(player.as_ref(), carts, |puff| {
                if let Some(place) = puffs.get_mut(count) {
                    *place = Some(puff);
                    count += 1;
                }
            });
        });
    }
    for puff in puffs.into_iter().flatten() {
        let options = match puff.kind {
            Kind::Breath => ParticleOptions::simple(ParticleType::WhiteSmoke),
            Kind::Wisp => ParticleOptions::dust([0.92, 0.95, 1.0], 0.35),
            Kind::Drip => ParticleOptions::simple(ParticleType::FallingWater),
            // Not ElectricSpark: it lives 2 or 3 ticks and never showed in the game.
            Kind::Spark => ParticleOptions::simple(ParticleType::Crit),
        };
        game.native_add_particle(&options, puff.at, puff.velocity);
    }
}

fn within(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>() <= CARTS_WITHIN * CARTS_WITHIN
}

/// Whether a cart at `at` stands on rails: in its own block, or the one below on a slope.
fn on_rail(game: &Game<'_>, at: [f64; 3]) -> bool {
    let [x, y, z] = at.map(|v| v.floor() as i32);
    let rail = |y| game.res.facts().get(game.world.block(x, y, z)).name.ends_with("rail");
    rail(y) || rail(y - 1)
}

// Petting.

pub(super) fn key(game: &mut Game<'_>, key: &str, pressed: bool) {
    if !pressed
        || !on(PETS)
        || game.options.split_guest
        || game.player.is_none()
        || !game.native_playing()
        || game.screen_over_playing()
        || game.spectator()
        || NOW.get() < NEXT_PAT.get()
        || key != game.native_mod_key(ID, PET_KEY[0], PET_KEY[2])
    {
        return;
    }
    let Some((index, distance, _)) = game.mob_hit_within(PET_REACH) else {
        return;
    };
    if !game.before_block(distance) {
        return;
    }
    let Some(mob) = game.mobs.get(index) else {
        return;
    };
    let Some((sound, event)) = moments::happy_sound(&mob.kind.id) else {
        return;
    };
    // Not an angry wolf or bee.
    if !mob.alive() || mob.invisible || mob.extra.anger > 0 {
        return;
    }
    // Cats, wolves and farm animals come with voices of their own.
    let event = variant_sound(mob, sound).unwrap_or(event);
    let pitch = if mob.is_baby() && !event.contains("baby") { 1.4 } else { 1.0 };
    let voice = (!mob.silent).then(|| format!("minecraft:{event}"));
    let bounds = mob.bounds();
    let (low, high) = (bounds.min_position(), bounds.max_position());
    let hearts = moments::hearts([low.x, low.y, low.z], [high.x, high.y, high.z]);
    let mouth = [mob.position.x, mob.position.y + f64::from(mob.height()) * 0.8, mob.position.z];

    NEXT_PAT.set(NOW.get() + PET_WAIT);
    let heart = ParticleOptions::simple(ParticleType::Heart);
    for at in hearts {
        game.native_add_particle(&heart, at, [0.0; 3]);
    }
    if let Some(voice) = voice {
        game.native_play_local_sound(&voice, mouth, 0.8, pitch, 0);
    }
}

// Places.

/// Asks where the player is now and then, and starts and ends the name that shows.
fn look_around(game: &Game<'_>, now: u64) {
    SIGHTS.with_borrow_mut(|sights| {
        // Vanilla's title takes the screen.
        let titled = game.titles.time > 0;
        let shown = sights.title.as_ref().is_some_and(|t| {
            on(PLACES) && !titled && places::alpha((now - t.since) as f32).is_some()
        });
        if !shown {
            sights.title = None;
        }
        if let Some(title) = &mut sights.title {
            title.bars = bars(game);
        }
        if now % LOOK != 0 {
            return;
        }
        let Some(player) = &game.player else {
            return;
        };
        let at = [player.position.x, player.position.y, player.position.z];
        // None while the chunk is still on its way.
        let Some(biome) = game.native_biome(at.map(|v| v.floor() as i32)) else {
            return;
        };
        sights.cold = places::is_snowy(&biome);
        let busy = titled || shown || game.debug;
        if on(PLACES) && sights.places.visit(now, &biome, busy) {
            sights.title = title(game, &biome, now);
        }
    });
}

fn title(game: &Game<'_>, biome: &str, since: u64) -> Option<Title> {
    let key = places::key(biome);
    let name = if horizon_client::lang::has(&key) {
        horizon_client::lang::get(&key)
    } else {
        places::plain_name(biome)
    };
    if name.is_empty() {
        return None;
    }
    let width = game.native_text_width(&name);
    Some(Title { name: Text::literal(name), width, since, bars: bars(game) })
}

fn bars(game: &Game<'_>) -> usize {
    game.boss_overlay.bars(horizon_client::boss_overlay::now_millis()).len()
}

/// Drawn with vanilla's title layer, which F1 hides.
pub(super) fn layer(game: &Game<'_>, layer: &str, batch: &mut HudBatch) {
    if layer != "minecraft:title"
        || !on(PLACES)
        || game.options.split_guest
        || game.debug
        || game.titles.time > 0
    {
        return;
    }
    SIGHTS.with_borrow(|sights| {
        let Some(title) = &sights.title else {
            return;
        };
        let age = NOW.get().saturating_sub(title.since) as f32 + game.clock.camera_fraction() as f32;
        // Nearly clear text isn't worth its vertices.
        let Some(alpha) = places::alpha(age).filter(|a| *a > 3) else {
            return;
        };
        let scale = places::scale(batch.scale);
        let Some(top) = places::top(batch.height, title.bars, scale) else {
            return;
        };
        let left = (batch.width - title.width * scale) / 2.0;
        let left = (left * batch.scale).round() / batch.scale;
        let start = batch.vertices.len();
        let color = rgba(255, 255, 255, alpha);
        batch.text_styled(&game.gui.atlas, &title.name, left, top, color, true);
        batch.scale_since(start, left, top, scale, scale);
    });
}

// Mentions.

pub(super) fn chat(game: &mut Game<'_>, system: bool, sender: u128, line: &Text) {
    if system
        || !on(MENTION)
        || game.options.split_guest
        || NOW.get() < NEXT_MENTION.get()
        || sender == game.own_uuid()
    {
        return;
    }
    let named = game
        .remote
        .as_ref()
        .is_some_and(|remote| moments::mentions(&line.plain(), &remote.session.name, sender == 0));
    if !named {
        return;
    }
    if let Some(eye) = game.eye_position() {
        NEXT_MENTION.set(NOW.get() + MENTION_WAIT);
        let chime = "minecraft:block.amethyst_block.chime";
        game.native_play_local_sound(chime, eye, MENTION_VOLUME, 1.2, 0);
    }
}
