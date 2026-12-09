//! `ItemTooltipCallback.EVENT` and the `item_tooltip` hook body.
use crate::compat::minecraft::component::{line_color, to_text, Comp, Content};
use crate::compat::minecraft::{item_stack::StackObj, tooltip_flag::Flag};
use crate::compat::runtime;
use crate::jrt::list::{new_list, ListObj, ARRAY_LIST};
use crate::jrt::*;
use mod_api::*;

const SAM: &str = "net/fabricmc/fabric/api/client/item/v1/ItemTooltipCallback.getTooltip(Lnet/minecraft/world/item/ItemStack;Lnet/minecraft/world/item/Item$TooltipContext;Lnet/minecraft/world/item/TooltipFlag;Ljava/util/List;)V";

/// @java field net/fabricmc/fabric/api/client/item/v1/ItemTooltipCallback.EVENT:Lnet/fabricmc/fabric/api/event/Event;
pub fn event() -> Ref {
    rf(super::event::Ev)
}

/// Runs the listeners over a list holding the tooltip's current lines and appends the lines they added.
pub fn dispatch(host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
    let _guard = runtime::enter(host);
    let existing = event.lines.iter().map(|(t, c)| Comp::new(Content::Existing(t.clone(), *c))).collect();
    let list = new_list(&ARRAY_LIST, existing, false);
    let stack = rf(StackObj(event.stack.clone()));
    let flag = rf(Flag(event.advanced));
    for l in runtime::listeners() {
        let Some(o) = &l else { continue };
        let args = vec![Value::R(stack.clone()), Value::R(None), Value::R(flag.clone()), Value::R(list.clone())];
        if let Err(t) = o.call(SAM, args) {
            eprintln!("[compat] tooltip listener threw {t:?}");
        }
    }
    let items = downcast::<ListObj>(&list).map(ListObj::items).unwrap_or_default();
    for r in items {
        let Some(c) = downcast::<Comp>(&r) else { continue };
        if c.is_existing() {
            continue;
        }
        if let Ok(t) = to_text(&r) {
            event.lines.push((t, line_color(c)));
        }
    }
}
