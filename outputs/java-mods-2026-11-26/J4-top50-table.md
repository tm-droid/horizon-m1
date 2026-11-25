# J4: top ~50 Fabric/Forge/NeoForge mods by player use, and Horizon coverage (2026-11-26)

DRAFT held in the plan file because plan mode blocked writing outputs/java-mods-2026-11-26/J4-top50.md. Copy it there once approved.

## Method and caveats
- Modrinth: `GET /v2/search` (project_type:mod, index=downloads, limit 100, offsets 0 and 100) and `GET /v2/projects?ids=` on 2026-11-26. Total hits 80,144 mods. Downloads are lifetime and include dependency pulls and modpack installs.
- CurseForge: its API needs a key, and curseforge.com returned 403 to a plain fetch. Lifetime download totals and supported MC versions came from the public cfwidget mirror (api.cfwidget.com/minecraft/mc-mods/<slug>) on 2026-11-26 for 115 hand-picked slugs. This is NOT a full CurseForge top-30 listing: mods I did not guess are missing. Projects that block API distribution (Entity Culling, Simple Voice Chat, FerriteCore, Not Enough Animations, Architectury API main, Balm, Terrablender, Alex's Mobs, Inventory Profiles Next, Sodium Extra) returned 404, so their CF numbers are absent (Modrinth only). CurseForge's own blog (2025-09-01 "Top 25 most popular") ranks JEI, Mouse Tweaks, AppleSkin, Controlling, JourneyMap, Clumps, Waystones, Nature's Compass, Quark, Storage Drawers, Iron Chests, Enchantment Descriptions, JER, BoP, AE2, Better Advancements, Tinkers, Twilight Forest, Comforts, Cooking for Blockheads, IE, Chisel, Thermal Foundation, Botania, Xaero's Minimap; it has no numbers. The 2026 CF 300k-mods post says JEI is the most downloaded mod (over 600M); cfwidget says 651M.
- Ranking = Modrinth lifetime downloads + CurseForge lifetime downloads, deduped by project. Libraries and dependency-only projects are excluded (Appendix A). Mods whose newest build is below 1.21 are excluded (Appendix D), because Horizon carries over from 1.21 and up. CF totals reach back to 2012, so CF-heavy content mods are inflated by 1.12-1.20 history. Treat the order as popularity, not current-version usage.
- Horizon coverage: j0 doc, upstream nightly-2026-11-22-f1bb66f docs, `horizon-launcher mods check --everything` (Modrinth, 26.3 builds; each check downloads one jar into the mod-browser cache, nothing installed), and ATM10 class/tier from docs/modpacks/atm10-mods.csv. "(est.)" means not run through `mods check`; verdict is inferred from the ATM10 class/tier or the mod type.
- Horizon bucket meanings: built-in; native/wasm mod (official horizon-mods or community port in mods.lock.tsv); carry-over Works/Partly (assets+data+registrations ported, Java code not); not covered; not needed (perf mods, pack tooling, formats Horizon reads directly).

## Table A: top 50 features

| # | Name | Downloads: Modrinth / CurseForge / sum | Category | Side | Licence | Horizon today | Best route if not covered | Diff | Note |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Just Enough Items (JEI) | 87M / 651M / 738M | recipe viewer | client: optional / server: optional (MR) | MIT | native/wasm mod (partial) | extend official Recipes native mod: recipe-category + plugin API via mod_api | M | Official `native/recipes` (item panel, recipe pages) covers vanilla recipes; modded recipe types do not exist yet. `mods check`: Doesn't run. |
| 2 | Mouse Tweaks | 66M / 490M / 555M | inventory QoL | client: req / server: unsupp (MR) | BSD-3-Clause | built-in | - | - | Extras page: mouseTweaks + wheel (default off). `mods check`: Doesn't run. |
| 3 | AppleSkin | 101M / 426M / 527M | HUD (food) | client: optional / server: optional (MR) | Unlicense | native/wasm mod | - | - | Community port soufied/AppleSkin-Horizon in mods.lock.tsv. `mods check`: Doesn't run. |
| 4 | Controlling | 43M / 403M / 447M | controls screen search | client: req / server: unsupp (MR) | MIT | not covered | built-in feature (search/filter box + conflict filter on Key Binds) | S | Horizon marks conflicts like vanilla (controllers.md) but no keybind search found in docs. |
| 5 | Clumps | 44M / 382M / 426M | XP orb merging (perf) | client: optional / server: optional (MR) | MIT | not needed (perf) | - | - | ATM10 csv: performance. Horizon only culls orb drawing (performance/experience-orb-culling.md); it does not merge orbs (med). |
| 6 | Sodium | 257M / 167M / 423M | renderer (perf) | client: req / server: unsupp (MR) | Polyform-Shield-1.0.0 | not needed (Horizon replaces) | - | - | Horizon's own renderer; its Video Settings screen replaces Sodium's (graphics.md). Fork ports (Embeddium, Rubidium) fall under the same row. |
| 7 | Xaero's Minimap | 122M / 263M / 385M | minimap + waypoints | client: req / server: optional (MR) | All-Rights-Reserved | native/wasm mod (partial) | finish waypoints/cave mode in the Minimap native mod; entity radar is excluded by the fair-play policy (pvp.md) | M | Official `native/minimap` + community daniliammo/Minimap-Worldmap-and-waypoints-reworked (mods.lock.tsv). Game draws the map (extras.md). `mods check`: Doesn't run. |
| 8 | JourneyMap | 16M / 360M / 376M | minimap + full map + web map | client: optional / server: optional (MR) | All-Rights-Reserved | native/wasm mod (partial) | extend Minimap native mod: full-screen map, waypoints; web map out of scope | L | Same minimap pieces as Xaero. CF 360M lifetime vs MR 16M: CF-heavy audience. |
| 9 | Jade | 75M / 288M / 363M | HUD (block/entity tooltip) | client: optional / server: optional (MR) | CC-BY-NC-SA-4.0 | native/wasm mod | - | - | Community Joeypc6/Jade-Horizon (mods.lock.tsv). Per-mod data providers for other Java mods do not exist. `mods check`: Doesn't run. |
| 10 | Waystones | 28M / 333M / 362M | teleport blocks (content) | client: req / server: req (MR) | All-Rights-Reserved | carry-over Partly (verified) | native port (block entities, menu, teleport, server data); server-side | L | `mods check`: Partly: 20 blocks, 24 items, 41 recipes, 29 loot tables port; 11 blocks with no vanilla block to copy left out. ATM10 csv: content/machines. |
| 11 | ModernFix | 85M / 260M / 345M | perf (load/memory) | client: optional / server: optional (MR) | LGPL-3.0-only | not needed (perf) | - | - | No Modrinth 26.3 build. Horizon has no JVM. |
| 12 | Enchantment Descriptions | 41M / 303M / 344M | tooltips | client: req / server: optional (MR) | LGPL-2.1-only | not covered | native/wasm mod on tooltip hooks + lang file for vanilla enchants | S | ATM10 csv: client-ui/client. Horizon hooks include tooltips (mod-vocab). |
| 13 | ImmediatelyFast | 140M / 200M / 341M | perf (GUI/batching) | client: req / server: unsupp (MR) | LGPL-3.0-or-later | not needed (perf) | - | - | Horizon replaces the GUI renderer. |
| 14 | Nature's Compass | 28M / 311M / 339M | biome search item | client: req / server: req (MR) | CC-BY-NC-SA-4.0 | carry-over Partly (est.) | native port: item + server-side biome search (mod_api world/biome query) | M | ATM10 csv: content/machines. Not run through `mods check`. |
| 15 | Xaero's World Map | 107M / 231M / 338M | full map | client: req / server: optional (MR) | All-Rights-Reserved | native/wasm mod (partial) | as Xaero's Minimap: full-screen map on the minimap tiles | L | Community daniliammo reworked mod claims map + waypoints; official Minimap is corner map only. |
| 16 | FancyMenu | 71M / 235M / 307M | menu customisation | client: req / server: optional (MR) | DSMSLv3.1 | not covered | native mod on screens hooks, a subset (title screen layouts) ; full parity impossible (scripting UI engine) | XL | `mods check`: Doesn't run (156 screens). ATM10 csv: client-ui/client. |
| 17 | Better Advancements | 28M / 261M / 289M | advancement screen | client: req / server: unsupp (MR) | Dont-Be-a-Jerk | not covered | native mod on screens hook replacing the advancements screen | M | ATM10 csv: client-ui/client. |
| 18 | Quark | 27M / 262M / 289M | vanilla-plus (100+ modules) | client: req / server: req (MR) | CC-BY-NC-SA-3.0 | not covered (carry-over unverified) | native port module by module; expect Partly (blocks/items only) | XL | Latest build 1.21.1 (no 26.x). NC licence: port stays local. |
| 19 | Comforts | 25M / 258M / 282M | sleeping bags/hammocks | client: req / server: req (MR) | LGPL-3.0-or-later | carry-over Partly (est.) | native port (sleep hook, items) | M | ATM10 csv: content/logic. No Modrinth 26.3 build (CF has 26.2). |
| 20 | Sophisticated Backpacks | 21M / 259M / 280M | storage (content) | client: req / server: req (MR) | All-Rights-Reserved | carry-over Partly (est.) | native port (menus, capabilities, upgrades, networking) | XL | ATM10 csv: content/deep; Sophisticated Core is its library. |
| 21 | Biomes O' Plenty | 39M / 237M / 276M | worldgen biomes | client: req / server: req (MR) | All-Rights-Reserved | carry-over Partly (est.) | carry-over worldgen data + mod_api programmatic biome modification (gap in fabric-ledger) | L | Needs TerraBlender (library, Java). ATM10 uses Oh The Biomes We've Gone (content/deep), not BoP. |
| 22 | Farmer's Delight | 26M / 246M / 273M | food/farming (content) | client: req / server: req (MR) | MIT | carry-over Partly (est.) | native port (cooking pot, cutting board block entities) | L | ATM10 csv: content/machines. Latest 1.21.1. |
| 23 | Supplementaries | 30M / 236M / 266M | decor/utility (content) | client: req / server: req (MR) | Supplementaries-Team-License | carry-over Partly (est.) | native port (many block entities, entities, Mixins) | XL | ATM10 csv: content/deep. Needs Moonlight Lib. Latest 1.21.1. |
| 24 | Carry On | 28M / 228M / 256M | pick up blocks/mobs | client: req / server: req (MR) | LGPL-3.0-only | not covered | native mod: block-entity NBT pickup/place via mod_api interact hooks | M | Check that block-entity data is exposed to mods (not verified). |
| 25 | Just Enough Resources (JER) | 7M / 248M / 255M | recipe viewer add-on (drops, ores) | client: req / server: unsupp (MR) | Dont-Be-a-Jerk | not covered | add-on for Recipes native mod; needs server loot/worldgen data | M | Needs a JEI-like host first. |
| 26 | Lithium | 146M / 104M / 251M | perf (server logic) | client: optional / server: optional (MR) | LGPL-3.0-only | not needed (perf) | - | - | Horizon has its own Rust simulation. |
| 27 | Create | 28M / 221M / 250M | machines (content) | optional/srv (MR) | Create-Mod-License | carry-over Partly (est.) | native port (kinetics, contraptions, renderers) - years of work; partial subset only | XL | ATM10 csv: content/deep. Latest 1.21.1 (NeoForge); Fabric port 1.20.1. |
| 28 | Storage Drawers | n/a / 244M / 244M | storage (content) | client+server | CF: MIT-style (unchecked) | carry-over Partly (est.) | native port (block entity, menus, capabilities) | L | CF only. Not in ATM10 csv. |
| 29 | Applied Energistics 2 | 6M / 233M / 239M | logistics (content) | client: req / server: req (MR) | Multiple | carry-over Partly (est.) | native port (grid networks, crafting, menus) | XL | ATM10 csv: content/deep. MR project slug ae2. |
| 30 | FTB Quests | n/a / 234M / 234M | quest book | client+server | All-Rights-Reserved | carry-over Partly (est.) | native port (quest data + GUI + server team data) | L | ATM10 csv: content/machines. CF only; needs FTB Teams/Library. |
| 31 | Iron Chests | n/a / 223M / 223M | storage (content) | client+server | CF: GPL/MIT-style (unchecked) | carry-over Partly (est.) | native port (block entities, menus) | M | CF only. Modrinth slug `ironchest` is a different Fabric project. |
| 32 | Sound Physics Remastered | 58M / 158M / 216M | audio (reverb/occlusion) | client: req / server: optional (MR) | GPL-3.0-only | not covered | built-in audio feature (ray-cast reverb in Horizon's audio path) | L | `mods check`: Doesn't run (11 Mixins). |
| 33 | The Twilight Forest | n/a / 214M / 214M | dimension (content) | client+server | CF: unchecked | carry-over Partly (est.) | native port (dimension, mobs, bosses, worldgen) | XL | ATM10 csv: content/deep (by name). CF only; latest 26.2. |
| 34 | ConnectedTexturesMod | n/a / 208M / 208M | connected textures | client | CF: MIT (unchecked) | not needed (built-in formats) | - | - | Horizon reads OptiFine/Continuity/Fusion CTM from resource packs (horizon-optifine). CTM's own JSON format not verified. ATM10 csv: other/none. |
| 35 | Cooking for Blockheads | 1M / 202M / 203M | cooking (content) | client: req / server: req (MR) | All-Rights-Reserved | carry-over Partly (est.) | native port (multiblock kitchen, menus) | L | ATM10 csv: content/machines. |
| 36 | Lootr | 25M / 176M / 201M | per-player loot chests | client: req / server: req (MR) | All-Rights-Reserved | carry-over Partly (est.) | native/wasm mod with loot + container hooks, server side | M | ATM10 csv: content/machines. |
| 37 | Immersive Engineering | n/a / 199M / 199M | machines (content) | client+server | CF: unchecked | carry-over Partly (est.) | native port (multiblocks, renderers) | XL | ATM10 csv: content/deep. CF only; latest 1.21.1. |
| 38 | KubeJS | 23M / 175M / 198M | pack scripting | client: optional / server: optional (MR) | LGPL-3.0-only | not needed (pipeline) | replace with content mods + wasm mods; a JS runtime is impossible without a JVM | - | ATM10 csv: other/none (folded into the pipeline). Latest 26.1.2. |
| 39 | Iris Shaders | 198M / n/a / 198M | shader loader | client: req / server: unsupp (MR) | LGPL-3.0-only | built-in (in progress) | Iris/OptiFine-format loader being rebuilt clean-room (crates/horizon-shaders, spec rev 1); own `.hshader` WGSL format works today | L | docs/cleanroom/README.md: first loader removed 2026-10, rewrite published 2026-11-08. Oculus (Forge port) is legacy 1.20.1. |
| 40 | Fast Leaf Decay | 0M / 196M / 196M | leaf decay speed | client: unsupported / server: unsupported (MR) | MIT | not covered | wasm mod (random tick / leaf decay hook) or built-in server option | S | CF 196M is mostly old versions; MR 0.1M. Latest CF 1.21.10. |
| 41 | Embeddium | 38M / 155M / 194M | renderer (Forge Sodium port) | client: req / server: unsupp (MR) | LGPL-3.0-only | not needed (Horizon replaces) | - | - | Latest 1.21.4; same as Sodium. |
| 42 | Entity Culling | 193M / n/a / 193M | perf (culling) | client: req / server: unsupp (MR) | tr7zw-Protective-License | not needed (Horizon replaces) | - | - | Horizon has its own occlusion culling (native-client.md, architecture.md; med). CF numbers unavailable (project hidden from API). |
| 43 | No Chat Reports | 63M / 127M / 190M | chat signing off | client: optional / server: optional (MR) | WTFPL | not covered | built-in option to not sign chat (Horizon signs like vanilla, microsoft-account.md part d) | S | `mods check`: Doesn't run. ATM10 csv: other/none. |
| 44 | Mekanism | 4M / 180M / 184M | machines (content) | client: req / server: req (MR) | MIT | carry-over Partly (est.) | native port - largest tech mod; subset only | XL | ATM10 csv: content/deep. Latest 1.21.1. |
| 45 | Torchmaster | 3M / 170M / 174M | mob-spawn blocking (content) | client: req / server: req (MR) | MIT | carry-over Partly (est.) | native/wasm mod with mob-spawn hook | M | ATM10 csv: content/logic. Latest 1.21.10. |
| 46 | FerriteCore | 170M / n/a / 170M | perf (memory) | client: optional / server: optional (MR) | MIT | not needed (perf) | - | - | CF numbers unavailable. |
| 47 | Macaw's Bridges | 10M / 160M / 170M | decor blocks (content) | client: req / server: req (MR) | All-Rights-Reserved | carry-over Works (est.) | - | S | ATM10 csv: content/data. Horizon registry already ships Macaw's Trapdoors as a content mod; harness e2e used Macaw's Fences and Walls (mod-browser.md). Not run through `mods check` here. |
| 48 | Mod Menu | 164M / n/a / 164M | mod list screen | client: req / server: unsupp (MR) | MIT | built-in | - | - | Mods screen: title button and Options > Mods, search/sort/config (installing.md). `mods check`: Doesn't run. CF numbers unavailable. |
| 49 | Refined Storage | 3M / 160M / 163M | logistics (content) | client: req / server: req (MR) | MIT | carry-over Partly (est.) | native port (grid, menus) | XL | ATM10 csv: content/deep. Latest 26.1.2 on CF. |
| 50 | Mystical Agriculture | 1M / 150M / 151M | farming (content) | client: req / server: req (MR) | MIT | carry-over Partly (est.) | native port (crops, block entities) | L | ATM10 csv: content/machines. |

Side column from Modrinth client_side/server_side (required/optional/unsupported) where a Modrinth project exists, else my own reading. Licences are SPDX ids from Modrinth where present.

Counts, Horizon today: carry-over Partly 20, not covered 10, not needed 10, native/wasm mod 6, built-in 3, carry-over Works 1

## Appendix A: libraries and dependency-only projects (not features)

Horizon answer for all: "not needed" for the Java library itself. Libraries become Horizon API features (modpacks.md: Curios -> accessory slots, GeckoLib -> animated-model format, Patchouli -> in-game guide format) or native-mod dependencies. `mods check` on GeckoLib: Doesn't run. A mod's required libraries that port nothing are listed "not ported" at install (mod-browser.md).

| Library | Modrinth downloads | Used by |
|---|---|---|
| Fabric API | 292M | every Fabric mod |
| Cloth Config API | 189M | config screens |
| YetAnotherConfigLib (YACL) | 137M | config screens |
| Fabric Language Kotlin | 133M | Kotlin Fabric mods |
| Architectury API | 110M | cross-loader mods |
| Forge Config API Port | 73M | Forge-style configs on Fabric |
| Geckolib | 79M | animated mobs/blocks |
| Text Placeholder API | 77M | text formatting (server mods) |
| Collective | 72M | Serilum mods |
| Puzzles Lib | 68M | Fuzs mods |
| Konkrete | 67M | FancyMenu family |
| Balm | 65M | BlayTheNinth mods (Waystones) |
| CreativeCore | 57M | LittleTiles family |
| Kotlin for Forge | 56M | Kotlin Forge mods |
| Melody | 54M | FancyMenu audio |
| oωo (owo-lib) | 52M | oωo UI mods |
| Bookshelf | 50M | Darkhax mods |
| Fzzy Config | 45M | Fzzy mods |
| Moonlight Lib | 44M | Supplementaries |
| TerraBlender | 44M | biome mods (BoP) |
| Searchables | 43M | search widgets |
| Iceberg | 39M | Grimoire/Prism family |
| Resourceful Lib | 38M | Resourceful mods |
| Patchouli | 38M | guide books |
| YUNG's API | 37M | YUNG worldgen mods |
| libIPN | 37M | Inventory Profiles Next |
| SuperMartijn642's Config Lib | 35M | SuperMartijn642 mods |
| Curios API | 34M | accessory slots |
| MidnightLib | 32M | config |
| Forgified Fabric API | 31M | Fabric mods on Forge |
| playerAnimator | 29M | player animations |
| Indium | 46M | Sodium + Fabric Rendering API |
| Reese's Sodium Options | 90M | Sodium options screen (UI only) |
| MaLiLib | 40M | Litematica/MiniHUD |

## Appendix B: top mods per loader (Modrinth, lifetime downloads, 2026-11-26)

- fabric (49068 mods): Fabric API 292M (lib); Sodium 256M; Iris Shaders 198M; Entity Culling 193M; Cloth Config API 189M (lib); FerriteCore 170M; Mod Menu 164M; Lithium 146M; ImmediatelyFast 140M; YetAnotherConfigLib (YACL) 137M (lib); Fabric Language Kotlin 133M (lib); Xaero's Minimap 122M; [ETF] Entity Texture Features 113M; Architectury API 110M (lib); Sodium Extra 109M; [EMF] Entity Model Features 107M; Xaero's World Map 107M; VeinMiner 107M; AppleSkin 101M; Not Enough Animations 96M; Reese's Sodium Options 90M (lib); Just Enough Items (JEI) 87M; 3D Skin Layers 86M; ModernFix 85M; Continuity 81M
- neoforge (31779 mods): Sodium 256M; Iris Shaders 198M; Entity Culling 193M; Cloth Config API 189M (lib); FerriteCore 170M; Lithium 146M; ImmediatelyFast 140M; YetAnotherConfigLib (YACL) 137M (lib); Xaero's Minimap 122M; [ETF] Entity Texture Features 113M; Architectury API 110M (lib); Sodium Extra 109M; [EMF] Entity Model Features 107M; Xaero's World Map 107M; VeinMiner 107M; AppleSkin 101M; Not Enough Animations 96M; Reese's Sodium Options 90M (lib); Just Enough Items (JEI) 87M; 3D Skin Layers 86M; ModernFix 85M; Continuity 81M; VeinMiner Hotkey 79M; Geckolib 79M (lib); Simple Voice Chat 78M
- forge (36254 mods): Entity Culling 193M; Cloth Config API 189M (lib); FerriteCore 170M; ImmediatelyFast 140M; YetAnotherConfigLib (YACL) 137M (lib); Xaero's Minimap 122M; [ETF] Entity Texture Features 113M; Architectury API 110M (lib); [EMF] Entity Model Features 107M; Xaero's World Map 107M; VeinMiner 107M; AppleSkin 101M; Not Enough Animations 96M; Just Enough Items (JEI) 87M; 3D Skin Layers 86M; ModernFix 85M; Continuity 81M; Geckolib 79M (lib); Simple Voice Chat 78M; Jade 🔍 75M; Dynamic FPS 73M; Forge Config API Port 73M (lib); Collective 72M (lib); FancyMenu 71M; Puzzles Lib 68M (lib)

Notes: Sodium, Iris, Lithium, Mod Menu, Indium, C2ME, Fabric API are Fabric-first; Forge has no Sodium/Iris/Lithium (Embeddium, Oculus, Radium, ModernFix fill in). NeoForge shares most of Fabric's client mods. Modrinth is client-heavy; CurseForge is content-heavy.

## Appendix C: next tier (ranks 51+ or Modrinth-only client mods), with Horizon coverage

| Mod | Modrinth / CF | Horizon today | Route / note | Diff |
|---|---|---|---|---|
| Entity Texture Features (ETF) | 113M / n/a | built-in (data format) | horizon-optifine reads random/emissive/blink entity textures from packs; jar itself Doesn't run (verified) | - |
| Entity Model Features (EMF) | 107M / n/a | built-in (data format) | .jem CEM models, animations (resource-packs.md: partly); jar Doesn't run (verified) | - |
| Continuity | 81M / n/a | built-in (data format) | CTM methods in horizon-optifine; jar Doesn't run (verified) | - |
| Fusion (Connected Textures) | 17M / 113M | built-in (data format) | listed in J0 as loaded directly | - |
| Sodium Extra / Reese's Sodium Options | 109M / 80M | not needed | Horizon's graphics screen has these toggles | - |
| VeinMiner + VeinMiner Hotkey | 107M + 79M / n/a | not covered | server-side wasm/native mod with block-break hook; hold-key client part via keys hook (Doesn't run, verified) | M |
| Dynamic FPS | 73M / 56M | native/wasm mod | Lyvt-Dev/dynamic-fps-for-rust in mods.lock.tsv; config/dynamic-fps-for-rust.json | - |
| Zoomify (Zoom) | 74M / n/a | native/wasm mod | Official Zoom native mod (`mods search --source horizon zoom`); Zoomify's infinite options not matched | - |
| Not Enough Animations | 96M / n/a | not covered | player-animation layer; native mod on living/player render hooks | L |
| 3D Skin Layers | 86M / n/a | not covered (unverified) | render hook for player model layers; graphics.md mentions skin layers once, not checked | M |
| Simple Voice Chat | 78M / n/a | not covered | server plugin + client audio capture/UDP; wasm sandbox cannot do audio IO, so native mod + server side; typed payload `voicechat:secret` appears in typed-payloads.md as an example only. `mods check`: Doesn't run | XL |
| More Culling | 76M / n/a | not needed | perf |  |
| LambDynamicLights / Sodium Dynamic Lights | 65M + 20M / n/a | built-in | Extras: dynamicLights (default off); not a mod port | - |
| Chat Heads | 54M / n/a | native/wasm mod | Domanffe/chatheads in mods.lock.tsv | - |
| Essential Mod | 49M / n/a | built-in (partial) | Horizon has friends, play-with-friends, cosmetics, LAN; no Essential cosmetics store | - |
| BadOptimizations / Krypton / Language Reload / C2ME / Debugify / Memory Leak Fix | 49M, 46M, 45M, 43M, 40M, 39M | not needed | perf/fixes for the Java client or server | - |
| Inventory Profiles Next | 43M / n/a | built-in (partial) | Extras: sorting + Mouse Tweaks controls; profiles/auto-refill not covered. Doesn't run (verified) | M |
| Shulker Box Tooltip | 42M / 21M | not covered | tooltip hook native mod; Doesn't run (verified) | S |
| Presence Footsteps / AmbientSounds | 42M / n/a | not covered | audio native mods; needs sound hooks | M |
| BetterF3 | 37M / n/a | not covered | F3 screen layout; native mod needs debug-screen hook (unverified) | M |
| Distant Horizons | 38M / n/a | built-in | LOD Distance setting (graphics.md); mod Doesn't run (verified) | - |
| Litematica | 29M / 15M | not covered (Partly carry: 35 blocks) | native mod: schematic load + ghost render + placement helpers; fair-play concern on servers | XL |
| ReplayMod | 20M / n/a | built-in | Replay Studio under Horizon Settings | - |
| Controlify | 26M / n/a | built-in | Controllers (controllers.md): PlayStation/Xbox/Switch Pro, Steam Deck | - |
| Freecam | 24M / n/a | not covered | camera hooks exist (native-mods.md); pvp.md rules out freelook on fair-play grounds | M |
| WorldEdit | 12M / 67M | not covered | server-side native mod; Horizon docs mention bulk block edits API (how-to/world/bulk-block-edits.md) | L |
| Fullbright, Toggle Sprint, Light Overlay, Armor Status, Status Effect HUD, Held Item Info, Crosshair Indicator | small mods | native/wasm mod / built-in | all in mods.lock.tsv (CayMac97/*, AltMugen) or Extras/PvP & HUD | - |
| Cobblemon | 37M / 30M | not covered (carry-over unverified) | content/deep; Pokemon AI + battles | XL |
| Voxy / Distant LOD rivals | 8M / n/a | built-in | LOD Distance | - |

## Appendix D: popular but legacy (newest build below 1.21; Horizon carry-over needs 1.21+)
- Oculus (222M combined, 1.20.1), Tinkers' Construct (200M, 1.20.1 per cfwidget), Botania (177M, 1.20.1), Thermal Foundation (176M, 1.20.1), Chisel (168M, 1.16.5), Inventory Tweaks (143M, 1.12.2), Hwyla (101M, 1.16.5). Horizon equivalents: Oculus -> shader loader; Hwyla -> Jade-Horizon; Inventory Tweaks -> Extras sorting.

## Data sources (all fetched 2026-11-26)
- Modrinth API v2 search + projects (UA horizon-m1-research/1.0): https://api.modrinth.com/v2/search
- cfwidget public CurseForge mirror: https://api.cfwidget.com/minecraft/mc-mods/<slug>
- CurseForge blog, Top 25 most popular (2025-09-01): https://blog.curseforge.com/top-25-most-popular-minecraft-mods-on-curseforge/
- CurseForge blog, 300k mods milestone (2026): https://blog.curseforge.com/celebrating-300k-minecraft-mods-15-iconic-mods-that-shaped-the-community/
- Local: docs/research/java-mods-j0-upstream-2026-11-26.md; nightly-2026-11-22-f1bb66f docs (extras.md, pvp.md, mod-browser.md, modpacks.md, modpacks/atm10-mods.csv, resource-packs.md, shaders.md, cleanroom/README.md, controllers.md); mods.lock.tsv; `horizon-launcher mods check --everything` on 28 mods.
