fn m1_pockets_click(
    game: &mut crate::game::Game<'_>,
    slot: Option<usize>,
    input: horizon_client::menu::Input,
) -> core::ops::ControlFlow<bool> {
    crate::game::m1_pockets_glue::click(game, slot, input)
}
