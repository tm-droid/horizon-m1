# S5: native alternatives to our finicky Horizon mods (2026-11-26; gh api + `mods search`; nothing built)

## Upstream status
- horizon-rust/* returns 404. The live project is sunrise-org/sunrise (pushed 2026-11-26).
- Sunrise main has been PolyForm Shield since 2026-11-15 (R2a). Separate mod repos carry their own licences.
- arismoko/horizon stopped on 2026-11-15 (de8b4e2). f1bb66f is on a separate history.
- Sunrise registry `.smod` files target the Sunrise SDK, so they are not drop-in: they have to be rebuilt as ports against our SDK (E6).
- `horizon-launcher mods search` returns only Modrinth Java mods and resource packs.

## Built-ins already in fix5
- Verified with `strings` on the fix5 binary, which has the `fullbright:` and `dynamicLights:` setting keys. Both are Extras, default off (docs/extras.md at fdc87ae).
- Vanilla options already present: `toggleSprint`, `toggleCrouch`.

| our mod | why finicky | alternative | licence / date | verdict |
|---|---|---|---|---|
| fullbright | G key clashed, rebound to J (u4 doc) | built-in Extra `fullbright` | core, fdc87ae | switch (drop mod) |
| dynamiclights | source repo 404, version mismatch | built-in Extra `dynamicLights` | core | switch |
| toggle_sprint | pinned, last push 2026-10-31 | vanilla `toggleSprint`/`toggleCrouch` | core | switch (loses status HUD) |
| zoom | moved out of core; C key overlaps creative toolbar | keep; `supercam` (Zekrenlight, MIT, + freecam) | 2026-11-24 | keep |
| minimap + minimap_worldmap_waypoints_reworked | two overlapping maps; GPL; last push 2026-11-10 | `frontier` (Zekrenlight, MIT: minimap + world map + waypoints + caves) | 1.0.3, 2026-11-23 | port, drop both |
| appleskin | author archived 2026-11-17 | arismoko/horizon-rust-mods `sunrise` native/appleskin 0.3.6 (MIT) | 2026-11-24 | port |
| dynamic_fps_for_rust | idle 20 fps breaks benches | registry `dynamic-fps` (arismoko) | 0.5.5, 2026-11-24 | keep (port optional) |
| jade (Joeypc6) | unofficial, CC BY-NC-SA | Jade-Sunrise forks (Joeypc6 26.3.9, arismoko 26.3.16), licence unclear | 2026-11-26 | port later (licence check) |
| armor_status | pinned b3011de | registry `armor-hud` 0.5.5 (arismoko) | 2026-11-26 | port |
| chatheads | pinned, last push 2026-11-02 | `chatty` (Zekrenlight, MIT) | 1.0.2, 2026-11-23 | port |
| light_overlay | fine | sunrise_tweaks Light Overlay (bundles autoclicker) | 2026-11-24 | keep ours |
| status_effect_hud, held_item_info, crosshair_indicator | pinned | none found (125-project registry scan) | - | keep ours |

## Top 3
1. Drop fullbright and dynamiclights, and turn on the built-in Extras.
2. Drop toggle_sprint and use the vanilla toggles.
3. Port frontier (replaces both map mods) and arismoko's appleskin (MIT).

Unverified: whether these build against our SDK, frontier vs daniliammo feature parity, the Jade fork licences.
