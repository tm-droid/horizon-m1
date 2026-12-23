fn m1_moments_bank(pose: glam::Mat4, game: &crate::game::Game<'_>, partial: f32) -> glam::Mat4 {
    crate::game::m1_moments_glue::bank(pose, game, partial)
}
