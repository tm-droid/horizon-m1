/// A mouse button on any screen: the `key` hook has them only in play, and the row swap works
/// only in the inventory.
fn m1_handy_mouse(game: &crate::game::Game<'_>, button: MouseButton) {
    crate::game::m1_handy_glue::key(game, &keybinds::mouse_name(button), true);
}
