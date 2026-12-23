fn m1_comforts_slot(
    game: &crate::game::Game<'_>,
    drag: Option<&crate::game::DragView>,
    slot: usize,
    stack: &Option<horizon_client::items::ItemStack>,
    x: f32,
    y: f32,
) -> core::ops::ControlFlow<()> {
    crate::game::m1_comforts_glue::slot(game, drag, slot, stack, [x, y])
}
