# Notices

GeckoLib for Horizon. MIT (see `LICENSE`; `NOTICE` is the port's own notice, kept unchanged).

- GeckoLib (https://github.com/bernie-g/geckolib) by Tslat, Zigy, Witixin, Gecko (bernie-g) and
  contributors, MIT.
- Rust port from the Sunrise engine by the Sunrise contributors and Xmilon, MIT.
- `geckolib-core/`: the engine-independent part of that port (Bedrock geo/animation loading,
  Molang, keyframe sampling, controllers, caches, GeckoLib's payload codecs), vendored here
  unchanged except for the 5.5.7 wire fixes. Same licence and authors.
- `src/`: the Horizon adapter (Horizon mod SDK at f1bb66f), with the GeckoLib 5.5.7 fixes so
  its payloads match what a Fabric server running GeckoLib 5.5.7 sends.
- `mod-content/geckolib.json`: what GeckoLib 5.5.7 registers in synced registries (one data
  component), read from the geckolib-fabric 5.5.7 jar. Read by the client when joining a Fabric
  server, so Fabric mode can turn on by itself for a server whose mods are all covered.

Package moved here from the Horizon Sift build (`mods/geckolib`, `mods/geckolib-core`); only
the paths in `Cargo.toml` and the test fixture paths in `src/renderer.rs` changed.
