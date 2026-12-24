# Waypoints leaves the world map's keys alone

A patch to the Waypoints mod (Nirokx, MIT), applied with `--mod-patch waypoints=waypoints-yield-keys` after `waypoints-beams`.

Waypoints and Minimap, Worldmap and Waypoints Reworked both default to M and N, so whichever screen opened first shut
the other out. While the world map mod is on, a key that it uses is ignored by Waypoints. With the map mod off, or with
Waypoints' keys changed in Options > Mods, Waypoints answers as before. Its markers and death waypoints always show.
