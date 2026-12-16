# Notices

Held Item Info is AltMugen's Horizon mod `horizon-held-item-info` (MIT, see `LICENSE`), an
original HUD inspired by A5b84's Java mod Held Item Info (no code from that LGPL project).
It is moved here from its old source-patch form (`mixins/held_item_info/hook.rs`) onto the
official mod SDK's `gui_layer_post` hook, after vanilla's selected-item-name layer as before.

Changes: enchantments are read from the stack's `minecraft:enchantments` component, and their
levels use the game's own level names (Sharpness V) where the language has them.
