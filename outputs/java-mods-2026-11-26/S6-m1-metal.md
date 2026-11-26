# S6: Apple-Silicon (M1) Metal/wgpu wins vs what fdc87ae already does (2026-11-26; wgpu 30.0.1 source + Apple docs; nothing run)
R = outputs/horizon-src-nightly/nightly-2026-11-08-fdc87ae/crates

Already done (no gain left):
- Worker pool: P-cores - 1 = 3 workers (horizon-threads/src/lib.rs:36-60).
- Thread priority: QoS USER_INTERACTIVE on render/server/chunk threads, UTILITY on far terrain (lib.rs:97-101,223).
- Main pass: depth StoreOp::Discard (gfx.rs:9861-9877).
- Uploads: staging belt instead of per-call write_buffer (gfx/upload.rs).
- Drawables: 3, the macOS maximum for latency 2 (wgpu surface.rs:330).
- resolutionScale exists (player 85; 70 measured +21% fps, -90 MB).
- wgpu has no subpass/tile-shader API, so passes cannot be merged.

Open, ranked by gain/effort:
1. **SDR swapchain is not framebufferOnly.**
   - Horizon adds COPY_SRC|COPY_DST unconditionally (R/horizon-client-render/src/gfx.rs:2610-2615).
   - wgpu sets framebufferOnly only when usage == COLOR_TARGET (wgpu-hal metal/surface.rs:260,278).
   - Fix: add the copy flags only with frame gen on; screenshots go via the offscreen draw_scaled_frame (gfx.rs:7467).
   - Gain unverified, needs a bench. Risk: breaking screenshots or frame gen.
2. **Present mode.**
   - Player config: vsync off, maxFps 60, presentMode auto. That resolves to Immediate (displaySyncEnabled=false) with a CPU sleep limiter, so tearing or uneven pacing is likely.
   - Metal exposes only Fifo and Immediate (Mailbox is moot).
   - Test Fifo only where fps >= 60. At ~46 fps vsync quantises to 30/60.
   - This is a smoothness fix, not an fps one.
3. **ASTC textures.**
   - M1 supports TEXTURE_COMPRESSION_ASTC (wgpu adapter.rs:782,1223). Horizon doesn't request it; atlases are RGBA8.
   - ASTC 4x4 is 4x smaller, and packs are ~1.3 GB of the ~3.1 GB graphics footprint.
   - Needs an astcenc transcode plus a cache.
   - Risks: pixel-art artifacts, CTM, animated atlases, shaders that sample atlases.
   - Do a footprint breakdown first.
4. **Thermal.**
   - No thermalState handling (rg finds none). Benches are short, so throttling on the fanless Air is unmeasured.
   - Measure a 10+ min sustained run before adding auto step-down.
5. **TBDR transient/memoryless attachments.**
   - wgpu 30 supports them (TextureUsages::TRANSIENT_ATTACHMENT, Memoryless). Horizon uses none.
   - The main depth is sampled and copied, so it can't be transient. Only pass-local targets qualify.
   - Expect tens of MB and under 1% fps.
Unverified: gains of items 1, 3, 4 and 5; how much of the 3.1 GB is textures; the default frame latency value.
