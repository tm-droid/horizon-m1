# Playing on a Fabric server with The Sift (for friends)

Horizon M1 can join a Fabric 26.3 server that runs **The Sift 2.0.6**, **GeckoLib 5.5.7** and
**Fabric API**, and draw The Sift's animated creatures. You don't install any Java mods: M1 has
its own versions of GeckoLib and The Sift built into the game.

## 1. Get a Horizon M1 build that has them

These two mods are only in builds made from the merge branch (Horizon f1bb66f with M1's patches,
`outputs/horizon-runtime/build-m1-f1bb66f.py`). Builds from before that don't have them.

- **If you got Horizon M1 from a release**: once a release built from the merge is out, update the
  usual way (the app asks when a new build is out, or run the one-line install from the
  [README](../README.md) again). Your worlds and settings are kept. Check that the release notes or
  **What's included** list *GeckoLib* and *The Sift*.
- **Until then**: whoever sends you Horizon builds it on their Mac (Apple Silicon) and gives you
  the game folder. For them:

  ```sh
  python3 outputs/horizon-runtime/build-m1-f1bb66f.py --tag sift --base <installed f1bb66f launcher version>
  ```

  The mods list (`m1-mods-f1bb66f.tsv`) already includes `geckolib` and `the_sift_geckolib`, and
  the patch stack ends with `fabric-sift`. The build puts each mod's package in
  `horizon-native-mods/<id>/` next to the game, including its `mod-content/` file, which is how
  the game knows what those server mods contain.

Nothing is published to Horizon's own mod list: `publish-check.md` says the Horizon mod list is
frozen during its move to GitLab, so these mods only come inside M1 builds for now.

## 2. Join the server

1. Start Horizon M1 and sign in with your Microsoft account (or offline, if the server allows it).
2. **Multiplayer > Add Server**, type the address you were given (for example
   `play.example.net`), **Done**, then join it.

That's all. **Fabric mode turns on by itself** for a server whose mods are all covered by the
mods built into your game: when the server lists its mods during joining, the game checks each one
against the `mod-content` files of its built-in mods. The Sift's server has only `the_sift` and
`geckolib` (Fabric API adds nothing that needs a file), so it joins.

If the server has a mod your game doesn't cover, the game leaves before joining and shows the list
of mods it is missing. Nothing on the server is changed. Servers without mods join as always.

(Advanced: you can still force Fabric mode for one server with the `horizonFabricRegistrySync`
tag in `servers.dat`, or `HORIZON_FABRIC_REGISTRY_SYNC=<address>` plus `HORIZON_MOD_CONTENT`.)

## What works, and what doesn't draw yet

Works: The Sift's blocks, items and dimension, and its GeckoLib creatures (singer, echo golem, blub
and its variants, seedling, nester, slabber, nuzzle, stalker, scavenger, monarch, pollinator and
their projectiles) with their animations, including the server's animation triggers.

Not drawn yet:
- the **rift** and **mini rift**
- the **dark sniffer**
- The Sift's **boats**
- **shadows** under the creatures, and **glowing (emissive) parts** such as the Monarch echo's glow

Modded blocks Horizon has no model for are drawn as a similar vanilla block. Hitboxes are a
zombie's. It has only been tested against a fake server so far, not a real one; if joining fails,
send the message the game shows (and a `share-log` link, see the README) to whoever sent you
Horizon.

## Credits

The Sift is by **Mielon** (MIT). GeckoLib is by **Tslat, Zigy, Witixin, Gecko** and contributors
(MIT), ported to Rust by the Sunrise contributors and Xmilon. See `mods/native/the_sift_geckolib/NOTICE.md`
and `mods/native/geckolib/NOTICE.md`.
