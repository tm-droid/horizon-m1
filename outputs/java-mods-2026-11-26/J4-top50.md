# J4 top ~50 Fabric/Forge mods vs Horizon coverage (2026-11-26, researcher agent report)

**J4 final report: top ~50 mods by player use, with Horizon coverage.** I ran no new searches. I did not write `J4-top50.md`, because plan mode blocked it. The full draft is at `<scratchpad>`, with a copy in the plan file under `~/.claude/plans/`.

**Method and caveats**
- Ranking is Modrinth lifetime downloads plus CurseForge lifetime downloads, deduped by project (Modrinth API, and the cfwidget mirror for CurseForge, both fetched 2026-11-26).
- Libraries are excluded: Fabric API, Cloth Config, YACL, Architectury, GeckoLib, Bookshelf, Curios, Patchouli, Collective, Balm and similar. They are listed in Appendix A of the draft.
- Mods with no build for 1.21 or later are excluded: Oculus, Tinkers' Construct, Botania, Thermal Foundation, Chisel, Inventory Tweaks, Hwyla.
- The CurseForge numbers cover 115 slugs I picked, not a full CurseForge top-30 listing. curseforge.com returned 403. Entity Culling, FerriteCore, Mod Menu and Iris have no CF figure (`n/a`). A CF figure marked "unavailable" means the project is hidden from the API.
- "26.x build?" means a Modrinth 26.3 build, or the newest CF build in parentheses. "carry-over (est.)" means the verdict is inferred from the ATM10 class and tier, not run through `mods check`.
- Licences are Modrinth SPDX ids, or "custom" where Modrinth shows a LicenseRef. For CF-only mods the licence is unchecked.

