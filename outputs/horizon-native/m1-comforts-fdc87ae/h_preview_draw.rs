fn m1_comforts_preview_draw(
    game: &crate::game::Game<'_>,
    stack: &horizon_client::items::ItemStack,
    batch: &mut horizon_client::hud::HudBatch,
    origin: [f32; 2],
    size: [f32; 2],
) {
    crate::game::m1_comforts_glue::preview_draw(game, stack, batch, origin, size);
}
