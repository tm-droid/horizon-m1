# fix-pack-entity-id (f1bb66f)

game.rs was split and the dragon draw now appends straight into `entities` (no local `dragon` vec). The three marks (ender_dragon, dragon_fireball, then DESTROY) are inserted at the same points around dragon_geometry / dragon_fireball_geometry in crates/horizon-client/src/game.rs (~8530). Not run in game.
