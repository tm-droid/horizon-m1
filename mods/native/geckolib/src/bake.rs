//! Geo bones as Horizon [`ModelPart`] trees, and the per-frame pose of such a tree.
//!
//! GeckoLib draws a bone by (`RenderUtil.prepMatrixForBone`):
//!
//! ```text
//! translate(-pos.x, pos.y, pos.z) / 16      animated position, X mirrored
//! translate(pivot / 16)                      pivot is absolute, X already negated at load
//! rotate Z, then Y, then X                   base rotation + animated rotation
//! scale                                      animated scale
//! translate(-pivot / 16)
//! ```
//!
//! nested under its parent's matrix, with cube vertices absolute in the model. A [`ModelPart`]
//! draws `translate(x, y, z / 16) * rotZYX * scale` with vertices in its own frame. Both agree
//! when a part sits at `pivot - parent_pivot + (-pos.x, pos.y, pos.z)` and its vertices are
//! moved by `-pivot`: the parent's `translate(-parent_pivot)` and the child's `translate(pivot)`
//! fold into one offset. A cube's own rotation (about its own pivot) has no slot on a part, so
//! it is baked into that cube's vertices and normals. The tree is drawn in GeckoLib's frame
//! (+Y up, X mirrored at load), without vanilla's `scale(1, -1, -1)` and `translate(0, -1.501,
//! 0)`.

use geckolib_core::{BakedGeoModel, BoneSnapshots, GeoCube};
use glam::{EulerRot, Quat, Vec3};
use mod_api::{ModelPart, ModelPolygon, ModelVertex, PartPose};

/// Bake `model` into one root part (no faces, unposed) holding its top-level bones in file
/// order, each bone a part named after it with its child bones in file order.
pub fn bake_model_part(model: &BakedGeoModel) -> ModelPart {
    let children = model
        .top_level_bones
        .iter()
        .map(|&i| bake_bone(model, i, Vec3::ZERO))
        .collect();
    ModelPart::new(Vec::new(), children, PartPose::ZERO)
}

fn bake_bone(model: &BakedGeoModel, index: usize, parent_pivot: Vec3) -> (String, ModelPart) {
    let bone = &model.bones[index];
    let mut polygons = Vec::new();
    for cube in &bone.cubes {
        bake_cube(cube, bone.pivot, &mut polygons);
    }
    let children = bone
        .children
        .iter()
        .map(|&c| bake_bone(model, c, bone.pivot))
        .collect();
    let offset = bone.pivot - parent_pivot;
    let pose = PartPose::offset_and_rotation(
        offset.x,
        offset.y,
        offset.z,
        bone.base_rotation.x,
        bone.base_rotation.y,
        bone.base_rotation.z,
    );
    (
        bone.name.to_string(),
        ModelPart::new(polygons, children, pose),
    )
}

/// GeckoLib's `rotateMatrixAroundCube` order: Z, then Y, then X.
fn zyx(rotation: Vec3) -> Quat {
    Quat::from_euler(EulerRot::ZYX, rotation.z, rotation.y, rotation.x)
}

fn bake_cube(cube: &GeoCube, bone_pivot: Vec3, out: &mut Vec<ModelPolygon>) {
    let turn = cube.has_rotation.then(|| zyx(cube.rotation));
    for quad in cube.quads.iter().flatten() {
        let vertices = quad.vertices.map(|v| {
            // Core vertices are in blocks; parts are in texels.
            let mut pos = v.pos * 16.0;
            if let Some(q) = turn {
                pos = cube.pivot + q * (pos - cube.pivot);
            }
            let pos = pos - bone_pivot;
            ModelVertex::new(pos.to_array(), v.tex_u, v.tex_v)
        });
        let normal = turn.map_or(quad.normal, |q| q * quad.normal);
        out.push(ModelPolygon::new(vertices, normal.to_array()));
    }
}

/// Extra turn for one bone after the animation, in radians (the entity's look angles on its
/// head bone).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoneTurn {
    /// The bone's index in the model.
    pub bone: usize,
    /// Added to the bone's x rotation.
    pub x: f32,
    /// Added to the bone's y rotation.
    pub y: f32,
}

