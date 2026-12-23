# G3: render (main) thread audit, forest flight

Data: `~/Developer/Tanush Coding/horizon-engine/.local/perf-bench/prof/tp.xml` (xctrace Time Profiler), main thread = 2830 samples (~1 ms each).
Source: `outputs/horizon-src-nightly/nightly-2026-11-08-fdc87ae/crates` (fdc87ae). Read-only audit, nothing built or run.
Percentages are inclusive, of all 2830 main-thread samples. "getcwd" is the known `Game::game_dir()` issue (13.7%, already patched); samples below exclude it unless stated.

## Where the main thread goes

| Bucket | samples | % main |
|---|---|---|
| handle_window_event_inner (frame work) | 2428 | 85.8 |
| - of which getcwd (known) | 388 | 13.7 |
| - of which `CommandEncoder::finish` (wgpu-core replays recorded commands into Metal) | 579 | 20.5 |
| - of which `Queue::submit` (Metal commit, command buffer init, maintain) | 158 | 5.6 |
| - of which `get_current_texture` / nextDrawable | 49 | 1.7 |
| - of which `Queue::present` | 21 | 0.7 |
| - of which other wgpu/Metal | 36 | 1.3 |
| - of which our code (Rust, incl. malloc) | 1197 | 42.3 |
| outside frame work (NSRunLoop timers 4.5%, kevent 2.7%, other) | 402 | 14.2 |

Driver share: wgpu/Metal calls = 843 of 2428 frame samples (34.7%, 29.8% of main). Excluding getcwd, wgpu/Metal is 41% of frame work, our code 59%.
nextDrawable wait is small (1.7%): the thread is not display-bound, it is CPU-bound in encoding.
Note: `encode_commands` 21% is wgpu-core encoding *our* recorded passes at `finish`, so it scales with our pass/draw/copy count (see rows 1, 2, 6).

## Findings

