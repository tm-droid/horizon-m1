fn m1_comforts_settings(
    game: &crate::game::Game<'_>,
    mod_id: &str,
    buttons: &mut Vec<String>,
) {
    crate::game::m1_comforts_glue::settings(game, mod_id, buttons);
}
