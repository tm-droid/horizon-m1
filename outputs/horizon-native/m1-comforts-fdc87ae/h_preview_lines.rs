fn m1_comforts_preview_lines(
    game: &crate::game::Game<'_>,
    stack: &horizon_client::items::ItemStack,
    lines: &mut Vec<(horizon_client::text::Text, u32)>,
) {
    crate::game::m1_comforts_glue::preview_lines(game, stack, lines);
}
