fn m1_moments_key(game: &mut crate::game::Game<'_>, key: &str, pressed: bool) {
    crate::game::m1_moments_glue::key(game, key, pressed);
}
