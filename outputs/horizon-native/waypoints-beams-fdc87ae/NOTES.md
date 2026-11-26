# waypoints-beams (uncompiled)

Patch for the Nirokx waypoints mod (bundle `Nirokx__horizon-waypoints/mixins/waypoints`, MIT), Horizon base fdc87ae.
Apply from the bundle dir: `git apply waypoints-beams.patch` (paths are `a/runtime.rs` etc.). Not built, not run.

## What
- Beacon beam per visible waypoint of the current dimension, in its colour. Hidden within 2 blocks, smoothstep to full at 8. Full up to 96 blocks, dims to 45% at 512, none beyond. Death waypoints: muted red `0x9A4848` at half opacity. Beam is depth tested (like a real beacon), height `320 - y` clamped 16..1024.
- Off-screen / behind-camera edge arrows (rotated-square triangle, black outline, waypoint colour, deaths `0xB86060`) with the distance text beside it on the inward side. Clamped to an inset rect: 18 px sides and top, 64 px bottom (hotbar, status and XP bars). Max 16 arrows. Only when `game.screen == Screen::Playing` and no mod screen is open.
- Settings "Beams: ON/OFF" and "Edge arrows: ON/OFF" (buttons 2 and 3), stored as `native_setting` keys `beams` and `arrows`, read once like `labels`/`deaths`. Default ON.

## Why these choices
- `Beam` takes an ARGB colour whose alpha scales the beacon's own, so fade and dim are done through alpha: no extra geometry.
- `Draw` has only Fill and Text, so the arrow is built from small fills (36 per arrow at most).
- Per frame cost is O(waypoints); beams use a callback (no Vec), arrows reuse the label projection basis. No threads, no IO.

## Where (b/ files)
- `beams.rs` (new): hook helper `waypoints_beams`.
- `horizon-mixin.toml`: new injection `beams`, HEAD of `Game::native_world_primitives`.
- `runtime.rs`: consts 34-52; `State.beams/arrows` ~259; `State::beams` 1037; `State::arrows` 1058; `beam_alpha` 1346; `push_arrow` 1361; labels 1388/1392.
- `hud.rs`: arrows appended to the label draws. `frame.rs`: reads the two settings. `settings.rs`, `click.rs`: 4 buttons.

## Hook checked in R
`pub(super) fn native_world_primitives(&self, partial: f32, camera: [f64; 3], primitives: &mut WorldPrimitives)`; primitive used: `WorldPrimitives::beam(&mut self, base: [f64; 3], height: u32, color: u32)`.

## Not verified
Compile and type check (only `rustc -Z unpretty=normal` parse), arrow look and rotation sign, beam height/alpha look, `game.screen` and `Screen` visibility from the injected helpers (frame.rs already uses `Screen::Dead`).

## Visual gate checklist
- [ ] Beam colour matches the waypoint colour; death beam is dim red.
- [ ] Beam fades out when walking to within ~6 blocks; reappears moving away; thins out toward 512.
- [ ] Waypoint behind the camera: arrow at the edge pointing the way to turn; turning toward it brings it in and the label replaces the arrow.
- [ ] No arrows with inventory, pause, chat or the waypoint list open.
- [ ] Bottom arrows stay above the hotbar and status bars.
- [ ] Toggling Beams / Edge arrows in Options > Mods works and survives a restart.
