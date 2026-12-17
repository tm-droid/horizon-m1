# mod-the-sift: The Sift 2.0.6's creatures for Horizon

The Sift (Fabric, Minecraft 26.3, mod id `the_sift`, by Mielon, MIT) draws its creatures with
GeckoLib 5.5.7. This client-only Horizon mod (`the_sift_geckolib`) registers a
`geckolib::GeoEntityRenderer` for each of them. It depends on the `geckolib` library mod
(`../geckolib`, with the 5.5.7 fixes applied, over the vendored `../geckolib-core`).

Each renderer is converted by hand from the jar's bytecode (`*Renderer`, `*Model`, the layers
and the entity's `registerControllers`). The conversion keeps the model, animation and texture
paths, the scale, the shadow radius (as data; see below), the layers, the head handling, and
each controller's name, transition ticks and predicate.

The assets in `assets/the_sift/` are copied unchanged from `the_sift-2.0.6.jar`: 16 geometry
files, 16 animation files and 25 entity textures. `LICENSE_the_sift` is the jar's MIT notice.

## Coverage

These 16 entity types are covered, in `TheSiftClient` order:

| Type | Model / animations | Scale | Shadow | Controllers (transition ticks) | Layers |
|---|---|---|---|---|---|
| `singer` | `entity/singer` | 1 | 0 | `singer_sequence` (0), phase-locked | soul block on `held_soul` |
| `echo_golem` | `entity/echo_golem` | 1 | 0.72 | `mission` (4), `soul_visibility` (0) | `soul_block` bone texture, full bright |
| `blub` | `entity/blub`, `blub_carapace`, `blub_meadows` (by variant) | 1 | 0.3325 | `body` (2), `ears` (1), `antennae` (2) | - |
| `seedling` | `entity/seedling` | 0.8 | 0.336 | `attack_controller` (3), trigger `bite` | - |
| `scavenger` | `entity/scavenger` | 2 | 0.8 | `movement` (4), `combat` (trigger `shoot`) | - |
| `scavenger_projectile` | `entity/pollinator_projectile` | 1 | 0 | `spin` (0) | - |
| `monarch` | `entity/monarch` | 2 | 0.85 | `movement` (3), `combat` (`claw`/`shoot`/`split`), `guard` (`wing_guard`) | - |
| `monarch_echo` | `entity/monarch`, echo texture | 2 | 0.85 | as monarch | emissive `monarch_echo_emissive` |
| `monarch_summon_projectile` | `entity/pollinator_projectile` | 1.5 | 0 | `spin` | - |
| `monarch_explosion_projectile` | `entity/pollinator_projectile` | 1.5 | 0 | `spin` | - |
| `stalker` | `entity/stalker` | 2 | 0.8 | `movement` (3), `combat` (trigger `attack`) | - |
| `nuzzle` | `entity/nuzzle` | 1 | 0.65 x bbWidth / 0.9 | `movement` (0) | tinted `nuzzle_wool` |
| `slabber` | `entity/slabber` | 1 | 0.95 x bbWidth / 1.5 | `movement` (5) | - |
| `nester` | `entity/nester` | 2 | 0.475 | `body` (3), `ram` (0) | - |
| `pollinator` | `entity/pollinator` | 1 | 0.3375 | `body` (3), `mouth` (3) | - |
| `pollinator_projectile` | `entity/pollinator_projectile` | 1 | 0 | `spin` | - |

These are not covered:

- `rift` and `mini_rift`: custom renderers with their own shaders, not GeckoLib renderers. The
  `rift` assets ship but are not registered.
- `dark_sniffer`, the boats and `siftite_return`: vanilla-style renderers, not GeckoLib.
- `sifter_cap` (armour): its renderer is a vanilla code model, and the `armor/sifter_cap` geo
  file in the jar is never loaded. The geo file ships but is not registered, and Horizon's
  GeckoLib port has no armour renderer yet.

## Per-entity notes

