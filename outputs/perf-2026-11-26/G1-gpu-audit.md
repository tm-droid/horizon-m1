# G1: GPU cost of forest / leaves on M1 (TBDR), fix5 source audit (2026-11-26)

Source: `outputs/horizon-src-nightly/nightly-2026-11-08-fdc87ae/crates/horizon-client-render/src` (R below).
No stack patch in `daily7fix-stack.txt` touches terrain.wgsl, cull*, visbuffer, flat.rs or world_post. Static audit; nothing measured.

**Answer.** Opaque/cutout split, near-to-far solid order, depth Discard and Rgba8 mipped sprites are already in place.
The forest cost is cutout overdraw: `fs_solid` has `discard`, so Apple HSR is off for leaf fragments and leaf-over-leaf
pixels are fully shaded. Likeliest fixable costs: (a) occlusion-cull extra passes (store + reload full-res colour and
Depth32 on M1; break-even was tuned on M4 Pro), (b) opt-in visibility buffer (shades each pixel once).

| # | Issue | Evidence | Expected M1 gain | Patch | Risk |
|---|---|---|---|---|---|
| 1 | Leaf cutout `discard` in `fs_solid`; full shading per leaf layer | R/terrain.wgsl:623-656 (discard 648, 654), solid_finish 658-701 | baseline; leafCulling modes attack it | n/a | n/a |
| 2 | Visibility buffer off by default (`HORIZON_VISBUFFER=1`): depth + u32 id, shade once | R/gfx/visbuffer.rs:1-17, 28-34; R/gfx.rs:9830-9841, 9984-10025; R/visbuffer.wgsl:2-9 | maybe several % in forest; resolve cost may offset | S bench (env), M default | medium: extra passes, 64-page gate, no shader pack |
| 3 | Occlusion cull on Metal breaks the render pass (phase 1, box test, phase 2), each storing/reloading colour + Depth32F; gate only `TILED_MIN_SECTIONS` = 1600 (M4 Pro tuned) | R/gfx/cull.rs:33-38, 65-73; R/gfx.rs:4654-4656, 10053-10083, 9870 | 0 to a few % | S A/B `HORIZON_GPU_CULL=0`; S raise M1 threshold | low |
| 4 | Swapchain COPY_SRC + COPY_DST -> Metal `framebufferOnly=NO`; world draws straight into it at scale 1 | R/gfx.rs:2608-2615, 9419-9422 | ~0-2%, low confidence | S: add usage only for screenshot (reconfigure) | low-medium |
| 5 | Sprite atlas STORAGE_BINDING + COPY_SRC (shader-pack copy) may disable texture compression/layout opts | R/gfx.rs:3282-3287 | <1%?, low confidence | S: drop flags without pack (recreate on pack change) | medium |
| 6 | Per-vertex emissive loop (<=128, early break) + dynamic light, fade, visibility | R/terrain.wgsl:571-596 | small (not vertex-bound) | S: skip when count 0 | low |
| 7 | `faded()` only when `code != 0`; `HDR_LIGHTING` is a pipeline constant | R/terrain.wgsl:70, 231-256, 645 | none | none | none |
| 8 | Translucent OIT (`improved_transparency`) adds passes; default not checked | R/gfx.rs:8841-8845 | not assessed | n/a | n/a |

## Per question
1. Cutout: `fs_opaque` (no discard, `solid_opaque`) first, then `solid_cutout`/`fs_solid` in the same pass; no depth
   prepass; solid sections near to far (gfx.rs:8349). R/terrain.wgsl:627-635 (rationale 354-361); R/gfx.rs:10031-10046, 8327-8334.
2. Load/store: depth cleared to 0.0 (reverse-Z), Discard unless cull / GPU occlusion / keep_depth / visbuffer (gfx.rs:9864-9877);
   water mirror, hand, sky depth Discard (9640, 9735, 11357); main colour Clear (Load only after native sky), Store; no MSAA.
   Default no-pack frame = 1 world pass without cull, 3 + compute with cull, +1 hand pass unless `hand_in_world` (9429).
3. Textures: atlas Rgba8Unorm 2D array, full mips (3279-3282); sampler linear x3 + options anisotropy (1620-1631);
   default `texture_filtering=0` (4834) -> one `textureSampleGrad`/fragment; RGSS 4-8 taps (terrain.wgsl:144-176).
4. Swapchain: Mailbox else Fifo (2616-2625; Metal = Fifo); `desired_maximum_frame_latency` 2 offscreen only (2652);
   no full-screen blit at scale 1 (`world_post.prepare` 9414); `hdr.keep_world` copies only with HDR (gfx/hdr.rs:397-409).
5. Other: 24-byte vertices (mesher.rs:56-66), one record per axis-aligned quad (mesher/packed.rs:2-8); GPU culling never
   offered on Metal (gfx.rs:8336-8339); shadow pass only for native packs.

## Not verified
No avoidable depth Store found in the default path. `improved_transparency` default unknown. Whether the forest flight
exceeds the 1600-section cull gate is unknown. Gains are reasoning.

## Benches (median >= 3): `HORIZON_GPU_CULL=0` vs default; `HORIZON_VISBUFFER=1` vs default.
