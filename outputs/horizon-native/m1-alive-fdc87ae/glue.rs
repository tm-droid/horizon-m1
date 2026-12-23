// M1 Alive's side of the game: reads `Game`, keeps the mod's state, and adds and draws what the
// other files decide. The state is the window thread's; servers run on threads of their own,
// where every feature stays off. Splitscreen's guest shares the window's thread, so it has none
// of the features.

use super::m1_alive::{self as alive, BIRDS, DUST, FEATURES, ID, LEAVES, Random, SHORE, STARS};
use super::m1_alive_dust::{self as dust, Motes, Pace};
use super::m1_alive_shore::{self as shore, Ground, Shore};
use super::m1_alive_sky::{Allowed, Eye, Sky};
use super::native_hooks::NativeMod;
use super::Game;
use horizon_client::camera::depth_far;
use horizon_client::particles::{ParticleOptions, ParticleType};
use horizon_client::world_primitives::WorldPrimitives;
use std::cell::{Cell, RefCell};
use std::sync::LazyLock;

type Switches = [bool; FEATURES.len()];

/// The height of the sea's top blocks in the normal world. A client isn't told another.
const SEA: i32 = 62;
/// Shores are looked for only this near the sea's height, in blocks.
const SEA_NEAR: f64 = 24.0;
const WASH: &str = "minecraft:block.water.ambient";
/// Quiet, and as low as the engine plays it.
const WASH_VOLUME: f32 = 0.14;
const WASH_PITCH: f32 = 0.5;
/// Half a mote's size, in blocks.
const MOTE: f64 = 0.011;
/// Dry leaves where the biome gives no colour.
const LEAF: u32 = 0xA3_7546;

/// `HORIZON_ALIVE_TEST=1`: birds and shooting stars at any time and in any weather, two seconds
/// apart, ahead of the player.
static TEST: LazyLock<bool> =
    LazyLock::new(|| std::env::var("HORIZON_ALIVE_TEST").is_ok_and(|v| v == "1"));

thread_local! {
    /// The features that run: all off until the first client tick, and with the mod turned off.
    static ON: Cell<Switches> = const { Cell::new([false; FEATURES.len()]) };
    /// The settings page's switches, once read.
    static CHOSEN: Cell<Option<Switches>> = const { Cell::new(None) };
    static STATE: RefCell<State> = const { RefCell::new(State::new()) };
}

struct State {
    random: Option<Random>,
    /// Ticks the window's game has run, not counting those it was paused for.
    now: u64,
    /// How far the sky's light is darkened.
    darken: i32,
    /// The player's eyes are under water, where foam isn't seen.
    under: bool,
    shore: Shore,
    sky: Sky,
    dust: Pace,
    motes: Motes,
    splash: Pace,
    wash: Pace,
    leaf: Pace,
}

impl State {
    const fn new() -> Self {
        Self {
            random: None,
            now: 0,
            darken: 0,
            under: false,
            shore: Shore::new(),
            sky: Sky::new(),
            dust: Pace::new(),
            motes: Motes::new(),
            splash: Pace::new(),
            wash: Pace::new(),
            leaf: Pace::new(),
        }
    }

    /// Nothing from one level is left in the next.
    fn leave(&mut self) {
        self.shore = Shore::new();
        self.sky = Sky::new();
        self.motes = Motes::new();
    }
}

fn chosen(game: &Game<'_>) -> Switches {
    CHOSEN.get().unwrap_or_else(|| {
        let read = FEATURES.map(|(key, _)| alive::is_on(game.native_setting(ID, key).as_deref()));
        CHOSEN.set(Some(read));
        read
    })
}

pub(super) fn level_load(game: &Game<'_>) {
    if game.native_window() && !game.options.split_guest {
        STATE.with_borrow_mut(State::leave);
    }
}

/// The end of a client tick, which also comes while the game is paused or at the title.
pub(super) fn tick(game: &mut Game<'_>) {
    if game.options.split_guest {
        return;
    }
    let switches = if game.native_on(ID) { chosen(game) } else { [false; FEATURES.len()] };
    ON.set(switches);
    if game.player.is_none() {
        STATE.with_borrow_mut(State::leave);
        return;
    }
    if game.pause {
        return;
    }
    STATE.with_borrow_mut(|state| {
        state.now += 1;
        for pace in [&mut state.dust, &mut state.splash, &mut state.wash, &mut state.leaf] {
            pace.tick();
        }
        // All of it belongs to the Overworld.
        if game.native_dimension() != "minecraft:overworld" {
            state.leave();
            return;
        }
        let Some(eye) = game.eye_position() else {
            return;
        };
        let mut random = state.random.unwrap_or_else(|| {
            let time = std::time::SystemTime::UNIX_EPOCH.elapsed();
            Random::new(time.map_or(1, |t| t.subsec_nanos()))
        });
        let mut roll = || random.roll();
        let light = game.native_light(eye.map(|v| v.floor() as i32));
        sky_tick(game, state, switches, eye, light, &mut roll);
        if switches[SHORE] && (eye[1] - f64::from(SEA)).abs() <= SEA_NEAR {
            shore_tick(game, state, eye, &mut roll);
        } else if !state.shore.edges().is_empty() {
            state.shore = Shore::new();
        }
        state.motes.tick();
        if switches[DUST] && alive::dusty(light) && state.dust.ready() {
            dust_tick(game, state, eye, &mut roll);
        }
        if switches[LEAVES] && state.leaf.ready() {
            leaf_tick(game, state, &mut roll);
        }
        state.random = Some(random);
    });
}

