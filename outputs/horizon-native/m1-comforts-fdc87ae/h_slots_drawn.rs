fn m1_comforts_slots_drawn(
    game: &crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    front: bool,
) {
    if front {
        crate::game::m1_comforts_glue::draw_moving(game, batch);
    }
}
