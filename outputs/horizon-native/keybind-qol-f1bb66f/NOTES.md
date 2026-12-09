# keybind-qol (f1bb66f)

New for the merge (not an M1 patch). Controls > Key Binds already lists every vanilla, Horizon and
native-mod key with a search box and clash marks; this adds what M1's mods and the Controlling idea
had on top:

- `key.fullbright` (default J, saved as `fullbrightKey` in horizon-extras.txt like `emoteKey`):
  flips the built-in Fullbright setting in game, says On/Off on the action bar, saves. Still held
  off on another's server (`hold_fullbright`). Replaces the Fullbright mod's J key.
- Key search matches the bound key's name too (`j`, `left shift`); a leading `!` keeps only rows
  that clash (`KeySearch`).
- F3 combinations (`key.debug.*` but F3 itself) only clash with each other (`f3_combination`):
  they act only while F3 is held, so a plain key moved onto C or N is no longer marked.

Tests: horizon-client-input lib (209), render `key` (55) and `extras` (25), `key_search_tests` (2);
`cargo check -p horizon-client --tests` clean. Layout: docs/keybinds.md.
