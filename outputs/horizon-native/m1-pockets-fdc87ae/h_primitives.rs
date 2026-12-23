fn m1_pockets_primitives(
    game: &crate::game::Game<'_>,
    partial: f32,
    primitives: &mut horizon_client::world_primitives::WorldPrimitives,
) {
    crate::game::m1_pockets_glue::primitives(game, partial, primitives);
}
