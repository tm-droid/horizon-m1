# S3: Java Sodium + Iris + MakeUp shader arm on 26.3, macOS (2026-11-26, Modrinth API + GitHub only, nothing run)

## Blocker
Sodium 0.9.3 (tFcTKXDx, 2026-11-21) declares Iris <= 1.12.0 incompatible; newest Iris for 26.3 is 1.11.7 -> Fabric refuses to start
(Iris #3496 2026-11-23, #3470). Iris 1.12.1 bump PR (26.3 branch) closed 2026-11-12, no Modrinth release found.
Shader arm therefore uses Sodium 0.9.2+mc26.3 (bAZQdGpg, 2026-09-15; Iris 1.11.7's declared dep). 0.9.3-beta.3+ also tears terrain with shaders (Iris #3466).
Non-shader gate arms keep Sodium 0.9.3.

## Pins
| Jar | Modrinth id | sha512 |
|---|---|---|
| iris-fabric-1.11.7+mc26.3.jar (2026-09-30) | vTN4NRGW | d8d3312f77fc52a48e4a6cd836fda33669bdebcb4de0b8c0d30adc808b287330a533e0baef355cc1ce6336a26851d9775369a802a4666b7b7a6266af20088f42 |
| sodium-fabric-0.9.2+mc26.3.jar | bAZQdGpg | f3f260f204b8ce5e8777c2c73f537956755ec61f3817b0b78b5e5568e8aa40f14891f146475075109747665c7c88a45ca0ca9a8df3c68d79c58ecdaa8d8c4b93 |
| MakeUp-UltraFast-9.6a.zip (2026-11-21, LGPL-3.0+) | izsIPI7a / vXV151ey | 4497cf121736a01c9b4b7c3214d96274edaa44d8bfdd65a26b702ecdf2ae1841db6c1f055b66b3b884c38ea6cea3255dbf006f7e66e2976e1423cf1e0a8e23bb |
URLs: cdn.modrinth.com/data/YL57xq9U/versions/vTN4NRGW/..., /AANobbMI/versions/bAZQdGpg/..., /izsIPI7a/versions/vXV151ey/...
No Iris breaks entry for Lithium/FerriteCore/ImmediatelyFast/Entity Culling (combination untested).

## macOS
Iris docs (drivers.md, 26.1 branch): ARM/M1 Macs "Not supported", macOS deprecated. GL 4.1 cap: packs needing 4.2+/compute fail (#3415).
#3417 (2026-10-12): 26.3 on Apple Silicon, any pack 25-50 fps vs 90+ before; unfixed. MakeUp on macOS Iris: UNVERIFIED (pack lists Windows/Linux only).
=> a Java+Iris loss may partly be Iris-on-macOS, not Java; report it as such.

## Headless config
`config/iris.properties` (IrisConfig.java 26.3 l.172-179): `shaderPack=MakeUp-UltraFast-9.6a.zip`, `enableShaders=true`, `disableUpdateMessage=true`.
Pack in `shaderpacks/`; per-pack options `shaderpacks/<name incl .zip>.txt` (key=value; MakeUp keys unverified).

## Warm-up
Iris recompiles the pipeline on every pack load / world join / dimension change; no disk cache found (weak). Keep the discard run; wait for stable frame time.
