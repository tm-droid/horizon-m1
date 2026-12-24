# Changelog

Each section is one Horizon M1 build. `dist/release.sh` copies the section of the build it publishes into the
release notes, so add the section before releasing.

## daily7-fix15

**Faster**

- The full look uses MakeUp M1, our own version of the MakeUp shader (LGPL 3.0). With no frame limit on an M1 Air
  it flew at 64 fps instead of 50, and at 61 instead of 35 in heavy rain. It has no depth of field.
  If you still use the shader an earlier release picked, updating switches you to it. Any other choice stays.
- The mouse is read later in each frame, so the view follows your hand about 8 ms sooner when the GPU is busy.

**New**

- Shulker boxes show their contents as a grid. Items slide between slots. K turns the shader off and on.
- H finds the item you hold in the containers you have opened, through walls. J locks an inventory slot.
- Waypoints with beams, and one where you died.
- Thunder that arrives late, dulled hearing after a blast, a view that banks while gliding, biome names, and
  petting animals with Y.
- Foam on beaches, flocks of birds, shooting stars, dust in caves, and leaves kicked up while sprinting.
- Guards against stripping logs or breaking budding amethyst and ender chests by accident.
- The picture is sharper when it is drawn below full resolution.
- Three more packs in the full look: Clean Connected Glass, Clearer Slot Highlight and Fast Better Grass.
  Updating adds them switched off: turn them on in Options > Resource Packs.

Each new effect has its own switch in Options > Mods.

**Fixed**

- A first offline install could end with "Game files are not prepared yet". It now starts.
- Items and entities under shaders no longer show their inner faces, such as flat cyan armour trims.
- Sound comes back after the output device goes away.
- Server packs with very large item textures load. Swords that a server lets you block with stay up.

**On servers:** auto-reconnect and Mouse Tweaks can break a strict server's rules. If you switched them on, turn them off there.

## daily7-fix5

Same game build as daily7-fix4; the installer, the uninstaller and the bundled launcher change.

- Play always starts the Horizon M1 build. The installer now pins the Horizon instance to it, so a launcher
  that was already set to another Horizon version can no longer start that one instead (no mods, broken shader).
  It also refuses to run while the launcher window is open, and checks the result before it finishes.
- The uninstaller removes only what Horizon M1 added. If you had Horizon before, your launcher, its other
  versions, your instance and settings, packs and shader stay or are put back as they were.
- Bundles the Horizon launcher 0.2.97 (was 0.2.86).

## daily7-fix4

Same game build as daily7-fix3; only the look and the installer change.

- Faster full look: Optimized Bushy Leaves is removed (about +12 fps and 320 MB less memory on an M1 Air).
  The full look is now 63 packs at about 58 fps.
- The installer asks two looks instead of three: 1 full or 2 plain. The Fast look is gone because it is now
  the same as the full look. Updating keeps your choice and turns Optimized Bushy Leaves off.

## daily7-fix3

- Updates itself: the new **Horizon M1** app (in Launchpad) checks for a new build once a day and asks before
  updating. It replaces "Horizon Offline" and works for Microsoft and offline players.
- Updating keeps your answers (look, Microsoft or offline, player name) and asks nothing.
  Old M1 builds are removed after an update; the previous one stays as a fallback.
- Shorter install line: `zsh -c "$(curl -fsSL https://tm-droid.github.io/horizon-m1/i)"`.
- Mob fixes: mooshroom mushrooms sit on the back, slimes have a see-through outer layer,
  charged creepers show their aura.
- Horizon-Texture-Fixes pack: sheep wool, chickens, bees and other Fresh Animations mobs render correctly.
- Offline: the installer finds Minecraft 26.3 in any launcher folder, or downloads it from Mojang without sign-in.

## daily7

- First public build: M1-tuned Horizon (native Rust) client for Minecraft Java 26.3 with 16 mods.
- The full look: 63 resource packs and the MakeUp Ultra Fast shader, with fast and plain options.
- One-click installer for Microsoft or offline play, and an uninstaller.
