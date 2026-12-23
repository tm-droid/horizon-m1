fn m1_handy_interaction(
    game: &mut crate::game::Game<'_>,
    button: i32,
    hand: horizon_client::first_person::Hand,
    swing_hand: &mut bool,
    canceled: &mut bool,
) {
    crate::game::m1_handy_glue::interaction(game, button, hand, swing_hand, canceled);
}
