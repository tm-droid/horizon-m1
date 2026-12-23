fn m1_comforts_preview_size(
    game: &crate::game::Game<'_>,
    stack: &horizon_client::items::ItemStack,
    size: &mut Option<[f32; 2]>,
) {
    crate::game::m1_comforts_glue::preview_size(game, stack, size);
}