| function | % main | issue | file:line | fix size |
|---|---|---|---|---|
| `Encoder::finish` -> `encode_commands` | 20.5 | Whole frame is one encoder; cost is in begin_render_pass 3.3%, draw_indexed_indirect 3.0%, open_pass 1.7%, copy_buffer_to_texture 2.1%, copy_buffer_to_buffer 1.5%+1.1% (enter_blit), copy_query_results 0.8%. Fewer passes/copies directly cuts this. Each pass break costs a Metal encoder (begin_encoding + `commandBuffer` 3.7%). | `horizon-client-render/src/gfx.rs:7515` (draw_frame; passes at 9625, 9716, 9860; HUD passes in `hud.rs:2872` loop, one pass per Depth run) | medium (merge passes / batch copies) |
| `native_mod_image` (map mod) | 3.4 | Every frame: `rgba.to_vec()` plus a `Patch` pushed into `map_patches`, even when the minimap image is unchanged. Then `HudRenderer::upload_patches` copies it through the staging belt (`Uploads::texture` memmove 1.7%) and `copy_buffer_to_texture` (2.1% inside finish). Total chain about 6-7%. | `horizon-client/src/game/native_hooks.rs:10791-10813`; `hud.rs:2734-2760`; `gfx/upload.rs:45` | small (skip when same content hash / mod uploads only on change) |
| `reworked_maps::frame` (map mod, self+drop) | 6.1 | Besides `native_mod_image`: `maps::Frame::drop_slow` frees a huge allocation each frame (mimalloc `_mi_arenas_page_free` -> `madvise`, 26 samples = 0.9%); `View::demands` 0.4%. Frame buffer is allocated and freed per frame. | mod crate `minimap_worldmap_waypoints_reworked` (not in this tree); host side `native_hooks.rs:10791` | medium (mod: reuse frame buffer) |
| `native_setting` | 0.6 (after getcwd fix) | `fs::read_to_string` of a per-key file every frame from `native_hud` (18 samples non-getcwd). Also `native_data_dir` builds PathBufs (2 joins) per call, 3 more callers per frame (`reworked_maps::frame`/`draw`). | `native_hooks.rs:11222-11236` | small (cache value, invalidate in `native_set_setting`) |
| `HudBatch` build + drop | 1.5+ | `HudBatch::new` each frame starts empty; `Vec<HudVertex>` grows by doubling (`grow_one` -> realloc memmove) and the big Vec is freed at frame end, which hits mimalloc purge -> `madvise` (25 samples = 0.9%). | `game.rs:8393-8424` (`hud`, `hud_layers`), `hud.rs` HudBatch::quad | small (keep batch in `Game`, `clear()` and reuse) |
| `Game::hud_layers` / `native_hud` | 5.5 / 3.9 | Mostly getcwd (13.7% total across callers). Non-getcwd: `jade::hud` 1.0%, `styled_text` 0.6%, `crosshair_living` 0.6%, `Font::width` 0.2%, `format_inner` 0.1% (format! per frame). Per-frame text layout of an unchanged overlay. | `game.rs:8424`; `native_hooks.rs:2623`; `game/jade` | small to medium (cache laid-out text when inputs unchanged) |
| `HudRenderer::prepare` | 1.9 | Uploads whole HUD vertex buffer and uniform every frame via staging belt (`uploads.buffer` x2) and patches. Buffer is grow-only (good). | `hud.rs:2767-2813` | small (skip upload when batch unchanged; low win) |
| `HudRenderer::animate_sprites` | 1.2 | Per-frame sprite animation, `SpriteAnimation::resized_pixels` 0.6% self (resizes pixels each frame?). | `hud.rs:2680` | small (cache resized frame) |
| `Queue::submit` | 5.6 (6.2 incl.) | `PendingSubmission::submit` 3.1%, `commandBuffer` init 4.5% total (IOGPU), `Device::maintain` 0.7%. Driver cost, tied to number of command buffers (one per frame plus uploads). | `gfx.rs:11217` | none directly (reduce encoders) |
| `Game::update_world` -> `Streaming::update` -> `relight_region` | 3.5 (2.7 in `ChunkMap`) | Relight of chunk map runs on the render thread; `Region::slot` 0.9% self. Per-frame light work. | `game.rs:16763`; `horizon-client-render/src/relight` | medium (move to worker thread) |
| `tick_remote_level` | 4.5 | `tick_remote_entities` 1.2%, `tick_particles` 0.7%, `MobWorld::fluids` 0.2-0.5%. Game logic, not render. | `game/remote.rs:6448` | n/a |
| `entity_geometry` | 2.8 | Rebuilds all entity vertices every frame (`Mob::bounds_at` 0.6%); upload into grow-only `entity_buffer`. | `game.rs:10827`; `gfx.rs:8970` | medium (skip unchanged / frustum prune) |
| `draw_frame` self | 4.7 | Visibility walk, `visible_lods.sort_unstable_by_key` each frame, `Frustum::contains/intersects` 0.7%, `PageRuns::regroup` 0.7% (allocates and sorts per frame). | `gfx.rs:8105-8116`, `gfx/page_runs.rs:74` | small to medium |
| `surface.get_current_texture` | 1.8 | nextDrawable 1.1%: no stall. | `gfx.rs:7616` | none |
| `Queue::present` | 0.9 | Fine. | `gfx.rs:11282` | none |
| shadow visibility (if shadows on) | n/s | Allocs per frame: `Vec::new()` for `boxed`, `HashSet` of keys, sort of all shadow sections. | `gfx.rs:8147-8159` | small (reuse scratch Vec, sort key cached) |
| shader pack geometry | n/s | `create_bind_group` inside the per-call draw loop (only when a shader pack with geometry is active). | `gfx.rs:10910` | small (cache bind group) |

## Checked and fine

- GPU buffers are grow-only with power-of-two capacity (instances 8218, screen 9216, indirect 9315, entity 8970, cloud 8914, HUD 2782): no per-frame re-creation seen.
- `create_texture` at 9665 only runs when the mirror size changes; static block-entity buffers are keyed by section and revision (9023-9065).
- `queue.write_buffer` is rare (4 samples, only in `render_closing_save`); uploads go through the staging belt `Uploads`, which is fine.
- Syscalls: all `open`, `fcntl`, `close`, `stat` samples (open 11.5%, stat 0.9%) come from `getcwd` (macOS getcwd opens "." and fcntl F_GETPATH). Non-getcwd file I/O on the frame path: only `native_setting` (0.6%).
- No `read`, `lstat`, `Instant`/`SystemTime` hotspots (`mach_absolute_time` 0.5% self from the many `Instant::now()` in draw_frame, 7518/7550/7597/8105/11271, not worth fixing).
- Locks: none visible in the main-thread profile. The 0.4% `jobs::Inner::notify` / `pthread_cond_signal` is job dispatch.

## Not found / not verified

- Not checked which mod sets the per-frame `native_setting` key (mods dir `~/Library/Application Support/horizon/mods` does not exist; the caller is a native mod via the hook table, `native-hooks.json:329`).
- `reworked_maps` source is not in this tree, so the drop_slow/alloc diagnosis is from stack frames only.
- Sampling is ~1 ms, so items under 0.3% are noise.
- Estimate of recoverable time after getcwd: map-mod image path 6-7%, HudBatch churn about 1.5%, native_setting 0.6%, relight offload 2.7%, plus pass merging (unknown, up to a few % of the 20.5% finish cost).
