// M1 Pockets inside the server connection's own file, for what only `Remote` knows: the block
// last clicked, which a menu that opens belongs to.

use crate::game::Game;

pub(in crate::game) fn use_target(game: &Game<'_>) -> Option<[i32; 3]> {
    game.remote.as_ref()?.use_target
}
