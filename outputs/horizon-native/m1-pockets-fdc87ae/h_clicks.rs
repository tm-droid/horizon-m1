fn m1_pockets_clicks(
    game: &crate::game::Game<'_>,
    ops: &[(Option<usize>, i32, horizon_client::menu::Input)],
) -> core::ops::ControlFlow<bool> {
    crate::game::m1_pockets_glue::clicks(game, ops)
}
