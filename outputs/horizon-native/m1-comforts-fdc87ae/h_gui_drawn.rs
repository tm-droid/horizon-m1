fn m1_comforts_gui_drawn(
    game: &crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
) {
    crate::game::m1_comforts_glue::gui_drawn(game, batch);
}
