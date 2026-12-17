# Notices

The Sift: GeckoLib creatures, for Horizon. MIT.

- The Sift (Fabric mod, 2.0.6 for Minecraft 26.3) is by **Mielon**, MIT (see `LICENSE_the_sift`).
  `assets/the_sift/` (GeckoLib models, animations, textures) and the entity facts in
  `entity-data/` and `data/the_sift/horizon/entity_type/` come from or are read from the 2.0.6
  jar; the models, animations and textures are unchanged.
- `src/`: The Sift's GeckoLib renderers and client logic converted for Horizon's GeckoLib port
  (package `geckolib` beside this one), under the same MIT licence.
- GeckoLib (Tslat, Zigy, Witixin, Gecko and contributors; Rust port by the Sunrise contributors
  and Xmilon) is a dependency, not included here: see `../geckolib/NOTICE.md`.
- `mod-content/the_sift.json`: The Sift's blocks, fluids, items and entity types as the server
  syncs them (static reading of the jar). Read by the client when joining a Fabric server, so
  Fabric mode can turn on by itself for a server whose mods are all covered.

Package moved here from the Horizon Sift build (`mods/the-sift`); only `Cargo.toml` paths changed.
See `README.md` for what is drawn and what is not.
