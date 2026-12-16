# Notices

Crosshair Indicator is CayMac97's Horizon mod `crosshair-indicator` (MIT, see `LICENSE`), moved
from its old source-patch form (`mixins/crosshair_indicator`) onto the official mod SDK. It now
draws right after vanilla's crosshair layer (`gui_layer_post`), so it sits with the crosshair.

- `src/logic.rs` keeps CayMac97's styles, colour themes, shapes and cooldown bar.
- Its toggle key was unbound by default; the on/off switch is the SDK settings page now.
- F3's debug crosshair is detected the way the SDK offers: the debug screen taking the top-left corner.
