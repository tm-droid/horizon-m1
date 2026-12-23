fn m1_handy_layer(
    game: &crate::game::Game<'_>,
    layer: &str,
    batch: &mut horizon_client::hud::HudBatch,
) {
    crate::game::m1_handy_glue::layer_drawn(game, layer, batch);
}
