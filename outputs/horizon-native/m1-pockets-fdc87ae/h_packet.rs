fn m1_pockets_packet(
    game: &crate::game::Game<'_>,
    packet: &horizon_client::mod_api::ClientboundPlayPacket,
) {
    crate::game::m1_pockets_glue::packet(game, packet);
}