/// Pose `root` (a tree from [`bake_model_part`] of `model`) from `snapshots`, in place: every
/// bone at its baked pose plus its snapshot (position with X mirrored, rotation added, scale
/// set), hidden bones skipping their faces, bones with hidden children hiding them, then `turn`
/// added. Allocates nothing.
pub fn pose_model_part(
    root: &mut ModelPart,
    model: &BakedGeoModel,
    snapshots: &BoneSnapshots,
    turn: Option<BoneTurn>,
) {
    for ((_, part), &bone) in root.children_mut().zip(&model.top_level_bones) {
        pose_bone(part, model, bone, snapshots, turn, true);
    }
}

fn pose_bone(
    part: &mut ModelPart,
    model: &BakedGeoModel,
    index: usize,
    snapshots: &BoneSnapshots,
    turn: Option<BoneTurn>,
    visible: bool,
) {
    let base = part.initial_pose();
    let mut pose = base;
    let mut children_visible = true;
    if let Some(s) = snapshots.get_index(index) {
        pose.x = base.x - s.translation.x;
        pose.y = base.y + s.translation.y;
        pose.z = base.z + s.translation.z;
        pose.x_rot = base.x_rot + s.rotation.x;
        pose.y_rot = base.y_rot + s.rotation.y;
        pose.z_rot = base.z_rot + s.rotation.z;
        pose.x_scale = s.scale.x;
        pose.y_scale = s.scale.y;
        pose.z_scale = s.scale.z;
        part.skip_draw = s.hidden;
        children_visible = !s.children_hidden;
    } else {
        part.skip_draw = false;
    }
    if let Some(t) = turn.filter(|t| t.bone == index) {
        pose.x_rot += t.x;
        pose.y_rot += t.y;
    }
    part.load_pose(pose);
    part.visible = visible;
    let bone = &model.bones[index];
    for ((_, child), &c) in part.children_mut().zip(&bone.children) {
        pose_bone(child, model, c, snapshots, turn, children_visible);
    }
}

/// The bones from a top-level bone down to `index`, top first; empty for an unknown index.
pub fn bone_chain(model: &BakedGeoModel, index: usize) -> Vec<usize> {
    if index >= model.bones.len() {
        return Vec::new();
    }
    let mut chain = vec![index];
    let mut cur = index;
    while let Some(parent) = model.bones.iter().position(|b| b.children.contains(&cur)) {
        chain.push(parent);
        cur = parent;
    }
    chain.reverse();
    chain
}

/// Bone `index`'s part in `root` (a tree from [`bake_model_part`] of `model`).
pub fn bone_part<'a>(
    root: &'a ModelPart,
    model: &BakedGeoModel,
    index: usize,
) -> Option<&'a ModelPart> {
    let mut part = root;
    for i in bone_chain(model, index) {
        part = part.get_child(&model.bones[i].name)?;
    }
    (!std::ptr::eq(part, root)).then_some(part)
}

/// Bone `index`'s part in `root`, mutably.
pub fn bone_part_mut<'a>(
    root: &'a mut ModelPart,
    model: &BakedGeoModel,
    index: usize,
) -> Option<&'a mut ModelPart> {
    let chain = bone_chain(model, index);
    if chain.is_empty() {
        return None;
    }
    let mut part = root;
    for i in chain {
        part = part.get_child_mut(&model.bones[i].name)?;
    }
    Some(part)
}

/// Every part of `root` with its bone index, parents before children.
pub fn for_each_bone_part(
    root: &mut ModelPart,
    model: &BakedGeoModel,
    mut f: impl FnMut(usize, &mut ModelPart),
) {
    fn walk(
        part: &mut ModelPart,
        model: &BakedGeoModel,
        index: usize,
        f: &mut dyn FnMut(usize, &mut ModelPart),
    ) {
        f(index, part);
        for ((_, child), &c) in part.children_mut().zip(&model.bones[index].children) {
            walk(child, model, c, f);
        }
    }
    for ((_, part), &bone) in root.children_mut().zip(&model.top_level_bones) {
        walk(part, model, bone, &mut f);
    }
}

