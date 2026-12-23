fn m1_pockets_sort(
    game: &mut crate::game::Game<'_>,
    slots: &[usize],
) -> core::ops::ControlFlow<()> {
    // Sorts around the locked slots: the same call again, without them.
    match crate::game::m1_pockets_glue::unlocked(game, slots) {
        Some(open) => {
            game.sort_slots(&open);
            core::ops::ControlFlow::Break(())
        }
        None => core::ops::ControlFlow::Continue(()),
    }
}
