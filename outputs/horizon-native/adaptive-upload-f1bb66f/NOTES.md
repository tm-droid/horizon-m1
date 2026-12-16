# adaptive-upload (f1bb66f): dropped

The M1 patch scaled the per-frame chunk-mesh upload allowance by 1x to 2x when frames were cheap,
the player stood still or the backlog grew. f1bb66f already paces uploads itself
(`game/interface/upload_pace.rs`, `UploadPace`): the frame's share follows the smoothed frame
time (a quarter of it, more with a backlog, at most 2 ms) and rises to 6 ms while terrain is
arriving (world join, teleport). The file and loop the patch hooked (`game/remote.rs`, the fixed
2/6 ms slice) are gone.

Stacking the old scaling on top would let a cheap frame upload up to twice upstream's cap, which
upstream lowered on purpose to cut flying hitches (1% lows). Not ported; the Mac speed A/B
against M1 checks terrain fill-in time as well as frame rate.