Every predicate reads `FrameFacts`, which the renderer attaches to the frame (see "What the
engine must provide"). Synched-data indices are Minecraft 26.3's, and they agree with
`mod-content/the_sift-entity-data.json`:

| Index | Type | Meaning |
|---|---|---|
| 0 | BYTE | shared flags (invisible is 0x20) |
| 9 | FLOAT | health |
| 15 | BYTE | mob flags (aggressive is 0x04) |
| 16 | BOOLEAN | baby |
| 18 | BYTE | tamable flags (tame is 0x04) for the blub; sheep wool for the nuzzle |

Each entity's own indices are listed in `src/facts.rs` (`mod index`).

- **Singer.** `SingerAnimationController` is ported as `AnimationController::with_phase_sync`
  in geckolib-core. The timeline is locked to `sequenceAnimationTick()`, which is computed from
  these indices: SEQUENCE_STARTED (16, BOOLEAN), SEQUENCE_TICK (17, INT), SOUL_EVENT (18,
  BOOLEAN), SOUL_EVENT_PHASE (19, INT), SOUL_EVENT_TICK (20, INT) and HOLDING_SOUL (21,
  BOOLEAN). It also uses the client tick at which 17, 19 and 20 last changed.
  - The timings 148, 161 and 100 ticks are `SingerAnimationTimings` of the shipped file. A test
    checks them against the file.
  - The held soul block is drawn at `held_soul`, scaled 1.75 and full bright. Its key is looked
    up through the host each client tick until it is found.
  - The `soul_light` locator light and `SiftGlowingOutlineLayer` are not drawn.
- **Echo golem.** It reads MISSION (16, INT) and HAS_SOUL (17, BOOLEAN). A horizontal speed
  above 0.0012 counts as walking.
  - The head yaw is clamped to ±55°, and the head x rotation is zeroed.
  - The `soul_block` bone is drawn with the golem's texture at full bright while it has a soul
    and is visible.
- **Blub.**
  - It reads FLAPPING (20), SITTING (21) and VARIANT (22, INT), plus tame (18 & 0x04).
  - The variant picks both the model and the animation file. A blub named "mielon" always
    uses the default variant.
  - The texture follows the variant and whether it is tamed.
  - The ears (or the meadows tail) droop with lost health. The hop speed is
    `clamp(1 + 0.5·h, 1, 1.2)`.
  - The happy trigger is checked in the predicate, as in 5.5.7. Each branch sets its speed as
    the bytecode does.
- **Monarch and monarch echo.**
  - It reads ACTION (16, INT) and DASHING (17, BOOLEAN). Actions 12, 13, 2 and 3 map to split,
    emerge, dive windup and dive.
  - The head follows the look, with pitch clamped to 35° and yaw to 50°.
  - The echo draws the echo texture plus its emissive texture at full bright. In Java the echo
    is translucent.
- **Stalker.** It reads DASHING (16) and runs while aggressive. The head is clamped to 25° and
  40°. DASH_YAW (17) is not used by the renderer.
- **Nester.**
  - It reads ACTION (16): 1 is warning, 2 is ram. The walk speed is `clamp(1 + 3h, 1, 1.8)`.
  - `LowerHead` follows the look. During an action (action not 0), the pitch is dropped and
    the yaw is clamped to 15°.
- **Pollinator.**
  - It reads SPITTING (16). The mouth controller switches its transition between 0 and 3.
  - The body pitch is clamped to ±10°.
- **Nuzzle.** It is a vanilla `Sheep`.
  - The wool byte (18) gives the dye in its low 4 bits and sheared in 0x10. `Wool` is skipped
    when sheared.
  - The grazing head pose uses `NuzzlePose` with `Sheep.getHeadEatAngleScale` and
    `getHeadEatPositionScale`.
  - The wool layer is tinted with `SheepRenderState.getWoolColor`, including the `jeb_`
    rainbow.
- **Slabber.** It reads LICKING (18). The legs swing unless it is licking. A baby is drawn at
  half scale.
- **Seedling and scavenger.** Each has a horizontal-speed threshold of 0.001, and each has its
  triggers.
- **Projectiles.** All of them loop `spin` on the pollinator projectile model, each with its
  own texture.

## Guesses

- The vanilla bodies of `Sheep.getHeadEatAngleScale` and `getHeadEatPositionScale`, the
  `DyeColor` diffuse colours, and `SheepRenderState.getWoolColor` (including white 0xE6E6E6,
  ×0.75, and the jeb cycle with id 0) are written from memory of vanilla. They are not in the
  jar. The jeb blend is a per-channel linear lerp; vanilla may lerp in sRGB.
- The vanilla leg swing is assumed to be `cos(walkPos·0.6662)·1.4·min(walkSpeed, 1)`, read from
  the Nuzzle bytecode.
- When the engine gives no motion, the horizontal speed is estimated as `walkAnimationSpeed / 4`.
  Thresholds such as 0.001 or 0.0012 are then approximate.
- When unknown, `onGround` is assumed true and `jumping` false.
- An unknown change tick counts as 0, matching an unset `*SyncClientTick`.
- The Singer's phase uses the client `tickCount` taken from the render age (`floor(age)`).
- Translucent and emissive render types are drawn as ordinary cutout. FULL_BRIGHT is used where
  5.5.7 uses light 15728640 plus an emissive pipeline.

## What the engine provides, and what it does not yet

1. **Modded entity types reach the renderers.** `data/the_sift/horizon/entity_type/*.json`
   declares the 16 types as content entity types under The Sift's own ids (all with the
   `minecraft:zombie` living template), and the manifest owns the `the_sift` namespace. A Fabric
   server's `the_sift:*` entity then arrives under that type with all its entity data, and the
   renderer registered for it draws it.
