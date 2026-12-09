# pass-merge on f1bb66f

Commit 4b9e6ce in /tmp/portA (on 8813e93). Touches only `crates/horizon-client-render/src/gfx/pack_post.rs`.

## What
`draw_entities` opened one render pass per entity program under shader packs. Now consecutive
programs that write the same (location, buffer) outputs share one pass (`run_lengths` +
`Pass::merges`, same rule as before: no copies, image copies, snapshots, images, storage buffers,
flips, mipmaps, compute, sink, partial viewport or shadow space; no read/write overlap inside a
run; program and draw order kept). No env switch, as in the original.

## Changed versus the fdc87ae version
Upstream added boats' water patches: after each entity program's pass, a depth-only pass into
`Targets::water_mask` (`begin_with(.., true)`). Now:
- the colour draws skip `d.water_mask` draws, as upstream does;
- each program's water-patch pass runs after the whole merged run, in program order. Safe because
  it writes no colour and no frame depth, and `merges()` now also refuses a program that samples
  `Source::WaterMask` (only translucent terrain does today);
- `mips_valid &= !written` per program after its patches, as upstream.
Hunks 1 and 3 (helper, predicate, tests) unchanged apart from rustfmt.

## Checked
- `cargo check -p horizon-client-render -p horizon-client`: clean, no warnings.
- `cargo test -p horizon-client-render --lib pass_merge_tests`: 5/5 pass.
- `-- hud pack_post screen`: 416 pass, 14 ignored (pre-existing).

## Needs a Mac test (MakeUp)
- No wgpu validation errors with entities, block entities, item frames, end portal and a boat on
  water in view (water must not show inside the hull; patches now drawn after the run).
- Image diff against the control, static and flying; `pack_timing` should list fewer entity
  passes (a merged run is timed under its first program's name).
