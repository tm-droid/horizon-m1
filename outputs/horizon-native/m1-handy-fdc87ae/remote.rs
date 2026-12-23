// M1 Handy inside the server connection's own file, for what only `Remote` knows: the players'
// skins, and the sneaking that the server has heard of.

use crate::game::Game;
use horizon_client::hud::HudBatch;

/// Draws the head of `player` over the locator bar's dot, once their skin is downloaded and in
/// the atlas. Until then, and for a profile without a skin, the dot stays.
pub(in crate::game) fn draw_head(
    game: &Game<'_>,
    batch: &mut HudBatch,
    player: u128,
    to: [f32; 4],
) {
    let Some(remote) = &game.remote else {
        return;
    };
    let Some(skin) = remote.skins.get(&player) else {
        return;
    };
    if !skin.starts_with("skins/") && skin != "horizon/offline_skin" {
        return;
    }
    // As `again_skin`: a skin that is not in its slot is asked for and drawn from a later frame.
    let stored =
        game.skin_slots.contains(skin) && game.gui.atlas.sprites.contains_key(skin.as_str());
    let mut downloads = game.skin_downloads.borrow_mut();
    if !stored {
        downloads.again(skin);
        return;
    }
    downloads.drawn(skin);
    game.native_sprite(batch, skin, [8.0, 8.0, 8.0, 8.0], to);
    if remote.tab_players.get(&player).is_none_or(|p| p.show_hat) {
        game.native_sprite(batch, skin, [40.0, 8.0, 8.0, 8.0], to);
    }
}

/// `isShiftKeyDown` as the server knows it, which the game's own clicks go by.
pub(in crate::game) fn sneaking(game: &Game<'_>) -> bool {
    game.remote_shift_down()
}
