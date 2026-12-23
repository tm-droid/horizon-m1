fn m1_moments_shake(
    game: &crate::game::Game<'_>,
    partial: f32,
    shake: &mut crate::game::native_hooks::NativeShake,
) {
    crate::game::m1_moments_glue::shake(game, partial, shake);
}
