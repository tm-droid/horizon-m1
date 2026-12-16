//! Status Effect HUD: active effects with icons, levels, countdowns and duration bars in a
//! corner. CayMac97's status-effect-hud (MIT) on the official Horizon SDK.
mod logic;

use logic::{
    BACKGROUND, BAR_TRACK, CATEGORY_COLORS, COLOR_NAME, Longest, POSITIONS, STYLES, format_timer,
    icon_sprite, roman_amplifier, row_height, vanilla_color,
};
use mod_api::{
    ClientHost, Corner, EffectCategory, Hooks, Registrar, RegistrationContext,
    RenderGuiPostEvent, SettingSpec,
};
use std::sync::Mutex;
use std::time::Instant;

struct Mod {
    longest: Mutex<Longest>,
    started: Instant,
}

impl Default for Mod {
    fn default() -> Self {
        Self { longest: Mutex::new(Longest::default()), started: Instant::now() }
    }
}

struct Row {
    icon: String,
    title: String,
    timer: String,
    timer_color: u32,
    bar_color: u32,
    progress: f32,
}

fn choice(host: &dyn ClientHost, key: &str, len: usize) -> usize {
    host.setting_choice(key).map_or(0, |v| v as usize % len)
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("enable_mod", "Status Effect HUD", true));
        let _ = r.register_setting(SettingSpec::choice("position", "Position", POSITIONS, 0));
        let _ = r.register_setting(SettingSpec::choice("style", "Display", STYLES, 0));
        let _ = r.register_setting(SettingSpec::toggle("show_bars", "Duration bars", true));
        let _ = r.register_setting(SettingSpec::toggle("background", "Box background", true));
    }

    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        if !host.setting_bool("enable_mod").unwrap_or(true) {
            return;
        }
        let Some(living) = host.local_player().and_then(|p| host.living(p.entity())) else {
            return;
        };
        let effects = living.effects(host).unwrap_or_default();
        let mut longest = self.longest.lock().unwrap_or_else(|e| e.into_inner());
        if effects.is_empty() {
            longest.keep_only([]);
            return;
        }
        let corner = match choice(host, "position", POSITIONS.len()) {
            0 => Corner::TopRight,
            1 => Corner::TopLeft,
            2 => Corner::BottomLeft,
            _ => Corner::BottomRight,
        };
        if !host.native_corner_shown(corner) {
            return;
        }
        let full = choice(host, "style", STYLES.len()) == 0;
        let flash = (self.started.elapsed().as_millis() / 500) % 2 == 1;
        let draw = &mut *event.draw;

        let ids: Vec<String> = effects.iter().map(|e| e.id.id(host)).collect();
        longest.keep_only(ids.iter().map(String::as_str));
        let mut widest = 0.0_f32;
        let rows: Vec<Row> = effects
            .iter()
            .zip(&ids)
            .map(|(e, id)| {
                let (ns, path) = id.split_once(':').unwrap_or(("minecraft", id));
                let level = roman_amplifier(e.amplifier);
                let title = if full {
                    let name = host
                        .translate(&format!("effect.{ns}.{path}"))
                        .unwrap_or_else(|| path.replace('_', " "));
                    if level.is_empty() { name } else { format!("{name} {level}") }
                } else {
                    level.to_owned()
                };
                let (timer, timer_color) = format_timer(e.duration, flash);
                let width = if full {
                    draw.text_width(&title).max(draw.text_width(&timer))
                } else if title.is_empty() {
                    draw.text_width(&timer)
                } else {
                    draw.text_width(&format!("{title} {timer}"))
                };
                widest = widest.max(width);
                let bar_color = vanilla_color(id).unwrap_or_else(|| {
                    match e.id.category(host) {
                        Some(EffectCategory::Harmful) => CATEGORY_COLORS[1],
                        Some(EffectCategory::Neutral) => CATEGORY_COLORS[2],
                        _ => CATEGORY_COLORS[0],
                    }
                });
                Row {
                    icon: icon_sprite(id),
                    title,
                    timer,
                    timer_color,
                    bar_color,
                    progress: longest.progress(id, e.duration),
                }
            })
            .collect();
        drop(longest);

        let row_h = row_height(if full { 0 } else { 1 });
        let (w, h) = (24.0 + widest + 6.0, rows.len() as f32 * row_h + 2.0);
        let (x, y) = event.corners.place(corner, w, h);
        if host.setting_bool("background").unwrap_or(true) {
            draw.fill([x, y, w, h], BACKGROUND);
        }
        let bars = host.setting_bool("show_bars").unwrap_or(true);
        for (i, row) in rows.iter().enumerate() {
            let ry = y + 2.0 + i as f32 * row_h;
            let icon_y = if full { ry + 1.0 } else { ry };
            draw.sprite(&row.icon, [0.0, 0.0, 18.0, 18.0], [x + 3.0, icon_y, 18.0, 18.0], None);
            let tx = x + 24.0;
            let timer_argb = 0xFF00_0000 | row.timer_color;
            if full {
                draw.text(&row.title, [tx, ry + 1.0], 0xFF00_0000 | COLOR_NAME, true);
                draw.text(&row.timer, [tx, ry + 10.0], timer_argb, true);
            } else if row.title.is_empty() {
                draw.text(&row.timer, [tx, ry + 5.0], timer_argb, true);
            } else {
                draw.text(&format!("{} {}", row.title, row.timer), [tx, ry + 5.0], timer_argb, true);
            }
            if bars {
                let (bx, by, bw) = (x + 3.0, ry + row_h - 3.0, (w - 6.0).max(16.0));
                draw.fill([bx, by, bw, 2.0], BAR_TRACK);
                let fill = (bw * row.progress).clamp(0.0, bw);
                if fill > 0.5 {
                    draw.fill([bx, by, fill, 2.0], 0xFF00_0000 | (row.bar_color & 0xFF_FFFF));
                }
            }
        }
    }
}
