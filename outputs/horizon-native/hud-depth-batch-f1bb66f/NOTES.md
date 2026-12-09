# hud-depth-batch on f1bb66f

The HUD batching patch (first written for f42, never built there) ported to f1bb66f.

Each GUI item model opens its own HUD render pass to get a cleared depth buffer: a full inventory
or hotbar is dozens of passes, each a load/store of the whole screen on the M1's tile GPU. Depth
writes are confined to the item's scissor, so items whose scissors don't overlap can share one
clear. `hud/depth_batches.rs` groups them; an overlap with any item already in the pass starts a
new pass, and plain HUD runs keep their order and pass boundaries. f1bb66f added glint runs
(`Blend::DepthGlint`) that share their item's pass; they stay with their item.

No allocation per frame. `HORIZON_HUD_DEPTH_BATCH=0` turns it off (an A/B switch).
Checked in the cloud: unit tests in depth_batches.rs, and a compile check of the whole M1 game.
Not yet measured on the Mac.
