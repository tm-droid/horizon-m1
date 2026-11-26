# G5 m1 port review (read-only; nothing compiled)

Base f1bb66f..m1, port commits b0f3ee3 .. 24630f7 (14). Method: each commit's +/- line set was compared with the matching
`<name>-f1bb66f` export (identical for the 13 that have one; particle-cull has no f1bb66f export) and with the fdc87ae patch.
Every referenced symbol was looked up in the m1 tree with `git grep` / `git show m1:`.

| sha | name | verdict | evidence |
|---|---|---|---|
| b0f3ee3 | audio-cache | OK | audio.rs:461 `CACHE_BYTES` 64<<20 -> 24<<20. Test at audio.rs:3129 derives from the constant. |
| 81f7b1e | composite-overwrite | OK | Same as old patch. `Group` variants, `program.fragment` (naga::Module, read at pack_post.rs:2086 before the move at 2112) and `overwrite` ops (pack_post.rs:5638) all exist. All 3 `PostProgram {` literals (post.rs:1426, 1530, 1669) get `covers`. Minor: `covers` is not excluded for `Group::ShadowComp` (same as the old patch). |
| 9091038 | cem-binding | OK | cem.rs:487 `vanilla_part` now strips `_baby` itself. `build` passes the unstripped `name` (cem.rs:665). Later uses of `model` in `build` only feed `vanilla_part`. |
| fe32ca5 | is-gliding | OK | cem_anim.rs:73 `"is_gliding" => Gliding` plus the match arm. `m.extra.fall_flying` exists (mobs.rs:1117). Name is unique. |
| 6e297b8 | charged-creeper | OK | render.rs:2434. `cem.layer(&str)` -> `Option<&CemLayer>` (cem.rs:190). `.model` is `Arc<Part>` and `m.kind.layer` returns `Option<&Arc<Part>>` (mobs.rs:282), so the types match. `Animation::run(m,&s,&mut poses)` exists (cem_anim.rs:432). Key `creeper#armor` is registered (cem.rs:360). |
| ab2bd57 | fullbright-shaderpack | OK | `PackInputs` is `Clone+Copy+Default`, so `..frame.pack` compiles (gfx.rs:11836). `fullbright` field and `hz_fullbright` in NAMES (pack_uniforms.rs:363) and value (:1005). Every test literal uses `..Default::default()`. translate/mod.rs:396 is OK. |
| 34d4611 | fullbright-inputs | OK | shader_packs.rs:605 `fullbright: false` is the only non-test `PackInputs {` literal outside gfx.rs. |
| d363c0f | fix-cem-ravager-ghast | OK | `Bone.id`/`children`, `PartModel.part`, `Names.vanilla: &dyn Fn(&str)->String` (cem_anim.rs:242) all match. Depends on cem-binding's `model = name` (`&model` is `&&str`, which coerces). |
| 65cb79d | pbr-cpu-drop | OK | `SpritePixels` API (`new/get/pack/len`) exists (assets.rs:165-205). All 5 users switched: scene_replay.rs:209, loading_window.rs:18, source_tests.rs:101, game.rs:7916, assets.rs:504. `with_pbr` takes `&[u8]` and `&Arc<Vec<u8>>` derefs to it. |
| 94c28b5 | fix-cem-part-texture | **BROKEN** | cem.rs:837 `_ => CemLayer { model, animation, texture, anchors, legacy }` has no `part_textures`. The commit adds the field (cem.rs:50) but does not update this literal. It is a second construction site in the f1bb66f tree (f1bb66f cem.rs:773); the old fdc87ae base had none. Result: E0063 missing field, so the crate does not compile. Everything else in the commit checks out: `Bone.texture`, `texture(path,value)` (model.rs:365), the `bone()` signature and callers, `Atlas` (render.rs:21), the `draw_normals` callers (render.rs:1309, 1402, 2276, 2380) and the `Bone` import in block_entity_cem.rs:18. |
| 88e4f12 | fix-pack-entity-id | OK | Adapted to the f1bb66f split. `entities.len()` is used because there is no local `dragon` Vec any more. This matches the NOTES. `mark_entity` and `mark_stage` exist (shader_packs.rs:785, 881) and are used throughout game.rs. The three marks are at game.rs:~8530. |
| 88d7dca | fix-mooshroom-mushrooms | OK | `body`, `cem_key`, `posed_body` (-> Arc<Part>, Poses, Vec), `Poses::new/pose/get` (anim.rs:163, 214, 225), `Part` and `Polygon` fields, `m.kind.model: Arc<Part>` and `self.res.mob_data()` all exist. `mob_blocks.rs:368` `alpha` is already f32 in that branch. |
| 34b54de | test-fixes | OK | Only extends the translate/mod.rs:396 condition with `uses_name(&vertex.code, ..)`. `uses_name` exists (translate/mod.rs:305). The terrain-single-draw test edits from the fdc87ae patch are intentionally absent (that patch is not in m1). |
| 24630f7 | particle-cull | OK (reworked) | The old particles.rs part is dropped because upstream already has `render_in_view(.., view: Option<&JoinedFrusta>, ..)` (view_cull.rs:118). `view_frustum` is `Option<JoinedFrusta>` and Copy (game.rs:5972 does the same). `NativeShaders` derives Default (the only constructors are `picking` and `Default`). `native` is reset in `select()` and set at shader_packs.rs:~437. Note: the flag is stale for one frame after a pick change. The early `return` paths (empty pick, labpbr reload) skip it, but `select` resets it to false. Behavior: view cull stays off under a native pack, which differs from upstream's always-on cull. Intended per the comment. |

## Not verified
- No compile, test or run. Test-only helpers in 94c28b5/88d7dca (`plane`, `models`, `mob_kind`, `sprite_counts`, `BOX`, `boxed`) exist by name; their signatures were not checked.
- `Option::is_none_or` (88d7dca) needs Rust >= 1.82; the toolchain version was not checked.
- Logic of the charged-creeper `creeper#armor` custom-layer pose (uses `anim::setup` then the CEM animation): matches the old patch, not run in game.
