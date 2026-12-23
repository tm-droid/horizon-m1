fn m1_handy_bundle(
    items: &Items,
    stack: &ItemStack,
    x: f32,
    y: f32,
    box_width: f32,
) -> core::ops::ControlFlow<Option<TooltipLayout>> {
    use core::ops::ControlFlow::{Break, Continue};
    if !m1_handy_bundles::on()
        || !TooltipDisplay::for_stack(stack).shows("minecraft:bundle_contents")
    {
        return Continue(());
    }
    let Some(contents) = crate::bundle::Contents::of(items, stack) else {
        return Continue(());
    };
    // Vanilla's text for an empty bundle says it all.
    let stacks = contents.items();
    if stacks.is_empty() {
        return Continue(());
    }
    let Some(mut layout) = crate::bundle::tooltip_layout(items, stack, x, y, box_width) else {
        return Continue(());
    };
    // As `bundle_width` in glue.rs, which widens the tooltip for this grid.
    let wide = stack.data().is_some_and(|data| data.container.is_empty());
    let grid = m1_handy_bundles::Grid::of(stacks.len(), wide);
    let left = x + ((box_width - grid.width()) / 2.0).floor();
    let at = |cell: usize| {
        let [dx, dy] = grid.at(cell);
        [left + dx, y + dy]
    };
    let hidden = stacks.len() - grid.shown;
    let first = usize::from(hidden > 0);
    let selected = usize::try_from(contents.selected()).ok();
    // Vanilla's order: the last stack shown is in the first cell.
    layout.slots = stacks[..grid.shown]
        .iter()
        .rev()
        .enumerate()
        .map(|(n, stack)| (at(first + n), stack.clone()))
        .collect();
    layout.selected = selected.filter(|i| *i < grid.shown).map(|i| grid.shown - 1 - i);
    layout.overflow = (hidden > 0).then(|| (at(0), hidden as u32));
    layout.height = grid.height() + 13.0 + 8.0;
    layout.bar[1] = y + grid.height() + 4.0;
    layout.label = Some(m1_handy_bundles::label(contents.weight_fraction(), contents.is_full()));
    Break(Some(layout))
}
