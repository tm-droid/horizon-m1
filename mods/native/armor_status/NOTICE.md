# Notices

Armor Status is CayMac97's Horizon mod `armor-status` (MIT, see `LICENSE`), moved from
its old source-patch form (`mixins/armor_status`, injected into `game.rs`) onto the
official mod SDK so it links into an M1 build without patching the game.

- `src/logic.rs` is CayMac97's `runtime.rs` with the settings plumbing for the old
  settings menu removed (the SDK's settings page does that now). The colour thresholds,
  formats and their tests are unchanged.
- `src/lib.rs` redoes CayMac97's `glue.rs` with SDK calls: the same rows, box, and
  positions. The hotbar positions assume the off hand is on the left (right-handed
  play), as the SDK does not expose the main-arm option.
