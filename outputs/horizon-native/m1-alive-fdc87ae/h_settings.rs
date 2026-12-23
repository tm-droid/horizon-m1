fn m1_alive_settings(game: &crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    crate::game::m1_alive_glue::settings(game, mod_id, buttons);
}
