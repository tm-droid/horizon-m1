fn m1_moments_layer(
    game: &crate::game::Game<'_>,
    layer: &str,
    batch: &mut horizon_client::hud::HudBatch,
) {
    crate::game::m1_moments_glue::layer(game, layer, batch);
}