// Options > Mods.

pub(super) fn list(mods: &mut Vec<NativeMod>) {
    mods.push(NativeMod {
        id: ID.to_owned(),
        title: alive::TITLE.to_owned(),
        description: alive::DESCRIPTION.to_owned(),
        keys: Vec::new(),
    });
}

pub(super) fn settings(game: &Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    if mod_id == ID {
        buttons.extend(alive::buttons(chosen(game)));
    }
}

pub(super) fn settings_click(game: &Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    let mut switches = chosen(game);
    if let (Some(switch), Some((key, _))) = (switches.get_mut(button), FEATURES.get(button)) {
        *switch = !*switch;
        game.native_set_setting(ID, key, alive::setting(*switch));
        CHOSEN.set(Some(switches));
    }
}

// The sky.

fn sky_tick(
    game: &Game<'_>,
    state: &mut State,
    switches: Switches,
    eye: [f64; 3],
    light: (u8, u8),
    roll: &mut impl FnMut() -> f64,
) {
    if !switches[BIRDS] {
        state.sky.no_birds();
    }
    if !switches[STARS] {
        state.sky.no_stars();
    }
    let test = *TEST;
    let (day, (rain, _)) = (game.native_day_time(), game.native_weather());
    let allowed = Allowed {
        birds: switches[BIRDS] && (test || alive::bird_weather(day, rain)),
        stars: switches[STARS] && (test || alive::star_weather(day, rain)),
        open: test || light.1 >= 10,
        test,
    };
    // Only `draw` needs the last two.
    let eye = Eye { at: eye, yaw: game.yaw, pixels: 0.0, far: 0.0 };
    state.sky.tick(&eye, allowed, roll);
}

// Shores.

fn shore_tick(
    game: &mut Game<'_>,
    state: &mut State,
    eye: [f64; 3],
    roll: &mut impl FnMut() -> f64,
) {
    state.darken = game.sky_darken();
    state.under = game.player.as_ref().is_some_and(|p| p.fluids.was_eye_in_water);
    {
        let game = &*game;
        let facts = game.res.facts();
        let look = |x: i32, z: i32| {
            let block = facts.get(game.world.block(x, SEA, z));
            let ground = match &*block.name {
                "minecraft:water" if block.fluid_level == 8 && !block.fluid_falling => Ground::Water,
                "minecraft:sand" | "minecraft:red_sand" | "minecraft:gravel" => Ground::Beach,
                _ => return Ground::Other,
            };
            if game.world.is_air(game.world.block(x, SEA + 1, z)) { ground } else { Ground::Other }
        };
        // Biomes come four blocks at a time, and their names cost a string each.
        let last = Cell::new(None::<(i32, bool)>);
        let light = |x: i32, z: i32| {
            let waves = match last.get() {
                Some((quart, waves)) if quart == x >> 2 => waves,
                _ => {
                    let biome = game.native_biome([x, SEA, z]);
                    let waves = biome.is_some_and(|b| alive::has_waves(&b));
                    last.set(Some((x >> 2, waves)));
                    waves
                }
            };
            waves.then(|| game.native_light([x, SEA + 1, z]))
        };
        let center = [eye[0].floor() as i32, eye[2].floor() as i32];
        state.shore.scan(center, SEA, look, light);
    }
    if state.under || !(state.splash.ready() || state.wash.ready()) {
        return;
    }
    // The nearest wave that reaches the beach in this tick.
    let time = state.now as f64;
    let away = |at: [f64; 3]| (at[0] - eye[0]).hypot(at[2] - eye[2]);
    let landed = state
        .shore
        .edges()
        .iter()
        .filter(|edge| edge.lands(time) && away(edge.middle()) <= dust::WASH_REACH)
        .min_by(|a, b| away(a.middle()).total_cmp(&away(b.middle())));
    let Some(edge) = landed else {
        return;
    };
    let ([x, y, z], [dx, dz]) = (edge.middle(), shore::SIDES[edge.side].map(f64::from));
    if state.wash.ready() {
        state.wash.spend(dust::WASH_PACE);
        game.native_play_local_sound(WASH, [x, y, z], WASH_VOLUME, WASH_PITCH, 0);
    }
    if state.splash.ready() {
        state.splash.spend(dust::SPLASH_PACE);
        // Somewhere along the edge, thrown at the beach.
        let along = roll() - 0.5;
        let at = [x + dz.abs() * along, y + 0.02, z + dx.abs() * along];
        let splash = ParticleOptions::simple(ParticleType::Splash);
        game.native_add_particle(&splash, at, [-dx * 0.04, 0.0, -dz * 0.04]);
    }
}

