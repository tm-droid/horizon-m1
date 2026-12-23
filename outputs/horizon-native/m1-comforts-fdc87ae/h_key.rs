fn m1_comforts_key(game: &mut crate::game::Game<'_>, key: &str, pressed: bool) {
    crate::game::m1_comforts_glue::key(game, key, pressed);
}
