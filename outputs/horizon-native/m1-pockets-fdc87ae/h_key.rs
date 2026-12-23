fn m1_pockets_key(game: &mut crate::game::Game<'_>, key: &str, pressed: bool) {
    crate::game::m1_pockets_glue::key(game, key, pressed);
}
