// M1 Pockets inside the server connection's own file, for what only `Remote` knows: the block
// last clicked, which a menu that opens belongs to.

use crate::game::Game;

/// A click that opened nothing must not own a menu that opens later.
pub(in crate::game) fn forget_target(game: &mut Game<'_>) {
    if let Some(remote) = game.remote.as_mut() {
        remote.use_target = None;
    }
}

/// The level's seed as the server tells it, which tells worlds of one address apart.
pub(in crate::game) fn seed(game: &Game<'_>) -> i64 {
    game.remote.as_ref().map_or(0, |remote| remote.hashed_seed)
}

pub(in crate::game) fn use_target(game: &Game<'_>) -> Option<[i32; 3]> {
    game.remote.as_ref()?.use_target
}
