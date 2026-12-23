fn m1_pockets_slots(
    game: &crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    front: bool,
    ox: f32,
    oy: f32,
) {
    crate::game::m1_pockets_glue::slots(game, batch, front, [ox, oy]);
}