/// A posed part's own transform, as a draw context applies a pose stack: `translate(x, y, z /
/// 16)`, then Z, Y and X turns, then the scale.
pub fn part_transform(part: &ModelPart) -> PartTransform {
    PartTransform {
        translate: [part.x / 16.0, part.y / 16.0, part.z / 16.0],
        rotate_deg: [
            part.x_rot.to_degrees(),
            part.y_rot.to_degrees(),
            part.z_rot.to_degrees(),
        ],
        scale: [part.x_scale, part.y_scale, part.z_scale],
    }
}

/// One part's transform in draw-context units (blocks, degrees).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartTransform {
    /// Blocks.
    pub translate: [f32; 3],
    /// Degrees about X, Y and Z (applied Z, then Y, then X).
    pub rotate_deg: [f32; 3],
    /// Scale.
    pub scale: [f32; 3],
}

/// The transforms that carry the model's frame to bone `index`'s pivot, its own rotation and
/// scale included: GeckoLib's `RenderUtil.transformToBone` (every `prepMatrixForBone` down the
/// chain, then `translateToPivotPoint`), read from a posed tree.
pub fn transforms_to_bone(
    root: &ModelPart,
    model: &BakedGeoModel,
    index: usize,
) -> Option<Vec<PartTransform>> {
    let mut out = vec![part_transform(root)];
    let mut part = root;
    for i in bone_chain(model, index) {
        part = part.get_child(&model.bones[i].name)?;
        out.push(part_transform(part));
    }
    (out.len() > 1).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use geckolib_core::parse_geometry_json;
    use glam::Mat4;

    const GEO: &str = r#"{
      "format_version": "1.12.0",
      "minecraft:geometry": [{
        "description": {"identifier": "geometry.t", "texture_width": 64, "texture_height": 32},
        "bones": [
          {"name": "body", "pivot": [2, 10, 0], "cubes": [
            {"origin": [0, 8, -2], "size": [4, 4, 4], "uv": [0, 0]}
          ]},
          {"name": "head", "parent": "body", "pivot": [3, 14, -1], "rotation": [10, 0, 0], "cubes": [
            {"origin": [1, 12, -3], "size": [4, 4, 4], "uv": [16, 0]},
            {"origin": [2, 16, -2], "size": [2, 2, 2], "uv": [32, 0], "pivot": [3, 17, -1], "rotation": [0, 45, 0]}
          ]}
        ]
      }]
    }"#;

    /// GeckoLib's own matrix for `bone` (what `RenderUtil.prepMatrixForBone` builds, nested).
    fn geckolib_matrix(model: &BakedGeoModel, snaps: &BoneSnapshots, bone: usize) -> Mat4 {
        let mut chain = vec![bone];
        let mut cur = bone;
        while let Some(parent) = model.bones.iter().position(|b| b.children.contains(&cur)) {
            chain.push(parent);
            cur = parent;
        }
        let mut m = Mat4::IDENTITY;
        for &i in chain.iter().rev() {
            let b = &model.bones[i];
            let s = snaps.get_index(i).unwrap();
            let rot = b.base_rotation + s.rotation;
            m *= Mat4::from_translation(
                Vec3::new(-s.translation.x, s.translation.y, s.translation.z) / 16.0,
            );
            m *= Mat4::from_translation(b.pivot / 16.0);
            m *= Mat4::from_quat(zyx(rot));
            m *= Mat4::from_scale(s.scale);
            m *= Mat4::from_translation(-b.pivot / 16.0);
        }
        m
    }

    /// What Horizon's `draw_model_part` does: `part_transform` down the path to the part.
    fn part_matrix(root: &ModelPart, path: &[&str]) -> (Mat4, ModelPart) {
        let mut m = Mat4::IDENTITY;
        let mut part = root;
        for name in path {
            part = part.get_child(name).unwrap();
            m *= Mat4::from_translation(Vec3::new(part.x, part.y, part.z) / 16.0)
                * Mat4::from_quat(Quat::from_euler(
                    EulerRot::ZYX,
                    part.z_rot,
                    part.y_rot,
                    part.x_rot,
                ))
                * Mat4::from_scale(Vec3::new(part.x_scale, part.y_scale, part.z_scale));
        }
        (m, part.clone())
    }

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).abs().max_element() < 1e-4
    }

    #[test]
    fn baked_parts_draw_where_geckolib_draws_its_cubes() {
        let model = parse_geometry_json(GEO).unwrap();
        let mut root = bake_model_part(&model);
        let mut snaps = BoneSnapshots::from_model(&model);
        // An animated pose on both bones.
        {
            let body = model.get_bone_index("body").unwrap();
            let head = model.get_bone_index("head").unwrap();
            let _ = (body, head);
        }
        if let Some(s) = snaps.get_mut("body") {
            s.translation = Vec3::new(1.0, 2.0, -3.0);
            s.rotation = Vec3::new(0.2, -0.4, 0.3);
            s.scale = Vec3::new(1.0, 1.5, 1.0);
        }
        if let Some(s) = snaps.get_mut("head") {
            s.rotation = Vec3::new(-0.5, 0.25, 0.1);
        }
        pose_model_part(&mut root, &model, &snaps, None);

        for (path, name) in [(&["body"][..], "body"), (&["body", "head"][..], "head")] {
            let idx = model.get_bone_index(name).unwrap();
            let gecko = geckolib_matrix(&model, &snaps, idx);
            let (ours, part) = part_matrix(&root, path);
            let bone = &model.bones[idx];
            let mut polys = part.polygons.iter();
            for cube in &bone.cubes {
                let turn = cube.has_rotation.then(|| zyx(cube.rotation));
                for quad in cube.quads.iter().flatten() {
                    let poly = polys.next().unwrap();
                    for (v, pv) in quad.vertices.iter().zip(&poly.vertices) {
                        // GeckoLib: the cube's rotation about its pivot, under the bone matrix.
                        let cube_m = turn.map_or(Mat4::IDENTITY, |q| {
                            Mat4::from_translation(cube.pivot / 16.0)
                                * Mat4::from_quat(q)
                                * Mat4::from_translation(-cube.pivot / 16.0)
                        });
                        let want = (gecko * cube_m).transform_point3(v.pos);
                        let got = ours.transform_point3(Vec3::from(pv.pos) / 16.0);
                        assert!(close(want, got), "{name}: {want} != {got}");
                        assert_eq!((pv.u, pv.v), (v.tex_u, v.tex_v));
                    }
                }
            }
            assert!(polys.next().is_none());
        }
    }

    #[test]
    fn rest_pose_offsets_are_relative_to_the_parent_pivot_with_x_mirrored() {
        let model = parse_geometry_json(GEO).unwrap();
        let root = bake_model_part(&model);
        let body = root.get_child("body").unwrap();
        let head = body.get_child("head").unwrap();
        assert_eq!((body.x, body.y, body.z), (-2.0, 10.0, 0.0));
        assert_eq!((head.x, head.y, head.z), (-1.0, 4.0, -1.0));
        assert!(
            (head.x_rot + 10f32.to_radians()).abs() < 1e-6,
            "x rotation negated at load"
        );
        // The body cube spans x 0..4 in the file, -4..0 mirrored, -2..2 about the pivot.
        let xs: Vec<f32> = body
            .polygons
            .iter()
            .flat_map(|p| p.vertices.map(|v| v.pos[0]))
            .collect();
        assert!(xs.iter().all(|x| (-2.0..=2.0).contains(x)));
    }

    #[test]
    fn hidden_bones_and_turns() {
        let model = parse_geometry_json(GEO).unwrap();
        let mut root = bake_model_part(&model);
        let mut snaps = BoneSnapshots::from_model(&model);
        snaps.get_mut("body").unwrap().children_hidden = true;
        let head = model.get_bone_index("head").unwrap();
        pose_model_part(
            &mut root,
            &model,
            &snaps,
            Some(BoneTurn {
                bone: head,
                x: 0.5,
                y: -0.25,
            }),
        );
        let h = root.get_child("body").unwrap().get_child("head").unwrap();
        assert!(!h.visible);
        assert!((h.x_rot - (-10f32.to_radians() + 0.5)).abs() < 1e-6);
        assert!((h.y_rot + 0.25).abs() < 1e-6);
        // Back at rest everything shows again.
        snaps.reset();
        pose_model_part(&mut root, &model, &snaps, None);
        let h = root.get_child("body").unwrap().get_child("head").unwrap();
        assert!(h.visible && !h.skip_draw);
        assert!((h.x_rot + 10f32.to_radians()).abs() < 1e-6);
    }
}
