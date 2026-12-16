//! Crosshair Indicator: a mark on the crosshair over a mob in reach, and the attack cooldown.
//! CayMac97's crosshair-indicator (MIT) on the official Horizon SDK.
mod logic;

use logic::{
    BAR_BACK, BAR_FILL, CHARGED, STYLES, THEMES, centre, cooldown_bar, shape, theme_color,
};
use mod_api::{
    ClientHost, Corner, CrosshairTarget, GuiLayerPostEvent, Hooks, Registrar, RegistrationContext,
    SettingSpec,
};

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("enable_mod", "Crosshair Indicator", true));
        let _ = r.register_setting(SettingSpec::choice("style", "Style", STYLES, 0));
        let _ = r.register_setting(SettingSpec::choice("theme", "Colour", THEMES, 0));
        let _ = r.register_setting(SettingSpec::toggle("show_cooldown", "Cooldown bar", true));
    }

    fn gui_layer_post(&self, host: &dyn ClientHost, event: &mut GuiLayerPostEvent<'_>) {
        if event.layer != "minecraft:crosshair"
            || !host.setting_bool("enable_mod").unwrap_or(true)
            || !host.camera_type().is_first_person()
            || !host.native_corner_shown(Corner::TopLeft)
        {
            return;
        }
        let Some(player) = host.local_player() else {
            return;
        };
        if player.is_spectator(host).unwrap_or(false) {
            return;
        }
        let draw = &mut *event.draw;
        let at = centre(draw.size());
        let strength = player.attack_strength_scale(host, 0.0).unwrap_or(1.0);
        let charged = strength >= CHARGED;
        let on_living = matches!(
            host.crosshair_target(),
            Some(CrosshairTarget::Entity { entity, .. }) if host.living(entity).is_some()
        );
        if on_living {
            let style = host.setting_choice("style").unwrap_or(0) as usize % STYLES.len();
            let theme = host.setting_choice("theme").unwrap_or(0) as usize % THEMES.len();
            let color = theme_color(theme, charged);
            for rect in shape(style, at) {
                draw.fill(rect, color);
            }
        }
        if !charged && host.setting_bool("show_cooldown").unwrap_or(true) {
            let (track, fill) = cooldown_bar(at, strength);
            draw.fill(track, BAR_BACK);
            if let Some(fill) = fill {
                draw.fill(fill, BAR_FILL);
            }
        }
    }
}
