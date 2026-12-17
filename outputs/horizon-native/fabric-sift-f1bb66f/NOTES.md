# fabric-sift (on f1bb66f, last in m1-f1bb66f-stack.txt)

Lets Horizon join a Fabric 26.3 server running mods it has content for, and hands that server's
modded entities and payloads to linked Horizon mods. Made for The Sift 2.0.6 + GeckoLib 5.5.7 +
Fabric API, with the mods in `mods/native/geckolib` and `mods/native/the_sift_geckolib`
(m1-mods-f1bb66f.tsv). The full write-up of the engine work, its tests and its guesses is the
Sift build's README (`patches/sift-build/README.md` in the project files, beside
`horizon-sift.patch`); this patch is that patch's engine part, plus automatic Fabric mode.

## What is in it

- Fabric's configuration handshake (`horizon-protocol/src/modded_servers/`): reads the server's
  register, mod protocols and registry sync (split payloads too), claims no mod it lacks, names
  itself "horizon". A sync with modded entries is accepted when the option is on: the server's
  ids are matched to Horizon's or to placeholders from the content manifests (`fabric_registry.rs`)
  and every packet is renumbered from then on (`adapter/translate/fabric.rs`).
- The Sift's content (blocks, fluids, items, entity types, data components, serializers) read from
  manifests (`mod-content/*.json`, format 1); the 16 GeckoLib entity types arrive under the types a
  linked mod declares, with all their entity data.
- Mods receive modded entities and raw payloads: modded entity data values go out on the
  serializer's raw channel; `play_raw_client` channels are delivered from any server; the client
  names its raw channels in play's `minecraft:register`; `net/entity_mirror.rs` repeats what the
  server says about entities of a mod-declared type on `<ns>:entity/<path>`.
- `servers.dat` key `horizonFabricRegistrySync` and env `HORIZON_FABRIC_REGISTRY_SYNC` +
  `HORIZON_MOD_CONTENT` (the explicit option; still works, accepts any sync).

## New here: automatic Fabric mode

`fabric_registry::join_options`: with no explicit option, the client looks for installed manifests
(`installed_manifests`): `mod-content/*.json` beside `servers.dat`, and
`horizon-native-mods/<id>/mod-content/*.json` beside `servers.dat` and beside the executable (where
build-m1-f1bb66f.py lays out each linked mod's package, `mod-content/` included). If there are any,
the connection gets the automatic option (`FabricAccept::installed`, `automatic: true`, `covers` =
the namespaces the manifests describe: their mod ids and every entry's namespace). On the server's
registry sync (`join.rs`), it is accepted only if the server requires at least one modded namespace
and every one is covered (`FabricAccept::takes`); otherwise the join goes on exactly as without the
option: a sync with nothing modded completes, a modded one leaves with the list of missing mods.
Horizon's built-in GeckoLib component does not count as installed: GeckoLib's own package ships
`geckolib.json`. A manifest that can't be read means no automatic option (logged). The explicit
servers.dat route now also reads the package manifests.

With manifests installed, every join to a server of the pinned version goes through a pass-through
adapter session (`Connection::adapt_modded`) until a remap is installed: packets pass unchanged
(serverbound ones are copied once). Older-version servers and the friend world are untouched.

## Left out of this patch (kept with the mods' sources)

- The mods (`mods/geckolib-core`, `mods/geckolib`, `mods/the-sift`), `crates/horizon-sift-game` and
  their workspace members: here the mods are packages in `mods/native/` that the build script links.
- The end-to-end test with the real GeckoLib and Sift mods (`a_sift_blub_spawns...`) and the
  shipped-manifest test in `net/fabric_mod_tests.rs`, with the dev-dependencies they needed in
  `horizon-client-lib/Cargo.toml` (the engine can't depend on mod packages that are staged later).
  The engine's own end-to-end test with a test mod stays. Cargo.lock edits are left to cargo.

## Applied

On clean f1bb66f after the whole stack: applies with no conflicts (the original Sift patch applied
to the stack unchanged; nothing in the M1 patches touches the same lines).

## Tests (cloud, Linux, 2026-12-17)

- `cargo test -p horizon-protocol --lib` (skipping `deeply_nested_bundles_still_decode` and
  `items_nested_without_end_are_refused_instead_of_overflowing_the_stack`, which overflow at f1bb66f
  too): 613 passed, 18 ignored. New: `installed_manifests_turn_fabric_mode_on_only_for_a_server_they_cover`
  (covered: Install + sync complete; one mod missing: leaves with the list; nothing modded: not taken;
  no or broken manifests: no option), and `the_option_is_off_unless_turned_on_for_that_server` now
  checks the automatic option for a plain entry.
- `cargo test -p horizon-client-lib --lib -- net::`: 85 passed, 4 ignored.
- clippy: no warnings in the changed files; `cargo fmt --check` clean for horizon-protocol, and for
  the changed client files (horizon-client-lib's remaining fmt diffs are in M1's cem.rs/render.rs).

## Guesses

- A real server's required namespaces are only `the_sift` and `geckolib` (Fabric API registers
  nothing synced and declares no required mod protocol). If it also names another, auto mode stays
  off and the leave message lists it; the explicit option still works.
- Coverage is by namespace, not by entry: a server running a newer Sift with new entries is still
  taken (the new entries become placeholders, as with the explicit option).
