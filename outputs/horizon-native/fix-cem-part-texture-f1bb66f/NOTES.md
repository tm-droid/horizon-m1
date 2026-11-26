# fix-cem-part-texture (f1bb66f)

Changes vs fdc87ae: one render.rs hunk failed because upstream restructured the body draw. In `draw_body` the body and its emissive glow pass now go through a local `draw` closure that calls `draw_normals` with a `PartPaint` (overlay = true for the glow pass) when the layer has part textures, else `put` as before. Everything else applied with fuzz.
