fn m1_handy_bundle_width(
    stack: &horizon_client::items::ItemStack,
    size: &mut Option<[f32; 2]>,
) {
    crate::game::m1_handy_glue::bundle_width(stack, size);
}
