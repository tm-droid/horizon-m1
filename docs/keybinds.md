# Horizon M1 keybinds (f1bb66f merge)

One layout for vanilla, Horizon's own keys and every M1 mod, with no two actions on one key.
Laid out for a MacBook keyboard: often-used keys sit around WASD, rare on/off toggles sit together
on the right hand (J, K, U, M, N), nothing uses Cmd, and no vanilla key moves.

## What changed from M1

| Action | M1 | Now | Why |
|---|---|---|---|
| Zoom (hold) | C | **Z** | C is vanilla's "save hotbar" in creative and F3+C. Z is free and Horizon's own default. |
| Fullbright on/off | J (Fullbright mod) | **J** | Kept. The mod is gone (Horizon has fullbright built in), so the keybind-qol patch adds the key back as `key.fullbright`. |
| Sky Lyrics on/off | (new, wanted J) | **K** | J stays fullbright. K sits next to it ("karaoke"). |
| Toggle sneak | Right Shift (Toggle Sprint mod) | removed | Horizon's toggle sprint is the vanilla option (Controls > Sprint: Toggle). Right Shift now opens the HUD editor, as on Lunar and Badlion. |
| HUD editor | unbound | **Right Shift** | Rare, out of the way, the usual key for it. |
| Inventory sort | unbound | **R** (only in an inventory, and only with Sort turned on) | Next to E. Sort itself stays off until turned on in Options. |
| Light overlay (when ported) | F7 | **U** | F7 is "previous track" on a Mac unless fn is held. |

## Full layout

Movement and play (all vanilla, unchanged)

| Key | Action |
|---|---|
| W A S D | Move |
| Space | Jump |
| Left Shift | Sneak (hold) |
| Left Control | Sprint (toggles, `toggleSprint:true`) |
| Left / right click | Attack / use |
| Middle click | Pick block |
| Q | Drop |
| E | Inventory |
| F | Swap offhand |
| 1 to 9 | Hotbar |

Left hand extras

| Key | Action | From |
|---|---|---|
| Z | Zoom (hold, wheel zooms further) | Zoom |
| R | Sort the inventory you're in (Sort on) | Horizon |
| G | Quick actions (only when a server offers them) | vanilla |
| B | Emote wheel | Horizon |
| C / X | Save / load hotbar (creative only) | vanilla |
| T, / | Chat, command | vanilla |
| Tab | Player list (Better Ping Display adds ping numbers) | vanilla |

Right hand toggles

| Key | Action | From |
|---|---|---|
| J | Fullbright on/off (held off on other people's servers) | Horizon (keybind-qol) |
| K | Sky Lyrics on/off | Sky Lyrics |
| U | Light-level overlay (once ported) | Light Overlay |
| M | World map | Minimap |
| N | Waypoints | Minimap |
| L | Advancements | vanilla |
| O / P | Friends / social interactions | vanilla |
| Right Shift | HUD editor | Horizon |

Function keys (vanilla, unchanged)

| Key | Action |
|---|---|
| F1 | Hide HUD |
| F2 | Screenshot |
| F3 | Debug screen, and F3 + key combos |
| F4 | Spectator shader effects |
| F5 | Camera view |
| F11 | Full screen |

No keys: Jade (its keys are numpad keys, which a MacBook doesn't have; settings are in Options >
Mods > Jade), AppleSkin, armor and status-effect HUDs, Dynamic FPS, Chat Heads, held item info,
crosshair indicator (a key can be set in its settings), Better Mount HUD, Sunset, Mouse Tweaks and
chat animation (both built into Horizon now, turned on in `horizon-extras.txt`).

## Finding a key (the Controlling idea)

Horizon already has most of it in Options > Controls > Key Binds: every vanilla, Horizon and mod key
on one page, a search box, and a yellow `[ ]` on a key that clashes (hover to see with what). The
keybind-qol patch adds:

- Search by key: type `j` (or `left shift`, `f5`) to see what is on that key, as well as names with
  that text in them.
- Clashes only: start the search with `!` to list only keys that clash (`!` alone lists them all).
- F3 combos (F3 + C, F3 + B and so on) no longer count as clashing with a plain key, since they
  only act while F3 is held. Without this, any key moved onto a letter F3 uses was marked yellow.

No Controlling-style mod exists for Horizon (none in the registry), and the Java one can't be
converted with jport: it changes Minecraft's controls screen, which Horizon draws itself in Rust.

## Mac notes

- Function keys: on a MacBook F1 to F12 are brightness, media and Mission Control keys unless fn is
  held (or "Use F1, F2, etc. keys as standard function keys" is on in System Settings > Keyboard).
  macOS also takes F3 (Mission Control) and fn + F11 (Show Desktop) before the game sees them; the
  green window button or Ctrl + Cmd + F goes full screen.
- Control + Space switches the keyboard input language on Macs with more than one. With sprint set
  to toggle, a quick tap of Control is enough, so it rarely meets Space.
- Control + click stays a left click (`ctrlClickEmulatesRightClick:false`), so sprinting never
  turns an attack into a use.
- Nothing is bound with Cmd, so Cmd + Q, Cmd + W, Cmd + H and Cmd + Tab never fire by accident
  from a game key.

## Where it lives

- `config/game/horizon-extras.txt`: fullbright, HUD editor and sort keys, Mouse Tweaks and chat
  animation on.
- `config/game/horizon-mods.txt`: now empty, since every mod key is at its default. M1's old lines
  (`fullbright_horizon`, `toggle_sprint`, zoom on C) were for mods the merge no longer has.
- `config/game/options.txt`: the vanilla keys, unchanged.
- Mod defaults: Sky Lyrics' K is set in its own source; Light Overlay's U goes into its port.
- The installer adds these files only when a player has none, so existing settings are never
  replaced.