// Dust and leaves.

fn dust_tick(
    game: &Game<'_>,
    state: &mut State,
    eye: [f64; 3],
    roll: &mut impl FnMut() -> f64,
) {
    let at = dust::mote(eye, roll);
    let block = at.map(|v| v.floor() as i32);
    // Air of either kind.
    let air = game.native_block(block).ends_with("air");
    if !air || game.native_light(block).1 != 0 {
        return;
    }
    state.dust.spend(dust::DUST_PACE);
    let light = game.native_light(block);
    state.motes.add(at, light, roll);
}

fn leaf_tick(game: &mut Game<'_>, state: &mut State, roll: &mut impl FnMut() -> f64) {
    let Some(player) = game.player.as_ref().filter(|p| p.sprinting) else {
        return;
    };
    let feet = [player.position.x, player.position.y, player.position.z];
    let [x, y, z] = feet.map(|v| v.floor() as i32);
    if game.spectator() || game.native_block([x, y, z]) != "minecraft:leaf_litter" {
        return;
    }
    state.leaf.spend(dust::LEAF_PACE);
    let biome = game.world.chunks.get(&(x >> 4, z >> 4)).map(|chunk| chunk.biome(x, y, z));
    let color = biome
        .and_then(|biome| game.native_biome_tint(biome, x, z))
        .map_or(LEAF, |colors| colors.dry_foliage & 0xFF_FFFF);
    let leaf = ParticleOptions::colored(ParticleType::TintedLeaves, dust::tint(color, roll()));
    let at = dust::leaf(feet, game.yaw, roll);
    game.native_add_particle(&leaf, at, [0.0; 3]);
}

// Drawing.

/// Once a frame while the world is drawn. Adds nothing, and so allocates nothing, when there is
/// neither foam nor anything in the sky.
pub(super) fn primitives(
    game: &Game<'_>,
    partial: f32,
    camera: [f64; 3],
    primitives: &mut WorldPrimitives,
) {
    if game.options.split_guest || !game.native_window() {
        return;
    }
    let switches = ON.get();
    if !(switches[SHORE] || switches[BIRDS] || switches[STARS] || switches[DUST]) {
        return;
    }
    // The last frame's view: near enough for a width in pixels and for what is behind.
    let Some((_, yaw, pitch, fov)) = game.locator_camera else {
        return;
    };
    STATE.with_borrow(|state| {
        let partial = f64::from(partial);
        if switches[SHORE] && !state.under {
            let time = state.now as f64 + partial;
            for edge in state.shore.edges() {
                if !shore::ahead(edge.middle(), camera, yaw, pitch) {
                    continue;
                }
                let bright = alive::brightness(edge.light, state.darken);
                edge.foam(time, camera, |strip| {
                    primitives.filled_box(strip.min, strip.max, foam(strip.alpha, bright));
                });
            }
        }
        if switches[DUST] {
            for mote in state.motes.iter() {
                let (at, strength) = mote.show(partial);
                let bright = alive::brightness(mote.light, 0);
                let part = |v: f32| (v * bright) as u32;
                let color = ((strength * 130.0) as u32) << 24
                    | part(255.0) << 16
                    | part(238.0) << 8
                    | part(205.0);
                primitives.filled_box(at.map(|v| v - MOTE), at.map(|v| v + MOTE), color);
            }
        }
        if state.sky.is_empty() {
            return;
        }
        let height = game.renderer.as_ref().map_or(1080, |r| r.config.height);
        let far = depth_far(game.terrain_distance(), game.settings.cloud_range);
        let eye = Eye {
            at: camera,
            yaw,
            pixels: f64::from(height) / (2.0 * (f64::from(fov).to_radians() / 2.0).tan()),
            far: (f64::from(far) * 0.8).min(1600.0),
        };
        state.sky.draw(&eye, partial, |line| {
            primitives.line(line.from, line.to, line.color, line.width);
        });
    });
}

/// Foam's ARGB. A flat box shows both its faces, one over the other, so each gets less than the
/// strength they have together.
fn foam(alpha: f32, bright: f32) -> u32 {
    let one = 1.0 - (1.0 - alpha.clamp(0.0, 1.0)).sqrt();
    let part = |v: f32| (v * bright) as u32;
    ((one * 255.0) as u32) << 24 | part(238.0) << 16 | part(246.0) << 8 | part(250.0)
}
