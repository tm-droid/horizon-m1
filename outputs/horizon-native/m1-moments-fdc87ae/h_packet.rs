fn m1_moments_packet(
    game: &crate::game::Game<'_>,
    packet: &horizon_client::mod_api::ClientboundPlayPacket,
) {
    crate::game::m1_moments_glue::packet(game, packet);
}