2. **GeckoLib payloads from Java servers.** mod-geckolib receives its 12 `geckolib:*` play
   channels as raw channels (`play_raw_client`) and queues them on
   `geckolib::runtime().commands()`.
3. **The facts store** (`the_sift_geckolib::facts::facts()`) is filled by `mirror.rs` from the
   engine's entity mirror (`crates/horizon-client/src/net/entity_mirror.rs`), which repeats what
   the server says about each of these entities on `the_sift:entity/<path>`: synched data
   (BYTE, INT, FLOAT and BOOLEAN where `entity-data/the_sift-entity-data.json` names that
   serializer for the index, each with the `tickCount` it arrived at), delta movement,
   on-ground, the custom name, passengers (blub towers), removal and entity events (the Nuzzle's
   eat event 10).
   Not provided: `jumping`, `navigating` (the Singer), `max_health` (health droops then read as
   full health), `bbWidth`.
4. The partial tick is real (`EntityRenderState.partial`, carried into `Frame.partial`).
5. Not drawn yet:
   - shadow radius;
   - translucent and emissive render types;
   - the glowing outline (`SiftGlowingOutlineLayer`);
   - locator-driven lights (the Singer's `soul_light`).
6. `the_sift:soul_block` in the client's block registry. Until it is there, the Singer's held
   block is not drawn.
7. `the_sift:intro_ready`: `intro.rs` sends it as `SiftIntroClient` does (20 settled ticks in
   `the_sift:the_sift` with no screen open and a block with a collision box within 8 below).
   The server only plays the first-entry intro sound for it; entering the Sift does not wait
   for it.

## Tests

`cargo test -p mod-the-sift` covers the following:

- Every geometry and animation file parses.
- Every animation name a module uses exists in each file that type draws.
- Each type's controllers are driven through 600 random fact states and every trigger. Every
  animation they ask for must exist and must be reached, and the resulting poses must be
  finite.
- Every animation is sampled at five times and gives finite transforms.
- The Singer timings match the shipped file.
- There is one row per type, and every texture a renderer names is shipped as a PNG.
