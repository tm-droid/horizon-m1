# Notices

Status Effect HUD is CayMac97's Horizon mod `status-effect-hud` (MIT, see `LICENSE`), moved
from its old source-patch form (`mixins/status_effect_hud`, injected into `game.rs`) onto the
official mod SDK so it links into an M1 build without patching the game.

- `src/logic.rs` is CayMac97's `runtime.rs` (timer format and colours, Roman numerals, bar
  progress) with the old settings-menu plumbing removed. One change: an effect's longest
  duration is forgotten once the effect ends, so a later, shorter dose starts its bar full.
- `src/lib.rs` redoes CayMac97's `glue.rs` with SDK calls. The SDK exposes no effect colour,
  so the bar colours of vanilla's effects are listed in `logic.rs` (Minecraft's own values);
  a mod's effect gets green, red or blue by its category.
- The SDK exposes no tick rate, so timers count 20 ticks a second, and the last-ten-seconds
  flash follows the clock instead of game ticks.
