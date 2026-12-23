fn m1_moments_chat(
    game: &mut crate::game::Game<'_>,
    system: bool,
    sender: u128,
    line: &horizon_client::text::Text,
) {
    crate::game::m1_moments_glue::chat(game, system, sender, line);
}
