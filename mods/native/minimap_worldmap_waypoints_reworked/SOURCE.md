# Source

Minimap, Worldmap and Waypoints Reworked 0.7.18 (GPL-3.0-only, see LICENSE and NOTICE), from
github.com/Gurov08ruS/Minimap-Worldmap-and-waypoints-reworked at commit dc5a921 ("for Horizon Nightly f1bb66f"), packed flat with the
project's own `tools/package.py --project` (the form the launcher stages). Nothing here is changed.

M1 links it two ways (`outputs/horizon-runtime/build-m1-f1bb66f.py`): the `Hooks` crate like any trait
mod, and its `[[native.module]]` / `[[native.mixin]]` rows applied to the game source with horizon-mixins
before the build. Because the mod is GPL-3.0-only, an M1 binary with it linked is GPL-3.0 too.