**Table: rank | mod | downloads Modrinth/CF | side client/server | licence | 26.x build | Horizon today | route | difficulty**
1. JEI | 87M/651M | opt/opt | MIT | yes | native (official Recipes, partial) | extend Recipes with a recipe-category API | M
2. Mouse Tweaks | 66M/490M | req/none | BSD-3 | yes | built-in (Extras) | none needed | -
3. AppleSkin | 101M/426M | opt/opt | Unlicense | yes | native (community AppleSkin-Horizon) | none needed | -
4. Controlling | 43M/403M | req/none | MIT | yes | none | built-in keybind search | S
5. Clumps | 44M/382M | opt/opt | MIT | yes | not needed (perf) | none | -
6. Sodium | 257M/167M | req/none | Polyform-Shield | yes | not needed (replaced) | none | -
7. Xaero's Minimap | 122M/263M | req/opt | All-Rights-Reserved | yes | native (official Minimap, partial) | finish waypoints in the mod | M
8. JourneyMap | 16M/360M | opt/opt | All-Rights-Reserved | yes | native (partial) | full-screen map in the Minimap mod | L
9. Jade | 75M/288M | opt/opt | CC-BY-NC-SA-4.0 | yes | native (Jade-Horizon) | none needed | -
10. Waystones | 28M/333M | req/req | All-Rights-Reserved | yes | carry-over Partly (verified) | native port, server-side | L
11. ModernFix | 85M/260M | opt/opt | LGPL-3.0 | no (CF 26.1) | not needed | none | -
12. Enchantment Descriptions | 41M/303M | req/opt | LGPL-2.1 | yes | none | native mod on tooltip hooks | S
13. ImmediatelyFast | 140M/200M | req/none | LGPL-3.0 | yes | not needed | none | -
14. Nature's Compass | 28M/311M | req/req | CC-BY-NC-SA-4.0 | yes | carry-over Partly (est.) | native port, server biome search | M
15. Xaero's World Map | 107M/231M | req/opt | All-Rights-Reserved | yes | native (partial, community Minimap-Worldmap) | full-screen map on minimap tiles | L
16. FancyMenu | 71M/235M | req/opt | custom (DSMSLv3.1) | yes | none | subset via screen hooks | XL
17. Better Advancements | 28M/261M | req/none | custom | yes | none | native mod on screen hooks | M
18. Quark | 27M/262M | req/req | CC-BY-NC-SA-3.0 | no (CF 1.21.1) | none | module-by-module native port | XL
19. Comforts | 25M/258M | req/req | LGPL-3.0 | no (CF 26.2) | carry-over Partly (est.) | native port | M
20. Sophisticated Backpacks | 21M/259M | req/req | All-Rights-Reserved | yes | carry-over Partly (est.) | native port | XL
21. Biomes O' Plenty | 39M/237M | req/req | All-Rights-Reserved | yes | carry-over Partly (est.) | worldgen data plus a biome-modification hook gap | L
22. Farmer's Delight | 26M/246M | req/req | MIT | no (CF 1.21.1) | carry-over Partly (est.) | native port | L
23. Supplementaries | 30M/236M | req/req | custom | no (CF 1.21.1) | carry-over Partly (est.) | native port | XL
24. Carry On | 28M/228M | req/req | LGPL-3.0 | yes | none | native mod | M
25. Just Enough Resources | 7M/248M | req/none | custom | yes | none | add-on for Recipes | M
26. Lithium | 146M/104M | opt/opt | LGPL-3.0 | yes | not needed | none | -
27. Create | 28M/221M | req/req | custom | no (CF 1.21.1) | carry-over Partly (est.) | subset native port | XL
28. Storage Drawers | n/a/244M | req/req | unchecked | yes (CF 26.3) | carry-over Partly (est.) | native port | L
29. Applied Energistics 2 | 6M/233M | req/req | custom (Multiple) | yes | carry-over Partly (est.) | native port | XL
30. FTB Quests | n/a/234M | req/req | All-Rights-Reserved | no (CF 26.1.2) | carry-over Partly (est.) | native port | L
31. Iron Chests | n/a/223M | req/req | unchecked | yes (CF 26.3) | carry-over Partly (est.) | native port | M
32. Sound Physics Remastered | 58M/158M | req/opt | GPL-3.0 | yes | none | built-in audio feature | L
33. The Twilight Forest | n/a/214M | req/req | unchecked | no (CF 26.2) | carry-over Partly (est.) | native port | XL
34. ConnectedTexturesMod | n/a/208M | req/none | unchecked | no (CF 1.21.1) | not needed (pack CTM is built-in) | none | -
35. Cooking for Blockheads | 1M/202M | req/req | All-Rights-Reserved | yes | carry-over Partly (est.) | native port | L
36. Lootr | 25M/176M | req/req | All-Rights-Reserved | yes | carry-over Partly (est.) | native mod with loot hooks | M
37. Immersive Engineering | n/a/199M | req/req | unchecked | no (CF 1.21.1) | carry-over Partly (est.) | native port | XL
38. KubeJS | 23M/175M | req/req | LGPL-3.0 | no (CF 26.1.2) | not needed (pipeline) | wasm and content mods replace it | -
39. Iris | 198M/n/a | req/none | LGPL-3.0 | yes | built-in (loader in progress) | finish the clean-room Iris-format loader | L
40. Fast Leaf Decay | 0.1M/196M | none/req | MIT | no (CF 1.21.10) | none | wasm or server mod | S
41. Embeddium | 38M/155M | req/none | LGPL-3.0 | no (CF 1.21.4) | not needed | none | -
42. Entity Culling | 193M/n/a | req/none | custom | yes | not needed (own culling, medium confidence) | none | -
43. No Chat Reports | 63M/127M | opt/opt | WTFPL | yes | none | built-in option to not sign chat | S
44. Mekanism | 4M/180M | req/req | MIT | no (CF 1.21.1) | carry-over Partly (est.) | subset native port | XL
45. Torchmaster | 3M/170M | req/req | MIT | no (CF 1.21.10) | carry-over Partly (est.) | native mod with spawn hook | M
46. FerriteCore | 170M/n/a | opt/opt | MIT | yes | not needed | none | -
47. Macaw's Bridges | 10M/160M | req/req | All-Rights-Reserved | yes | carry-over Works (est.) | none needed | S
48. Mod Menu | 164M/n/a | req/none | MIT | yes | built-in (Mods screen) | none needed | -
49. Refined Storage | 3M/160M | req/req | MIT | no (CF 26.1.2) | carry-over Partly (est.) | native port | XL
50. Mystical Agriculture | 1M/150M | req/req | MIT | no (CF 26.1.2) | carry-over Partly (est.) | native port | L

