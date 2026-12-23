# MakeUp M1

MakeUp Ultra Fast 9.6a by Javier Garduño, changed to run faster on Apple Silicon Macs in
[Horizon M1](https://github.com/tm-droid/horizon-m1). The look is meant to stay the same.

This is an unofficial version. Please report problems with it to Horizon M1, not to MakeUp's author.

- Original: https://github.com/javiergcim/MakeUpUltraFast and https://modrinth.com/shader/makeup-ultra-fast-shaders
- Licence: GNU LGPL 3.0, as the original (`LICENSE`). The shader files are the source.
- The original's own notes are in `README-MakeUp.md`, its credits in `Credits`.

## What was changed (December 2026)

- **Terrain:** shadow and ambient occlusion lookups are skipped where they cannot change the pixel.
- **Rain and snow:** lit per corner instead of per pixel, and never in shadow.
- **Particles:** lit the same from all sides. The original shades them by angle, which turns them nearly
  black when you look towards the sun.
- **Fog colour:** kept in a buffer of a quarter of the size, in a pass of its own (`prepare1`).
- **After the world is drawn:** exposure is measured once per frame into a single pixel. Bloom starts
  from a picture an eighth of the size. Water fog, light shafts and bloom are added in one pass
  instead of three.
- **Removed:** depth of field, with its options.

Every change can be read in the history of `shaders/makeup-m1` in the Horizon M1 repository. The first
commit there is the original, without two of its documentation files.

It is written for Horizon. Iris and OptiFine have not been tested.
