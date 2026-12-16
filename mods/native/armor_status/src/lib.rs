//! Armor Status: your armour and held items beside the hotbar or in a corner, with durability
//! coloured as it wears down. CayMac97's armor-status (MIT) on the official Horizon SDK.
mod logic;

use logic::{
    BACKGROUND, FORMATS, HANDS, POSITIONS, ROW, beside_hotbar, box_size, format_item, hands,
};
use mod_api::{
    ClientHost, Corner, EquipmentSlot, Hooks, ItemStack, Registrar, RegistrationContext,
    RenderGuiPostEvent, SettingSpec,
};

#[derive(Default)]
struct Mod;

/// Armour from the head down, then the hands, as the Java mod lists them.
const ARMOR: [EquipmentSlot; 4] = [
    EquipmentSlot::Head,
    EquipmentSlot::Chest,
    EquipmentSlot::Legs,
    EquipmentSlot::Feet,
];

fn choice(host: &dyn ClientHost, key: &str, default: usize, len: usize) -> usize {
    host.setting_choice(key).map_or(default, |v| v as usize % len)
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("enable_mod", "Armor Status", true));
        let _ = r.register_setting(SettingSpec::choice("position", "Position", POSITIONS, 5));
        let _ = r.register_setting(SettingSpec::choice("format", "Durability", FORMATS, 0));
        let _ = r.register_setting(SettingSpec::choice("hands", "Hand items", HANDS, 0));
        let _ = r.register_setting(SettingSpec::toggle("background", "Box background", true));
        let _ = r.register_setting(SettingSpec::toggle("show_count", "Show stack count", true));
    }

    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        if !host.setting_bool("enable_mod").unwrap_or(true) {
            return;
        }
        let Some(player) = host.local_player() else {
            return;
        };
        if player.is_spectator(host).unwrap_or(false) {
            return;
        }
        let Some(living) = host.living(player.entity()) else {
            return;
        };
        let position = choice(host, "position", 5, POSITIONS.len());
        let format = choice(host, "format", 0, FORMATS.len());
        let (show_main, show_off) = hands(choice(host, "hands", 0, HANDS.len()));
        let show_count = host.setting_bool("show_count").unwrap_or(true);

        let offhand = living.equipment(host, EquipmentSlot::OffHand);
        let mut stacks: Vec<ItemStack> = Vec::with_capacity(6);
        stacks.extend(ARMOR.iter().filter_map(|slot| living.equipment(host, *slot)));
        if show_main {
            stacks.extend(living.equipment(host, EquipmentSlot::MainHand));
        }
        if show_off {
            stacks.extend(offhand.clone());
        }
        if stacks.is_empty() {
            return;
        }

        let draw = &mut *event.draw;
        let mut widest = 0.0_f32;
        let rows: Vec<(ItemStack, Option<(String, u32)>)> = stacks
            .into_iter()
            .map(|stack| {
                let max = host.max_damage(stack.item()).unwrap_or(0);
                let label = format_item(stack.count(), stack.damage(), max, format, show_count);
                if let Some((text, _)) = &label {
                    widest = widest.max(draw.text_width(text));
                }
                (stack, label)
            })
            .collect();

        let size = box_size(rows.len(), widest);
        let (x, y) = match position {
            // Right-handed play: the off-hand slot sits left of the hotbar.
            0 => beside_hotbar(draw.size(), size, false, offhand.is_some()),
            1 => beside_hotbar(draw.size(), size, true, false),
            pos => {
                let corner = match pos {
                    2 => Corner::TopLeft,
                    3 => Corner::BottomLeft,
                    4 => Corner::TopRight,
                    _ => Corner::BottomRight,
                };
                if !host.native_corner_shown(corner) {
                    return;
                }
                event.corners.place(corner, size.0, size.1)
            }
        };

        if host.setting_bool("background").unwrap_or(true) {
            draw.fill([x, y, size.0, size.1], BACKGROUND);
        }
        for (i, (stack, label)) in rows.iter().enumerate() {
            let row_y = y + 1.0 + i as f32 * ROW;
            draw.item_stack(stack, [x + 2.0, row_y], 16.0);
            if let Some((text, rgb)) = label {
                draw.text(text, [x + 20.0, row_y + 4.0], 0xFF00_0000 | rgb, true);
            }
        }
    }
}