**Coverage summary (counts per bucket, 50 mods)**
- Built-in: 3 (Mouse Tweaks, Mod Menu, Iris in progress).
- Native mod: 6 (JEI, AppleSkin, Jade, Xaero's Minimap, Xaero's World Map, JourneyMap; the last three partial). No wasm port exists for any of the 50.
- Carry-over Works: 1, estimated (Macaw's Bridges).
- Carry-over Partly: 20. Only Waystones was verified with `mods check`; the other 19 are estimated.
- None (not covered): 10 (Controlling, Enchantment Descriptions, FancyMenu, Better Advancements, Quark, Carry On, JER, Sound Physics Remastered, Fast Leaf Decay, No Chat Reports).
- Not needed (perf, pipeline, or formats Horizon reads directly): 10 (Clumps, Sodium, ModernFix, ImmediatelyFast, Lithium, ConnectedTexturesMod, KubeJS, Embeddium, Entity Culling, FerriteCore).
- Data-only: none separate. Data-tier mods such as Macaw's are counted under carry-over Works.

**Other findings**
- `mods check --everything` returned "Doesn't run" for 26 of 28 mods checked (all pure Java): JEI, Jade, AppleSkin, Mod Menu, Xaero's Minimap, Zoomify, Simple Voice Chat, Continuity, ETF, EMF, FancyMenu and others. Waystones was Partly: 20 blocks, 24 items, 41 recipes and 29 loot tables port, and 11 blocks are left out. EMI and Litematica were also Partly. Nothing was installed, but `mods check` downloaded about 28 jars into the launcher's mod-browser check cache.
- Appendix C of the draft covers the next tier. The biggest uncovered ones are Simple Voice Chat (78M, XL), Not Enough Animations (96M, L), Litematica (XL) and VeinMiner (107M + 79M, M). ETF, EMF, Continuity and Fusion are read as pack data. Zoomify, Dynamic FPS and Chat Heads have native mods.
- Modrinth's top five are Fabric API 292M, Sodium 256M, Iris 198M, Entity Culling 193M and Cloth Config 189M. Per-loader tops are in Appendix B.

**Not verified**
- Most "(est.)" carry-over verdicts.
- Whether Horizon merges XP orbs (Clumps row) or has keybind search (Controlling row).
- Horizon's occlusion culling (Entity Culling row).
- Whether mods can read block-entity NBT (Carry On row).
- The ConnectedTexturesMod format.
- How complete the Iris-format shader loader is.

Searched: 2 web searches, 5 pages read via `ctx_index`, about 190 direct Modrinth and cfwidget API calls, 28 `mods check` runs, about 15 local doc reads.

**Sources** (all fetched 2026-11-26 unless dated):
- https://api.modrinth.com/v2/search
- https://api.modrinth.com/v2/projects
- https://api.cfwidget.com/minecraft/mc-mods/jei (and about 115 other slugs)
- https://blog.curseforge.com/top-25-most-popular-minecraft-mods-on-curseforge/ (2025-09-01)
- https://blog.curseforge.com/celebrating-300k-minecraft-mods-15-iconic-mods-that-shaped-the-community/ (2026)
- Local: `~/Developer/Tanush Coding/Horizon/docs/research/java-mods-j0-upstream-2026-11-26.md`
- Local: `~/Developer/Tanush Coding/Horizon/mods.lock.tsv`
- Local: the `docs` folder of `~/Developer/Tanush Coding/Horizon/outputs/horizon-src-nightly/nightly-2026-11-22-f1bb66f`, including `modpacks/atm10-mods.csv`
