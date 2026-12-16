//! Held Item Info: the held item's durability, stack size and enchantments above its name.
//! AltMugen's horizon-held-item-info (MIT) on the official Horizon SDK.
mod logic;

use logic::{COLOR, details, enchantments, fit, name_key};
use mod_api::{
    ClientHost, ComponentId, EquipmentSlot, GuiLayerPostEvent, Hooks, ItemResource, Registrar,
    RegistrationContext, SettingSpec,
};

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("enable_mod", "Held Item Info", true));
    }

    fn gui_layer_post(&self, host: &dyn ClientHost, event: &mut GuiLayerPostEvent<'_>) {
        if event.layer != "minecraft:selected_item_name"
            || !host.setting_bool("enable_mod").unwrap_or(true)
        {
            return;
        }
        let Some(living) = host.local_player().and_then(|p| host.living(p.entity())) else {
            return;
        };
        let Some(stack) = living.equipment(host, EquipmentSlot::MainHand) else {
            return;
        };
        let max = host.max_damage(stack.item()).unwrap_or(0);
        let named = ComponentId::new("minecraft:enchantments")
            .and_then(|id| ItemResource::of(&stack).value(host, &id))
            .map(|tag| enchantments(&tag))
            .unwrap_or_default()
            .into_iter()
            .map(|(id, level)| {
                let name = host.translate(&name_key(&id)).unwrap_or(id);
                let level = host
                    .translate(&format!("enchantment.level.{level}"))
                    .unwrap_or_else(|| level.to_string());
                format!("{name} {level}")
            });
        let parts = details(stack.count(), stack.damage(), max, named);
        if parts.is_empty() {
            return;
        }
        let draw = &mut *event.draw;
        let [w, h] = draw.size();
        let Some(text) = fit(parts.join(" · "), (w - 8.0).max(0.0), |s| draw.text_width(s)) else {
            return;
        };
        let x = ((w - draw.text_width(&text)) * 0.5).max(2.0);
        draw.text(&text, [x, (h - 76.0).max(2.0)], COLOR, true);
    }
}
