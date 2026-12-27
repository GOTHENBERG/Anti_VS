use super::*;

mod data;
mod draft;

use super::data::{DisplayText, rounded_key};
use data::BossLayout;
use draft::DraftCache;

#[derive(Default)]
pub(crate) struct BossHudCache {
    pub(super) keys: HudKeys,
    pub(super) vitals: super::vitals::Vitals,
    clock: super::data::HudClock,
    panels: PanelCache,
    hp: DisplayText<(u64, u64)>,
    xp: DisplayText<(u64, u64)>,
    armor: DisplayText<(u64, u64)>,
    dash: DisplayText<(bool, u64, u32, Option<u64>)>,
    level: DisplayText<u32>,
    pending: DisplayText<usize>,
    weapon_levels: [DisplayText<(u32, bool, u8)>; 6],
    passive_levels: [DisplayText<u8>; 6],
    draft: DraftCache,
}

pub(super) fn feedback_top(width: f32) -> f32 {
    let layout = BossLayout::new(width);
    layout.panel.bottom().max(layout.controls[2].bottom()) + 3.
}

pub(crate) fn boss_hud_blocks_pointer(size: Vec2, mouse: Vec2, has_modal: bool) -> bool {
    has_modal || BossLayout::new(size.x).blocks_pointer(mouse)
}

