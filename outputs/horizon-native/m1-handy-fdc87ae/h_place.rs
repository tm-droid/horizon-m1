fn m1_handy_place(
    game: &crate::game::Game<'_>,
    book_type: BookType,
    entry_index: usize,
    use_max: bool,
) -> core::ops::ControlFlow<()> {
    // As `try_place` reads it. The view is this file's own.
    let craftable = game
        .recipe_ui
        .view
        .buttons
        .iter()
        .flat_map(|b| b.entries.iter())
        .any(|e| e.0 == entry_index && e.1);
    let crafting = book_type == BookType::Crafting;
    crate::game::m1_handy_glue::place(game, crafting, craftable, use_max)
}
