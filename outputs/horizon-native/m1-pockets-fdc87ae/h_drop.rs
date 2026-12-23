fn m1_pockets_drop(game: &mut crate::game::Game<'_>) -> core::ops::ControlFlow<()> {
    crate::game::m1_pockets_glue::drop_held(game)
}