pub fn render_boss_ui(
    world: &MatchView<'_>,
    clock: &GameClock,
    fonts: &GameFonts,
    textures: &GameTextures,
    is_muted: bool,
    current_track: &str,
    control_scheme: crate::render::main_menu::BossControlScheme,
    camera_center: Vec2,
    camera_zoom: f32,
    cache: &mut BossHudCache,
) -> UiInteraction {
    let w = screen_width();
    let h = screen_height();
    let (mx, my) = crate::camera_input::hud_mouse();
    let mut interaction = UiInteraction::default();
    let mut hovered_weapon = None;
    let mut hovered_passive = None;
    if control_scheme == crate::render::main_menu::BossControlScheme::MouseRts {
        draw_minimap(
            world,
            camera_center,
            camera_zoom,
            fonts,
            &mut interaction,
            HudViewport::unscaled(),
            MinimapControl::Waypoints,
        );
    }

    // 1. Верхняя панель характеристик Босса (центрированная)
    let layout = BossLayout::new(w);
    let Rect {
        x: panel_x,
        y: panel_y,
        w: panel_w,
        h: panel_h,
    } = layout.panel;
    let compact = layout.compact;
    let boss = world.bosses.row(0);

    draw_rectangle(panel_x, panel_y, panel_w, panel_h, Color::from_rgba(15, 19, 35, 248));
    draw_rectangle_lines(
        panel_x,
        panel_y,
        panel_w,
        panel_h,
        1.5,
        Color::from_rgba(181, 133, 86, 230),
    );

    // Строка 1: Имя, Уровень, HP полоса, XP полоса
    fonts.draw_heading(&boss.boss_name, panel_x + 12.0, panel_y + 17.0, 13.0, GOLD);
    let level = boss.boss_inventory.level;
    let lvl_str = cache.level.get(level, format_args!("Ур. {level}"));
    fonts.draw_heading(
        lvl_str,
        panel_x + if compact { panel_w - 55.0 } else { 190.0 },
        panel_y + 17.0,
        12.0,
        WHITE,
    );

    // HP полоса
    let hp_bar_w = layout.hp_bar.w;
    let hp_bar_x = layout.hp_bar.x;
    let hp_bar_y = layout.hp_bar.y;
    let (hp, max_hp) = (boss.boss_health.current, boss.boss_health.max);
    cache.vitals.draw(layout.hp_bar, boss.id, hp, max_hp, clock.time_remaining_secs());
    let hp_txt = cache.hp.get(
        (rounded_key(hp, 1.0), rounded_key(max_hp, 1.0)),
        format_args!("{hp:.0} / {max_hp:.0} HP"),
    );
    let hp_size = 10. * ((hp_bar_w - 4.).max(1.) / fonts.measure_text(hp_txt, 10.).width.max(1.)).min(1.);
    let hp_tw = fonts.measure_text(hp_txt, hp_size).width;
    let left = hp_bar_x + (hp_bar_w - hp_tw) / 2.;
    for (dx, dy) in [(0., -1.), (-1., 0.), (1., 0.), (0., 1.)] {
        fonts.draw_text(hp_txt, left + dx, hp_bar_y + 10. + dy, hp_size, Color::from_hex(0x171322));
    }
    fonts.draw_text(hp_txt, left, hp_bar_y + 10., hp_size, WHITE);

    // XP полоса
    let xp_bar_w = layout.xp_bar.w;
    let xp_bar_x = layout.xp_bar.x;
    let xp_bar_y = layout.xp_bar.y;
    let xp_frac = (boss.boss_inventory.current_xp / boss.boss_inventory.xp_to_next_level.max(1.0)).clamp(0.0, 1.0);
    draw_rectangle(xp_bar_x, xp_bar_y, xp_bar_w, 13.0, Color::new(0.08, 0.12, 0.22, 0.95));
    draw_rectangle(xp_bar_x, xp_bar_y, xp_bar_w * xp_frac, 13.0, SKYBLUE);
    draw_rectangle_lines(xp_bar_x, xp_bar_y, xp_bar_w, 13.0, 1.0, Color::new(0.2, 0.4, 0.7, 0.9));
    let (xp, next_xp) = (boss.boss_inventory.current_xp, boss.boss_inventory.xp_to_next_level);
    let xp_txt = cache.xp.get(
        (rounded_key(xp, 1.0), rounded_key(next_xp, 1.0)),
        format_args!("{xp:.0} / {next_xp:.0} XP"),
    );
    let xp_tw = fonts.measure_text(xp_txt, 10.0).width;
    fonts.draw_text(
        xp_txt,
        xp_bar_x + (xp_bar_w - xp_tw) / 2.0,
        xp_bar_y + 10.0,
        10.0,
        WHITE,
    );

    // Строка 2: Броня с формулой физ. резиста, Рывок, Оповещение о Level-Up
    let armor_val = boss.boss_resistances.flat_armor;
    let armor_pct = boss.boss_resistances.physical_reduction_from_armor() * 100.0;
    let armor_str = cache.armor.get(
        (rounded_key(armor_val, 10.0), rounded_key(armor_pct, 10.0)),
        format_args!("Броня: {armor_val:.1} ({armor_pct:.1}% физ. защиты)"),
    );
    fonts.draw_text(
        armor_str,
        panel_x + 12.0,
        layout.stats_y,
        11.0,
        Color::new(0.85, 0.88, 0.95, 1.0),
    );

    let dash_ready = boss.boss_dash_cooldown <= 0.0;
    let elapsed = cache.clock.elapsed(clock);
    let cooldown = boss.boss_dash_cooldown.max(0.0);
    let dash_key = (dash_ready, rounded_key(cooldown, 10.0), clock.elapsed_display_seconds(), cache.keys.revision);
    let dash_binding = &cache.keys.dash;
    let dash_str = if dash_ready {
        cache
            .dash
            .get(dash_key, format_args!("Рывок: ГОТОВ [{dash_binding}]   T: {elapsed}"))
    } else {
        cache
            .dash
            .get(dash_key, format_args!("Рывок: {cooldown:.1}с   T: {elapsed}"))
    };
    fonts.draw_text(
        dash_str,
        layout.dash_x,
        layout.dash_y,
        11.0,
        if dash_ready {
            GOLD
        } else {
            Color::new(0.7, 0.7, 0.8, 1.0)
        },
    );

    if boss.pending_level_ups > 0 {
        let pulse = (get_time() as f32 * 6.0).sin().abs();
        let lvlup_col = Color::new(1.0, 0.7 + pulse * 0.3, 0.1, 1.0);
        let pending = boss.pending_level_ups;
        let text = cache.pending.get(pending, format_args!("LEVEL UP! (x{pending})"));
        fonts.draw_heading(text, layout.pending_x, layout.dash_y, 11.5, lvlup_col);
    }

    // Строка 3: Инвентарь Оружия (6 слотов) и Пассивок (6 слотов)
    let w_slot_s = layout.weapon_size;
    let w_slot_gap = 4.0;
    let w_start_x = panel_x + 12.0;
    let w_y = layout.weapon_y;

    fonts.draw_heading("ОРУЖИЕ", w_start_x, w_y + 10.0, 9.5, SKYBLUE);

    let slots_offset_x = w_start_x + 52.0;
    for i in 0..6 {
        let sx = slots_offset_x + (i as f32) * (w_slot_s + w_slot_gap);
        let is_hover = mx >= sx && mx <= sx + w_slot_s && my >= w_y && my <= w_y + w_slot_s;
        if is_hover {
            interaction.is_mouse_over_ui = true;
        }

        draw_rectangle(sx, w_y, w_slot_s, w_slot_s, Color::new(0.05, 0.06, 0.09, 0.95));

        if let Some(w) = boss.boss_inventory.weapons.get(i) {
            let (border_col, bg_col) = if w.is_evolved {
                (GOLD, Color::new(0.40, 0.22, 0.05, 0.9))
            } else {
                (Color::new(0.3, 0.6, 0.9, 0.9), Color::new(0.08, 0.18, 0.32, 0.9))
            };
            draw_rectangle(sx + 2.0, w_y + 2.0, w_slot_s - 4.0, w_slot_s - 4.0, bg_col);
            draw_rectangle_lines(
                sx,
                w_y,
                w_slot_s,
                w_slot_s,
                if w.is_evolved { 2.0 } else { 1.5 },
                border_col,
            );

            if let Some(icon) = textures.get_weapon_icon(w.kind) {
                draw_texture_ex(
                    icon,
                    sx + 3.0,
                    w_y + 3.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(w_slot_s - 6.0, w_slot_s - 6.0)),
                        ..Default::default()
                    },
                );
            }

            // Маска перезарядки оружия (Cooldown sweep)
            let cd_ratio = (w.cooldown_timer / w.base_cooldown.max(0.05)).clamp(0.0, 1.0);
            if cd_ratio > 0.0 {
                let mask_h = (w_slot_s - 4.0) * cd_ratio;
                draw_rectangle(
                    sx + 2.0,
                    w_y + 2.0 + (w_slot_s - 4.0 - mask_h),
                    w_slot_s - 4.0,
                    mask_h,
                    Color::new(0.0, 0.0, 0.0, 0.55),
                );
            }

            // Бейдж уровня
            let tag = &mut cache.weapon_levels[i];
            let key = (w.limit_break_level, w.is_evolved, w.level);
            let lvl_tag = if w.limit_break_level > 0 {
                tag.get(key, format_args!("+{}", w.limit_break_level))
            } else if w.is_evolved {
                "MAX"
            } else {
                tag.get(key, format_args!("{}", w.level))
            };
            let tag_w = fonts.measure_heading(lvl_tag, 9.5).width + 3.0;
            draw_rectangle(
                sx + w_slot_s - tag_w,
                w_y + w_slot_s - 10.0,
                tag_w,
                10.0,
                Color::new(0.0, 0.0, 0.0, 0.85),
            );
            fonts.draw_heading(
                lvl_tag,
                sx + w_slot_s - tag_w + 1.0,
                w_y + w_slot_s - 1.5,
                9.5,
                if w.is_evolved { GOLD } else { WHITE },
            );

            if is_hover {
                hovered_weapon = Some((w, sx, w_y));
            }
        } else {
            draw_rectangle_lines(sx, w_y, w_slot_s, w_slot_s, 1.0, Color::new(0.2, 0.22, 0.28, 0.6));
            draw_line(
                sx + 8.0,
                w_y + 8.0,
                sx + w_slot_s - 8.0,
                w_y + w_slot_s - 8.0,
                1.0,
                Color::new(0.25, 0.25, 0.35, 0.4),
            );
        }
    }

    // Пассивные реликвии
    let p_start_x = layout.passive_x;
    fonts.draw_heading("РЕЛИКВИИ", p_start_x, layout.passive_y + 10.0, 9.5, PURPLE);

    let p_slots_x = p_start_x + 58.0;
    let p_slot_s = layout.passive_size;
    let p_slot_gap = 4.0;
    for i in 0..6 {
        let sx = p_slots_x + (i as f32) * (p_slot_s + p_slot_gap);
        let sy = layout.passive_y;
        let is_hover = mx >= sx && mx <= sx + p_slot_s && my >= sy && my <= sy + p_slot_s;
        if is_hover {
            interaction.is_mouse_over_ui = true;
        }

        draw_rectangle(sx, sy, p_slot_s, p_slot_s, Color::new(0.05, 0.04, 0.08, 0.95));

        if let Some(p) = boss.boss_inventory.passives.get(i) {
            draw_rectangle(
                sx + 1.0,
                sy + 1.0,
                p_slot_s - 2.0,
                p_slot_s - 2.0,
                Color::new(0.26, 0.10, 0.34, 0.9),
            );
            draw_rectangle_lines(sx, sy, p_slot_s, p_slot_s, 1.5, Color::new(0.75, 0.40, 0.90, 0.95));

            if let Some(icon) = textures.get_passive_icon(p.kind) {
                draw_texture_ex(
                    icon,
                    sx + 2.0,
                    sy + 2.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(p_slot_s - 4.0, p_slot_s - 4.0)),
                        ..Default::default()
                    },
                );
            }

            let lvl_tag = cache.passive_levels[i].get(p.level, format_args!("{}", p.level));
            let tag_w = fonts.measure_heading(lvl_tag, 9.0).width + 3.0;
            draw_rectangle(
                sx + p_slot_s - tag_w,
                sy + p_slot_s - 9.0,
                tag_w,
                9.0,
                Color::new(0.0, 0.0, 0.0, 0.85),
            );
            fonts.draw_heading(lvl_tag, sx + p_slot_s - tag_w + 1.0, sy + p_slot_s - 1.0, 9.0, GOLD);

            if is_hover {
                hovered_passive = Some((p, sx, sy));
            }
        } else {
            draw_rectangle_lines(sx, sy, p_slot_s, p_slot_s, 1.0, Color::new(0.25, 0.20, 0.30, 0.5));
        }
    }

    // Кнопки Пауза и Звук в правом верхнем углу
    let [pause, sound, mode_btn] = layout.controls;
    let pause_hover = contains_rect(pause, mx, my);
    let sound_hover = contains_rect(sound, mx, my);
    draw_rectangle(
        pause.x,
        pause.y,
        pause.w,
        pause.h,
        if pause_hover {
            Color::new(0.30, 0.19, 0.10, 1.0)
        } else {
            Color::new(0.10, 0.11, 0.16, 0.96)
        },
    );
    draw_rectangle_lines(
        pause.x,
        pause.y,
        pause.w,
        pause.h,
        1.0,
        if pause_hover { GOLD } else { GRAY },
    );
    fonts.draw_heading("Пауза [Esc]", pause.x + 20.0, pause.y + 19.0, 11.0, WHITE);

    draw_rectangle(
        sound.x,
        sound.y,
        sound.w,
        sound.h,
        if sound_hover {
            Color::new(0.18, 0.20, 0.29, 1.0)
        } else {
            Color::new(0.08, 0.09, 0.14, 0.96)
        },
    );
    draw_rectangle_lines(
        sound.x,
        sound.y,
        sound.w,
        sound.h,
        1.0,
        if sound_hover { SKYBLUE } else { DARKGRAY },
    );
    let sound_label = &cache.keys.sound[usize::from(is_muted)];
    fonts.draw_heading(
        sound_label,
        sound.x + 12.0,
        sound.y + 17.0,
        10.0,
        if is_muted { RED } else { GREEN },
    );

    if is_mouse_button_pressed(MouseButton::Left) && pause_hover {
        interaction.clicked_pause = true;
    }
    if is_mouse_button_pressed(MouseButton::Left) && sound_hover {
        interaction.clicked_sound_toggle = true;
    }

    let mode_hover = contains_rect(mode_btn, mx, my);
    draw_rectangle(
        mode_btn.x,
        mode_btn.y,
        mode_btn.w,
        mode_btn.h,
        if mode_hover {
            Color::new(0.24, 0.18, 0.28, 1.0)
        } else {
            Color::new(0.08, 0.09, 0.14, 0.96)
        },
    );
    draw_rectangle_lines(
        mode_btn.x,
        mode_btn.y,
        mode_btn.w,
        mode_btn.h,
        1.0,
        if mode_hover { GOLD } else { DARKGRAY },
    );
    let mode_label = match control_scheme {
        crate::render::main_menu::BossControlScheme::DirectKeyboard => &cache.keys.mode_keyboard,
        crate::render::main_menu::BossControlScheme::MouseRts => &cache.keys.mode_rts,
    };
    fonts.draw_heading(
        mode_label,
        mode_btn.x + 12.0,
        mode_btn.y + 17.0,
        10.0,
        if mode_hover { GOLD } else { WHITE },
    );

    if is_mouse_button_pressed(MouseButton::Left) && mode_hover {
        interaction.toggle_control_scheme = true;
    }

    if layout.blocks_pointer(vec2(mx, my)) {
        interaction.is_mouse_over_ui = true;
    }

    if !current_track.is_empty() {
        let track_y = if control_scheme == crate::render::main_menu::BossControlScheme::MouseRts {
            h - 5.0
        } else {
            h - 16.0
        };
        fonts.draw_text(current_track, 18.0, track_y, 10.0, Color::new(0.68, 0.70, 0.78, 0.82));
    }

    // Тултипы при наведении
    if let Some((weapon, x, y)) = hovered_weapon {
        draw_weapon_tooltip(weapon, x, y, vec2(w, h), fonts, &mut cache.panels);
    }
    if let Some((passive, x, y)) = hovered_passive {
        draw_passive_tooltip(passive, x, y, vec2(w, h), fonts, &mut cache.panels);
    }

    if let Some(options) = &boss.level_up_options {
        return draft::render(options, boss, fonts, textures, &mut cache.draft);
    }
    cache.draft.reset_page();
    interaction
}
