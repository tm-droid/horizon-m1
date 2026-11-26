# Setup audit: keybinds, mods, settings, packs (2026-11-26)

Scope: the live Horizon setup (build daily7-fix6, MakeUp-UltraFast, M1 Air). This was light work only: no builds, benches or game sessions.
Sources: a local audit of options.txt, horizon-mods.txt and the native mod code, plus 5 research agents (Modrinth API, minecraft.wiki, Mojang snapshot notes, Apple support, the Fabulously Optimized repo).

## Applied (game closed, config snapshot before and after)
| Change | Why | Look/feel |
|---|---|---|
| fullbright_horizon toggle off (`enabled=false`) | It was left on by accident. 1000% gamma flattened MakeUp lighting | Night and caves are dark again; J still toggles it |
| MakeUp-UltraFast 9.6 -> 9.6a | Upstream point release (only the lang files and README changed). 9.6 kept for rollback | Same |
| MakeUp `V_CLOUDS` 2 -> 1 (volumetric static) | Dynamic clouds are the costlier mode | Clouds move but keep their shape |
| MakeUp `BLOCKLIGHT_TEMP` 1 -> 0 (Warmer) | Torch and lantern light warmer | Warmer |
| MakeUp `WATER_COLOR_SOURCE=1`, `WATER_TEXTURE=1` | Take water colour and texture from the resource pack | Pairs with Environmental Water |
| + Environmental Water 2.6.1 (79 KB) | Biome-tinted water textures | Prettier water |
| + Clean Connected Glass 0.0.2 (343 KB) | Borderless connected glass (CTM) | Cleaner glass |
| + Fast Better Grass 26.3 (11 KB) | Grass and mycelium tops wrap onto block sides (OptiFine "fast" better grass) | Fuller-looking terrain |
| + Enhanced Audio: Ambience r2 (10.8 MB) | Biome and cave ambience | Audio; placed below Gentler Weather Sounds so its rain stays |
| + Fish Bucket Variants 2.3.1 (1.07 MB), above Fresh Buckets | Bucket icon shows the mob's variant (axolotl colour, tropical fish pattern). It uses `minecraft:has_component` + `select component`, which horizon-assets item_model.rs supports. Its 6 `items/*_bucket.json` replace Fresh Buckets' for those buckets | Clearer buckets |
| + Clearer Slot Highlight v1 (4 KB), above Recolourful Containers DARK | The hover highlight is drawn behind the item, not over it. It replaces DARK's highlight sprites (back 20% + front 12.5% white) with back 50% white, front none | Item stays crisp on hover; the highlight is brighter on the dark GUI |
| saveToolbarActivator C -> Left Option | C was also zoom. Since 25w36a every bind sharing a key fires, so in Creative holding C and pressing a number saved a hotbar row | Zoom keeps C |
| toggle_sprint `tap_sprint_key_toggles=false`, its V sprint key unbound | Vanilla Toggle Sprint (Ctrl) is on. The mod also toggled its own sprint state on Ctrl (`key == sprint_key \|\| (tap && key == vanilla_sprint_key)`), so there were two sprint states | The mod stays for fly boost and Right Shift toggle-sneak |
| Extras `mouseTweaks`, `autoReconnect` on (earlier the same day) | Built-in equivalents of top Java QoL mods | - |

All four packs were downloaded from the Modrinth CDN with sha512 verified and contain only assets (no code). No file overlap with installed packs, except Ambience vs Gentler Weather Sounds (8 rain .ogg files and sounds.json) and Vocal Villagers (sounds.json, which merges).
Not verified in game yet: all of the above. That needs a session once the laptop is free.

## Suggested, not applied
| Item | Evidence | Verdict |
|---|---|---|
| macOS: "Use F1, F2, etc. keys as standard function keys" | Apple support 102439. fn+A/C/N/Q trigger the Dock, Control Center, Notification Center and Quick Note, which breaks F3+A/C/N/Q | User setting, recommend |
| macOS: Globe key -> Do Nothing; Trackpad: Tap to click off | Stops the emoji picker and stray attacks | User setting, optional |
| pickItem on a key (V) if playing on the trackpad | A trackpad has no middle click | Ask; it would drop middle click for mouse users |
| Quit Shortcuts off | `quitShortcuts:true` makes Cmd+Q quit the game | Optional |
| Hotbar: number keys / discrete scrolling | Trackpad inertia skips slots | Optional |
| Vsync | `enableVsync:false` can tear at the 60 cap. User declined: under shaders it runs below 60 anyway | Rejected for now |
| MakeUp `COLOR_SCHEME`, `MATERIAL_GLOSS` | Taste; current values kept | Ask with screenshots |
| RD 12 -> 10, entityDistance 0.75 | Perf candidates | Needs bench + visual OK |
| Native ports: 3D Skin Layers, Not Enough Animations, Sound Physics, Presence Footsteps, Controlling, Enchantment Descriptions | Top Modrinth client mods not covered (Modrinth API, 2026-11-26) | Port backlog |
| universal_viewer (shulker/map/bundle tooltips, MIT) | Native community mod | Install candidate |
| Sildur's Vibrant Lite | Shader alternative | Needs A/B bench |

## Rejected
- BSL, Complementary, Photon, Bliss: measured 7-9 fps on this machine.
- Optimized Bushy Leaves: removed 2026-11-21 (-12 fps, +320 MB).
- Visual Effects+ (Polytone gaps), CozyUI (font clash), Dramatic Skys Demo (redundant with Dramatic Skys M1).
- Inventory sort on R: 26.4 adds `key.repeatRecipeOrTrade` = R.

## Keymap after changes (non-default only)
Zoom C, fullbright J, toggle-sneak Right Shift, save hotbar Left Option, load hotbar X, toggle sprint Ctrl (vanilla), quick actions G, friends O.
Other mod keys (no conflict found): light overlay F7, waypoints N/M, Jade numpad 0-5, emote B (F3+B is the separate debug chord).
