fn m1_pockets_move_all(
    game: &crate::game::Game<'_>,
    moved: &horizon_client::items::ItemStack,
) -> core::ops::ControlFlow<()> {
    crate::game::m1_pockets_glue::move_all(game, moved)
}
