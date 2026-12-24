use super::*;
use super::data::{DisplayText, HudClock, rounded_key};
use crate::ecs::components::inventory::{MAX_PASSIVE_SLOTS, MAX_WEAPON_SLOTS};

#[cfg(feature = "qa-panel")]
#[path = "../../qa/hud.rs"]
mod qa;
mod cards;
mod world_hover;

use cards::{SUMMON_KEYS, page_cards};
use world_hover::WorldHover;

#[derive(Default)]
pub(crate) struct DirectorHudCache {
    pub(super) keys: HudKeys,
    pub(super) max_batch_held: Option<bool>,
    #[cfg(feature = "qa-panel")]
    qa: Option<qa::HudInput>,
    pub(super) vitals: super::vitals::Vitals,
    clock: HudClock,
    track_tooltip: String,
    health: DisplayText<(u32, u64, u64, u64, Option<u64>)>,
    poison: DisplayText<u64>,
    weapon_levels: [DisplayText<(u32, bool, u8)>; MAX_WEAPON_SLOTS],
    passive_levels: [DisplayText<u8>; MAX_PASSIVE_SLOTS],
    points: DisplayText<u64>,
    income: DisplayText<u64>,
    altar_count: DisplayText<usize>,
    walls: DisplayText<usize>,
    wall_cooldown: DisplayText<u64>,
    hero_cooldown: DisplayText<u64>,
    altar_cooldowns: [DisplayText<u64>; 8],
    grades: [DisplayText<u32>; 3],
    obelisk: DisplayText<(&'static str, u64)>,
    world_hover: WorldHover,
    panels: PanelCache,
}

pub(super) fn draw_director_hud(
    frame: &RenderFrame<'_>,
    clock: &GameClock,
    fonts: &GameFonts,
    cam_pos: Vec2,
    cam_zoom: f32,
    textures: &GameTextures,
    is_muted: bool,
    current_track: &str,
    show_minimap: bool,
    viewport: HudViewport,
    cache: &mut DirectorHudCache,
) -> UiInteraction {
    let world = &frame.state;
    let screen_w = viewport.size.x;
    let screen_h = viewport.size.y;
    let (mx, my) = viewport.mouse();
    // Only offline QA embeds this same HUD inside a smaller playfield.
    #[cfg(feature = "qa-panel")]
    let (mx, my) = cache.qa.map_or((mx, my), |q| q.mouse.into());
    #[cfg(feature = "qa-panel")]
    let input = cache.qa;
    #[cfg(feature = "qa-panel")]
    let is_mouse_button_pressed = |button| input.map_or_else(
        || macroquad::prelude::is_mouse_button_pressed(button),
        |q| if button == MouseButton::Left { q.left } else { q.right },
    );
    let mut hovered_tooltip: Option<HoverTooltip> = None;
    let mut interaction = UiInteraction::default();

    // 1. Верхний цифровой таймер обратного отсчета (справа сверху)
    let timer_box_w = 165.0;
    let timer_box_h = 44.0;
    let timer_box_x = screen_w - timer_box_w - 20.0;
    let timer_box_y = 14.0;

    draw_rectangle(timer_box_x, timer_box_y, timer_box_w, timer_box_h, Color::from_rgba(15, 19, 35, 248));
    draw_rectangle_lines(timer_box_x, timer_box_y, timer_box_w, timer_box_h, 1.8, Color::from_rgba(181, 133, 86, 230));

    fonts.draw_text("ОСТАЛОСЬ ВРЕМЕНИ", timer_box_x + 12.0, timer_box_y + 14.0, 10.0, Color::new(0.8, 0.75, 0.5, 0.9));
    let timer_text = cache.clock.remaining(clock);
    fonts.draw_heading(timer_text, timer_box_x + 12.0, timer_box_y + 36.0, 22.0, WHITE);

    // 1.1 Кнопка Паузы прямо под таймером
    let pause_btn_w = timer_box_w;
    let pause_btn_h = 28.0;
    let pause_btn_x = timer_box_x;
    let pause_btn_y = timer_box_y + timer_box_h + 6.0;
    if !cfg!(feature = "qa-panel") {
        let pause_hover = mx >= pause_btn_x && mx <= pause_btn_x + pause_btn_w && my >= pause_btn_y && my <= pause_btn_y + pause_btn_h;
        if pause_hover {
            interaction.is_mouse_over_ui = true;
        }
        draw_rectangle(pause_btn_x, pause_btn_y, pause_btn_w, pause_btn_h, if pause_hover { Color::new(0.32, 0.22, 0.12, 1.0) } else { Color::new(0.12, 0.11, 0.10, 0.95) });
        draw_rectangle_lines(pause_btn_x, pause_btn_y, pause_btn_w, pause_btn_h, 1.5, if pause_hover { GOLD } else { GRAY });
        let p_label = "Пауза [Esc]";
        let pw = fonts.measure_heading(p_label, 12.0).width;
        fonts.draw_heading(p_label, pause_btn_x + (pause_btn_w - pw) / 2.0, pause_btn_y + 18.0, 12.0, if pause_hover { GOLD } else { WHITE });

        if is_mouse_button_pressed(MouseButton::Left) && pause_hover {
            interaction.clicked_pause = true;
        }
    }

    // 1.2 Кнопка переключения звука [M] под кнопкой паузы
    let sound_btn_w = timer_box_w;
    let sound_btn_h = 24.0;
    let sound_btn_x = timer_box_x;
    let sound_btn_y = if cfg!(feature = "qa-panel") { pause_btn_y } else { pause_btn_y + pause_btn_h + 5.0 };
    let sound_hover = mx >= sound_btn_x && mx <= sound_btn_x + sound_btn_w && my >= sound_btn_y && my <= sound_btn_y + sound_btn_h;
    if sound_hover {
        interaction.is_mouse_over_ui = true;
    }
    draw_rectangle(sound_btn_x, sound_btn_y, sound_btn_w, sound_btn_h, if sound_hover { Color::new(0.25, 0.22, 0.32, 1.0) } else { Color::new(0.10, 0.11, 0.15, 0.95) });
    draw_rectangle_lines(sound_btn_x, sound_btn_y, sound_btn_w, sound_btn_h, 1.2, if sound_hover { GOLD } else { DARKGRAY });
    let s_label = &cache.keys.sound[usize::from(is_muted)];
    let sw = fonts.measure_heading(s_label, 11.0).width;
    fonts.draw_heading(s_label, sound_btn_x + (sound_btn_w - sw) / 2.0, sound_btn_y + 16.0, 11.0, if is_muted { RED } else if sound_hover { GOLD } else { GREEN });

    if is_mouse_button_pressed(MouseButton::Left) && sound_hover {
        interaction.clicked_sound_toggle = true;
    }

    // 1.3 Кнопка переключения трека [N] под кнопкой звука
    if !cfg!(feature = "qa-panel") {
        let track_btn_w = timer_box_w;
        let track_btn_h = 24.0;
        let track_btn_x = timer_box_x;
        let track_btn_y = sound_btn_y + sound_btn_h + 5.0;
        let track_hover = mx >= track_btn_x && mx <= track_btn_x + track_btn_w && my >= track_btn_y && my <= track_btn_y + track_btn_h;
        if track_hover {
            interaction.is_mouse_over_ui = true;
        }
        draw_rectangle(track_btn_x, track_btn_y, track_btn_w, track_btn_h, if track_hover { Color::new(0.20, 0.25, 0.38, 1.0) } else { Color::new(0.10, 0.11, 0.15, 0.95) });
        draw_rectangle_lines(track_btn_x, track_btn_y, track_btn_w, track_btn_h, 1.2, if track_hover { SKYBLUE } else { DARKGRAY });
        let t_label = &cache.keys.track;
        let tw = fonts.measure_heading(t_label, 11.0).width;
        let t_col = if track_hover { GOLD } else { SKYBLUE };
        let t_start_x = track_btn_x + (track_btn_w - (tw + 12.0)) / 2.0;
        fonts.draw_heading(t_label, t_start_x, track_btn_y + 16.0, 11.0, t_col);
        // Процедурные стрелки вперед [►►] вместо символа '>'
        let ar_x = t_start_x + tw + 4.0;
        let ar_y = track_btn_y + track_btn_h / 2.0;
        draw_triangle(Vec2::new(ar_x + 4.0, ar_y), Vec2::new(ar_x, ar_y - 3.5), Vec2::new(ar_x, ar_y + 3.5), t_col);
        draw_triangle(Vec2::new(ar_x + 8.0, ar_y), Vec2::new(ar_x + 4.0, ar_y - 3.5), Vec2::new(ar_x + 4.0, ar_y + 3.5), t_col);

        if is_mouse_button_pressed(MouseButton::Left) && track_hover {
            interaction.clicked_next_track = true;
        }

        // Всплывающая подсказка с названием текущего трека при наведении курсора
        if track_hover {
            const PREFIX: &str = "Сейчас играет: ";
            if cache.track_tooltip.strip_prefix(PREFIX) != Some(current_track) {
                cache.track_tooltip.clear();
                cache.track_tooltip.push_str(PREFIX);
                cache.track_tooltip.push_str(current_track);
            }
            let tt_txt = &cache.track_tooltip;
            let tt_w = fonts.measure_text(tt_txt, 11.0).width + 16.0;
            let tt_x = (track_btn_x - tt_w - 6.0).max(10.0);
            let tt_y = track_btn_y;
            draw_rectangle(tt_x, tt_y, tt_w, 24.0, Color::new(0.06, 0.08, 0.14, 0.96));
            draw_rectangle_lines(tt_x, tt_y, tt_w, 24.0, 1.0, GOLD);
            fonts.draw_text(tt_txt, tt_x + 8.0, tt_y + 16.0, 11.0, WHITE);
        }
    }

    // 2. Полоска здоровья Босса и Опыт (сверху по центру)
    let bar_w = 560.0;
    let bar_h = 22.0;
    let bar_x = (screen_w - bar_w) / 2.0;
    let bar_y = 14.0;

    let boss = world.bosses.row(0);
    let level = boss.boss_inventory.level;
    let hp = boss.boss_health.current;
    let max_hp = boss.boss_health.max;
    cache.vitals.draw(Rect::new(bar_x, bar_y, bar_w, bar_h), boss.id, hp, max_hp, clock.time_remaining_secs());
    // Keep the poison status independent from the current health threshold.
    if boss.boss_poison_timer > 0. {
        draw_rectangle(bar_x + 2., bar_y + 2., bar_w - 4., 2., Color::from_hex(0xc983ff));
    }
    let armor = boss.boss_resistances.flat_armor;
    let poison_dps = boss.boss_poison_dps;
    let poison_key = (boss.boss_poison_timer > 0.0).then(|| rounded_key(poison_dps, 1.0));
    let poison_tag = if let Some(key) = poison_key {
        cache.poison.get(key, format_args!(" | ЯД (-{poison_dps:.0}/с)"))
    } else {
        ""
    };
    let hp_text = cache.health.get(
        (level, rounded_key(hp, 1.0), rounded_key(max_hp, 1.0), rounded_key(armor, 10.0), poison_key),
        format_args!("ВЕРХОВНЫЙ ПАЛАДИН (Ур. {level}) | {hp:.0} / {max_hp:.0} HP | Броня: {armor:.1}{poison_tag}"),
    );
    let hp_size = 13.5 * ((bar_w - 12.) / fonts.measure_heading(hp_text, 13.5).width.max(1.)).min(1.);
    let left = (screen_w - fonts.measure_heading(hp_text, hp_size).width) / 2.;
    for (dx, dy) in [(0., -1.), (-1., 0.), (1., 0.), (0., 1.)] {
        fonts.draw_heading(hp_text, left + dx, bar_y + 16. + dy, hp_size, Color::from_hex(0x171322));
    }
    fonts.draw_heading(hp_text, left, bar_y + 16., hp_size, WHITE);

    // Полоска опыта босса
    let xp_ratio = (world.bosses.boss_inventory[0].current_xp / world.bosses.boss_inventory[0].xp_to_next_level).clamp(0.0, 1.0);
    draw_rectangle(bar_x, bar_y + bar_h + 3.0, bar_w, 4.0, Color::new(0.12, 0.12, 0.20, 0.9));
    draw_rectangle(bar_x, bar_y + bar_h + 3.0, bar_w * xp_ratio, 4.0, SKYBLUE);

    // 3. ДВА РАЗДЕЛЬНЫХ ПОЛЯ: ОРУЖИЕ И ПАССИВНЫЕ РЕЛИКВИИ
    let field_y = bar_y + bar_h + 10.0;
    let field_w = 270.0;
    let field_h = 78.0;
    let slot_size = 40.0;
    let slot_gap = 4.0;

    // 3.1 Левое поле: Оружие Босса (6 слотов)
    let wep_field_x = bar_x;
    draw_rectangle(wep_field_x, field_y, field_w, field_h, Color::new(0.07, 0.08, 0.12, 0.95));
    draw_rectangle_lines(wep_field_x, field_y, field_w, field_h, 1.5, Color::new(0.35, 0.50, 0.70, 0.85));
    fonts.draw_heading("ОРУЖИЕ БОССА", wep_field_x + 8.0, field_y + 14.0, 11.0, SKYBLUE);

    let wep_slots_start_x = wep_field_x + 4.0;
    let wep_slots_y = field_y + 22.0;

    for i in 0..6 {
        let sx = wep_slots_start_x + (i as f32) * (slot_size + slot_gap);
        let is_hover = mx >= sx && mx <= sx + slot_size && my >= wep_slots_y && my <= wep_slots_y + slot_size;
        if is_hover { interaction.is_mouse_over_ui = true; }

        draw_rectangle(sx, wep_slots_y, slot_size, slot_size, Color::new(0.04, 0.05, 0.08, 0.95));

        if let Some(w) = world.bosses.boss_inventory[0].weapons.get(i) {
            let (border_col, bg_col) = if w.is_evolved {
                (GOLD, Color::new(0.40, 0.22, 0.05, 0.9))
            } else {
                (Color::new(0.3, 0.6, 0.9, 0.9), Color::new(0.08, 0.18, 0.32, 0.9))
            };
            draw_rectangle(sx + 2.0, wep_slots_y + 2.0, slot_size - 4.0, slot_size - 4.0, bg_col);
            draw_rectangle_lines(sx, wep_slots_y, slot_size, slot_size, if w.is_evolved { 2.0 } else { 1.5 }, border_col);

            if let Some(icon) = textures.get_weapon_icon(w.kind) {
                draw_texture_ex(
                    icon,
                    sx + 3.0,
                    wep_slots_y + 3.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(slot_size - 6.0, slot_size - 6.0)),
                        ..Default::default()
                    },
                );
            }

            // Бейдж уровня в правом нижнем углу слота (с поддержкой Запредельного Возвышения Limit Break)
            let level_key = (w.limit_break_level, w.is_evolved, w.level);
            let lvl_tag = if w.limit_break_level > 0 {
                cache.weapon_levels[i].get(level_key, format_args!("+{}", w.limit_break_level))
            } else if w.is_evolved {
                "MAX"
            } else {
                cache.weapon_levels[i].get(level_key, format_args!("{}", w.level))
            };
            let tag_w = fonts.measure_heading(lvl_tag, 10.0).width + 4.0;
            let tag_bg = if w.limit_break_level > 0 {
                Color::new(0.50, 0.12, 0.65, 0.95)
            } else {
                Color::new(0.0, 0.0, 0.0, 0.85)
            };
            draw_rectangle(sx + slot_size - tag_w, wep_slots_y + slot_size - 11.0, tag_w, 11.0, tag_bg);
            fonts.draw_heading(lvl_tag, sx + slot_size - tag_w + 2.0, wep_slots_y + slot_size - 2.0, 10.0, if w.limit_break_level > 0 || w.is_evolved { GOLD } else { WHITE });

            // Значок [i] в правом верхнем углу слота для открытия полного Древа Синтеза
            let btn_i_w = 13.0;
            let btn_i_h = 12.0;
            let btn_i_x = sx + slot_size - btn_i_w - 2.0;
            let btn_i_y = wep_slots_y + 2.0;
            let is_i_hover = mx >= btn_i_x && mx <= btn_i_x + btn_i_w && my >= btn_i_y && my <= btn_i_y + btn_i_h;

            draw_rectangle(btn_i_x, btn_i_y, btn_i_w, btn_i_h, if is_i_hover { Color::new(0.35, 0.15, 0.50, 0.95) } else { Color::new(0.12, 0.14, 0.22, 0.90) });
            draw_rectangle_lines(btn_i_x, btn_i_y, btn_i_w, btn_i_h, 1.0, if is_i_hover { GOLD } else { SKYBLUE });
            let iw_text = fonts.measure_heading("i", 9.0).width;
            fonts.draw_heading("i", btn_i_x + (btn_i_w - iw_text) / 2.0, btn_i_y + 9.5, 9.0, if is_i_hover { GOLD } else { WHITE });

            if is_hover && is_mouse_button_pressed(MouseButton::Left) {
                interaction.open_item_inspection = Some(crate::render::item_dossier::ItemInspectionTarget::Weapon(w.kind, w.level, w.limit_break_level));
            }

            if is_hover {
                hovered_tooltip = Some(HoverTooltip::Weapon(w, sx, wep_slots_y));
            }
        } else {
            // Пустой слот оружия
            draw_rectangle_lines(sx, wep_slots_y, slot_size, slot_size, 1.0, Color::new(0.2, 0.22, 0.28, 0.7));
            draw_line(sx + 8.0, wep_slots_y + 8.0, sx + slot_size - 8.0, wep_slots_y + slot_size - 8.0, 1.0, Color::new(0.25, 0.25, 0.35, 0.4));
        }
    }

    // Центральный декоративный элемент между полями
    let div_cx = bar_x + bar_w / 2.0;
    draw_line(div_cx, field_y + 6.0, div_cx, field_y + field_h - 6.0, 1.5, Color::new(0.5, 0.45, 0.6, 0.6));
    draw_circle(div_cx, field_y + field_h / 2.0, 3.5, GOLD);

    // 3.2 Правое поле: Пассивные Реликвии (10 слотов: 2 ряда по 5)
    let pas_field_x = bar_x + bar_w - field_w;
    draw_rectangle(pas_field_x, field_y, field_w, field_h, Color::new(0.08, 0.06, 0.12, 0.95));
    draw_rectangle_lines(pas_field_x, field_y, field_w, field_h, 1.5, Color::new(0.60, 0.35, 0.75, 0.85));
    fonts.draw_heading("ПАССИВНЫЕ РЕЛИКВИИ", pas_field_x + 8.0, field_y + 14.0, 11.0, Color::new(0.85, 0.55, 1.0, 1.0));

    let p_slot_s = 26.0;
    let p_slot_gap = 5.0;
    let p_total_w = 5.0 * p_slot_s + 4.0 * p_slot_gap;
    let p_start_x = pas_field_x + (field_w - p_total_w) / 2.0;

    for i in 0..10 {
        let col_idx = (i % 5) as f32;
        let row_idx = (i / 5) as f32;
        let sx = p_start_x + col_idx * (p_slot_s + p_slot_gap);
        let sy = field_y + 19.0 + row_idx * (p_slot_s + 2.0);

        let is_hover = mx >= sx && mx <= sx + p_slot_s && my >= sy && my <= sy + p_slot_s;
        if is_hover { interaction.is_mouse_over_ui = true; }

        draw_rectangle(sx, sy, p_slot_s, p_slot_s, Color::new(0.05, 0.04, 0.08, 0.95));

        if let Some(p) = world.bosses.boss_inventory[0].passives.get(i) {
            draw_rectangle(sx + 1.0, sy + 1.0, p_slot_s - 2.0, p_slot_s - 2.0, Color::new(0.26, 0.10, 0.34, 0.9));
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
            draw_rectangle(sx + p_slot_s - tag_w, sy + p_slot_s - 9.0, tag_w, 9.0, Color::new(0.0, 0.0, 0.0, 0.85));
            fonts.draw_heading(lvl_tag, sx + p_slot_s - tag_w + 1.0, sy + p_slot_s - 1.0, 9.0, GOLD);

            // Значок [i] в правом верхнем углу слота пассивки
            let btn_i_w = 11.0;
            let btn_i_h = 10.0;
            let btn_i_x = sx + p_slot_s - btn_i_w - 1.0;
            let btn_i_y = sy + 1.0;
            let is_i_hover = mx >= btn_i_x && mx <= btn_i_x + btn_i_w && my >= btn_i_y && my <= btn_i_y + btn_i_h;

            draw_rectangle(btn_i_x, btn_i_y, btn_i_w, btn_i_h, if is_i_hover { Color::new(0.45, 0.15, 0.55, 0.95) } else { Color::new(0.15, 0.10, 0.22, 0.90) });
            draw_rectangle_lines(btn_i_x, btn_i_y, btn_i_w, btn_i_h, 1.0, if is_i_hover { GOLD } else { PURPLE });
            let iw_text = fonts.measure_heading("i", 8.0).width;
            fonts.draw_heading("i", btn_i_x + (btn_i_w - iw_text) / 2.0, btn_i_y + 8.0, 8.0, if is_i_hover { GOLD } else { WHITE });

            if is_hover && is_mouse_button_pressed(MouseButton::Left) {
                interaction.open_item_inspection = Some(crate::render::item_dossier::ItemInspectionTarget::Passive(p.kind, p.level));
            }

            if is_hover {
                hovered_tooltip = Some(HoverTooltip::Passive(p, sx, sy));
            }
        } else {
            // Пустой слот реликвии
            draw_rectangle_lines(sx, sy, p_slot_s, p_slot_s, 1.0, Color::new(0.25, 0.20, 0.30, 0.7));
            draw_circle_lines(sx + p_slot_s / 2.0, sy + p_slot_s / 2.0, 4.0, 1.0, Color::new(0.35, 0.25, 0.40, 0.4));
        }
    }

    // 4. Баннер Level-Up / Эволюции Босса
    if world.bosses.boss_inventory[0].perk_announcement_timer > 0.0 {
        if let Some(ref perk_text) = world.bosses.boss_inventory[0].last_chosen_perk {
            let banner_w = 480.0;
            let banner_h = 34.0;
            let bx = (screen_w - banner_w) / 2.0;
            let by = field_y + field_h + 8.0;

            draw_rectangle(bx, by, banner_w, banner_h, Color::new(0.08, 0.08, 0.14, 0.96));
            draw_rectangle_lines(bx, by, banner_w, banner_h, 2.0, GOLD);

            let tw = fonts.measure_heading(perk_text, 16.0).width;
            fonts.draw_heading(perk_text, (screen_w - tw) / 2.0, by + 23.0, 16.0, GOLD);
        }
    }

    // 4.1. Предупреждающий баннер активного Инфернального Разлома (Обелиска)
    let active_obelisk = first_active_obelisk_slot(world.structures);
    if let Some(slot) = active_obelisk {
        let pos = world.structures.pos[slot];
        let half_w = crate::core::MAP_WIDTH * 0.5;
        let half_h = crate::core::MAP_HEIGHT * 0.5;
        let corner_name = if pos.x < half_w && pos.y < half_h {
            "Северо-Запад"
        } else if pos.x >= half_w && pos.y < half_h {
            "Северо-Восток"
        } else if pos.x < half_w && pos.y >= half_h {
            "Юго-Запад"
        } else {
            "Юго-Восток"
        };
        let pulse = (get_time() as f32 * 4.5).sin() * 0.5 + 0.5;
        let banner_w = 640.0;
        let banner_h = 32.0;
        let bx = (screen_w - banner_w) / 2.0;
        let by = if world.bosses.boss_inventory[0].perk_announcement_timer > 0.0 {
            field_y + field_h + 46.0
        } else {
            field_y + field_h + 8.0
        };

        draw_rectangle(bx, by, banner_w, banner_h, Color::new(0.12, 0.04, 0.06, 0.94));
        let border_col = Color::new(1.0, 0.2 + 0.5 * pulse, 0.2, 0.95);
        draw_rectangle_lines(bx, by, banner_w, banner_h, 2.0, border_col);

        let seconds = world.structures.state_timer[slot].max(0.0);
        let warn_text = cache.obelisk.get((corner_name, rounded_key(seconds, 1.0)),
            format_args!("⚡ ИНФЕРНАЛЬНЫЙ РАЗЛОМ [{corner_name}]! ДО ПРОРЫВА: {seconds:.0} СЕК"));
        let tw = fonts.measure_heading(warn_text, 14.0).width;
        fonts.draw_heading(warn_text, (screen_w - tw) / 2.0, by + 21.0, 14.0, GOLD);
    }

    // 5. Верхняя левая кнопка: Кодекс [ Кодекс (I) ] с графической иконкой книги
    let codex_btn_w = 145.0;
    let codex_btn_h = 34.0;
    let codex_btn_x = 20.0;
    let codex_btn_y = 14.0;
    let codex_hover = mx >= codex_btn_x && mx <= codex_btn_x + codex_btn_w && my >= codex_btn_y && my <= codex_btn_y + codex_btn_h;
    if codex_hover {
        interaction.is_mouse_over_ui = true;
    }
    draw_rectangle(codex_btn_x, codex_btn_y, codex_btn_w, codex_btn_h, if codex_hover { Color::new(0.24, 0.16, 0.35, 1.0) } else { Color::new(0.12, 0.10, 0.18, 0.95) });
    draw_rectangle_lines(codex_btn_x, codex_btn_y, codex_btn_w, codex_btn_h, 1.5, if codex_hover { GOLD } else { GRAY });
    if let Some(ref book_tex) = textures.icon_book {
        draw_texture_ex(
            book_tex,
            codex_btn_x + 8.0,
            codex_btn_y + 6.0,
            if codex_hover { GOLD } else { WHITE },
            DrawTextureParams {
                dest_size: Some(Vec2::splat(22.0)),
                ..Default::default()
            },
        );
    }
    fonts.draw_heading(&cache.keys.codex, codex_btn_x + 36.0, codex_btn_y + 22.0, 14.0, if codex_hover { GOLD } else { WHITE });

    if is_mouse_button_pressed(MouseButton::Left) && codex_hover {
        interaction.clicked_codex = true;
    }

    // Подсказка навигации под кнопкой кодекса (в 2 компактные строки)
    if cfg!(feature = "qa-panel") {
        fonts.draw_text("ЛКМ: камера  /  T: к цели", 20., 62., 11.5, GOLD);
        fonts.draw_text("Колесо: масштаб", 20., 78., 11.5, GOLD);
    } else if viewport.sidebar_offset() > 0.0 {
        fonts.draw_text("Стрелки / ЛКМ: камера", 20.0, 62.0, 11.5, YELLOW);
        fonts.draw_text("Колесо: зум", 20.0, 78.0, 11.5, YELLOW);
        fonts.draw_text(&cache.keys.camera_center, 20.0, 94.0, 11.5, YELLOW);
    } else {
        fonts.draw_text("Стрелки: Камера | Колесо: Зум", 20.0, 62.0, 11.5, YELLOW);
        fonts.draw_text(&cache.keys.camera_center, 20.0, 78.0, 11.5, YELLOW);
    }

    // 6. ТАКТИЧЕСКАЯ МИНИКАРТА (В левой нижней части экрана)
    if show_minimap {
        #[cfg(feature = "qa-panel")]
        let blocked = interaction.is_mouse_over_ui;
        draw_minimap(world, cam_pos, cam_zoom, fonts, &mut interaction, viewport, MinimapControl::Camera);
        #[cfg(feature = "qa-panel")]
        if let Some(q) = input {
            // Minimap hover in the embedded viewport, not full-window coordinates.
            interaction.is_mouse_over_ui = blocked || q.over_map;
        }
    }

    // 7. СТИЛЬНАЯ ПАНЕЛЬ ОЧКОВ ДУШ И ДОХОДА В ОДНУ СТРОКУ (Справа внизу)
    if let Some(director) = world.directors.first() {
        let panel_w = 236.0;
        let panel_h = 40.0;
        let panel_x = screen_w - panel_w - 14.0;
        let panel_y = screen_h - panel_h - 16.0 - viewport.sidebar_offset();

        if mx >= panel_x && mx <= panel_x + panel_w && my >= panel_y && my <= panel_y + panel_h {
            interaction.is_mouse_over_ui = true;
            hovered_tooltip = Some(HoverTooltip::SoulsPlaque(panel_x, panel_y));
        }

        let altar_count = count_live_structures(world.structures, crate::content::structures::is_altar_structure_type);
        let total_income = director.income_rate + (altar_count as f32 * 3.0);

        // Внешняя темная обсидиановая плашка со скошенными углами и золотым кантом
        draw_rectangle(panel_x, panel_y, panel_w, panel_h, Color::new(0.06, 0.06, 0.09, 0.96));
        draw_rectangle_lines(panel_x, panel_y, panel_w, panel_h, 1.8, Color::new(0.85, 0.70, 0.25, 0.95));

        // Внутренний металлический блик
        draw_line(panel_x + 2.0, panel_y + 2.0, panel_x + panel_w - 2.0, panel_y + 2.0, 1.0, Color::new(1.0, 0.9, 0.5, 0.35));

        // Золотые заклепки по углам
        let rivet_col = Color::new(0.95, 0.8, 0.3, 1.0);
        draw_circle(panel_x + 4.0, panel_y + 4.0, 1.5, rivet_col);
        draw_circle(panel_x + panel_w - 4.0, panel_y + 4.0, 1.5, rivet_col);
        draw_circle(panel_x + 4.0, panel_y + panel_h - 4.0, 1.5, rivet_col);
        draw_circle(panel_x + panel_w - 4.0, panel_y + panel_h - 4.0, 1.5, rivet_col);

        // 1. Призрачная дымчатая иконка душ слева
        let time = get_time() as f32;
        let soul_icon_s = 24.0;
        let icon_x = panel_x + 6.0;
        let icon_y = panel_y + (panel_h - soul_icon_s) / 2.0;

        if let Some(s_tex) = textures.soul_ethereal.as_ref() {
            draw_texture_ex(
                s_tex,
                icon_x,
                icon_y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(soul_icon_s, soul_icon_s)),
                    ..Default::default()
                },
            );
        } else if let Some(c_tex) = textures.soul_crystal.as_ref() {
            draw_texture_ex(c_tex, icon_x, icon_y, GOLD, DrawTextureParams { dest_size: Some(Vec2::new(soul_icon_s, soul_icon_s)), ..Default::default() });
        } else {
            draw_circle(icon_x + 12.0, icon_y + 12.0, 8.0, SKYBLUE);
        }

        // Дымчатые парящие частицы душ (живой вайб душ)
        for p_i in 0..3 {
            let p_offset = (time * 2.2 + p_i as f32 * 1.5) % 2.5;
            let p_x = icon_x + 8.0 + (time * 3.5 + p_i as f32).sin() * 4.0;
            let p_y = icon_y + 14.0 - p_offset * 7.0;
            let p_alpha = (1.0 - p_offset / 2.5).clamp(0.0, 1.0) * 0.5;
            draw_circle(p_x, p_y, 1.5, Color::new(0.4, 0.9, 1.0, p_alpha));
        }

        // 2. Число Душ (крупное, золотое, в одну строку)
        let points_text = cache.points.get(rounded_key(director.points, 1.0), format_args!("{:.0}", director.points));
        fonts.draw_heading(points_text, panel_x + 33.0, panel_y + 26.0, 17.0, GOLD);
        let points_w = fonts.measure_heading(points_text, 17.0).width;

        // Разделитель 1
        let div1_x = panel_x + 37.0 + points_w;
        draw_line(div1_x, panel_y + 8.0, div1_x, panel_y + panel_h - 8.0, 1.0, DARKGRAY);

        // 3. Индикатор Дохода (в одну строку рядом с числом душ): +X.X [иконка душ] / 2с
        let inc_start_x = div1_x + 7.0;
        let inc_val_text = cache.income.get(rounded_key(total_income, 10.0), format_args!("+{total_income:.1}"));
        fonts.draw_heading(inc_val_text, inc_start_x, panel_y + 26.0, 12.5, GREEN);
        let inc_w = fonts.measure_heading(inc_val_text, 12.5).width;

        // Маленький символ очков душ прямо рядом с доходом
        let sm_soul_x = inc_start_x + inc_w + 2.0;
        let sm_soul_s = 15.0;
        if let Some(sm_tex) = textures.soul_ethereal_sm.as_ref() {
            draw_texture_ex(
                sm_tex,
                sm_soul_x,
                panel_y + (panel_h - sm_soul_s) / 2.0,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(sm_soul_s, sm_soul_s)),
                    ..Default::default()
                },
            );
        } else {
            draw_circle(sm_soul_x + 7.0, panel_y + panel_h / 2.0, 4.0, SKYBLUE);
        }

        let per_sec_x = sm_soul_x + sm_soul_s + 1.0;
        fonts.draw_text("/2с", per_sec_x, panel_y + 25.0, 10.5, SKYBLUE);
        let per_sec_w = fonts.measure_text("/2с", 10.5).width;

        // Разделитель 2
        let div2_x = per_sec_x + per_sec_w + 6.0;
        draw_line(div2_x, panel_y + 8.0, div2_x, panel_y + panel_h - 8.0, 1.0, DARKGRAY);

        // 4. Число алтарей
        let altar_str = cache.altar_count.get(altar_count, format_args!("Алтари: {altar_count}"));
        fonts.draw_heading(altar_str, div2_x + 6.0, panel_y + 25.0, 11.5, PURPLE);

        // Виджет стены остаётся отдельным; алтари выбираются на карточках мобов.
        let sw_w = panel_w;
        let sw_h = 52.0;
        let sw_y = panel_y - sw_h - 6.0;
        let ww_x = panel_x;
        let on_wall_cd = director.wall_cooldown > 0.0;
        let can_afford_wall = director.points >= crate::content::structures::WALL_COST;

        if mx >= ww_x && mx <= ww_x + sw_w && my >= sw_y && my <= sw_y + sw_h {
            interaction.is_mouse_over_ui = true;
            hovered_tooltip = Some(HoverTooltip::WallWidget(ww_x, sw_y));
            #[cfg(feature = "qa-panel")]
            if let Some(q) = cache.qa.as_mut() && q.left && (on_wall_cd || !can_afford_wall) {
                q.denied = Some(if on_wall_cd { "Стена на откате" } else { "Не хватает душ на стену" });
            }
            if is_mouse_button_pressed(MouseButton::Left) && !on_wall_cd && can_afford_wall {
                interaction.start_wall_placement = true;
            }
        }

        let ww_border = if on_wall_cd {
            Color::new(0.9, 0.25, 0.25, 0.95)
        } else if can_afford_wall {
            Color::new(0.4, 0.7, 0.9, 0.95)
        } else {
            GRAY
        };

        draw_rectangle(ww_x, sw_y, sw_w, sw_h, Color::new(0.08, 0.08, 0.14, 0.95));
        draw_rectangle_lines(ww_x, sw_y, sw_w, sw_h, 1.8, ww_border);

        if let Some(wall_tex) = textures.wall.as_ref() {
            let icon_s = 26.0;
            let icon_tint = if on_wall_cd { Color::new(0.8, 0.4, 0.4, 0.8) } else { WHITE };
            draw_texture_ex(
                wall_tex,
                ww_x + 5.0,
                sw_y + (sw_h - icon_s) / 2.0,
                icon_tint,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(icon_s, icon_s)),
                    ..Default::default()
                },
            );
        } else {
            draw_rectangle(ww_x + 8.0, sw_y + 14.0, 22.0, 22.0, GRAY);
        }

        let w_cx = ww_x + 38.0;
        fonts.draw_heading(&cache.keys.wall, w_cx, sw_y + 16.0, 10.5, SKYBLUE);
        if on_wall_cd {
            let cd_text = cache.wall_cooldown.get(rounded_key(director.wall_cooldown, 10.0),
                format_args!("{:.1}с", director.wall_cooldown));
            fonts.draw_text(cd_text, w_cx, sw_y + 30.0, 10.0, Color::new(1.0, 0.35, 0.35, 1.0));
            let prog = (1.0 - director.wall_cooldown / director.wall_max_cooldown).clamp(0.0, 1.0);
            draw_rectangle(w_cx, sw_y + 34.0, 70.0, 3.0, Color::new(0.2, 0.1, 0.1, 0.9));
            draw_rectangle(w_cx, sw_y + 34.0, 70.0 * prog, 3.0, SKYBLUE);
        } else if can_afford_wall {
            fonts.draw_text("ГОТОВА [10]", w_cx, sw_y + 30.0, 10.5, GREEN);
        } else {
            fonts.draw_text("10 Душ", w_cx, sw_y + 30.0, 10.0, GRAY);
        }
        let live_walls = count_live_structures(world.structures, |kind| kind == crate::content::structures::STRUCTURE_WALL);
        let w_cnt = cache.walls.get(live_walls, format_args!("Жизнь: {live_walls} шт"));
        fonts.draw_text(w_cnt, w_cx, sw_y + 46.0, 9.5, LIGHTGRAY);

        // 8. ПАНЕЛЬ ГРЕЙДОВ МОБОВ ДИРЕКТОРА [Z, X, C] И ПЕРЕКЛЮЧЕНИЯ СТРАНИЦ [ОРДА / ЛЕГИОН]
        let is_shift = cache.max_batch_held.unwrap_or_else(|| is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift));
        #[cfg(feature = "qa-panel")]
        let is_shift = input.map_or(is_shift, |q| q.shift);
        let card_w = 78.0;
        let card_gap = 5.0;
        let total_cards_w = 8.0 * card_w + 7.0 * card_gap; // 659.0px
        let cards_start_x = (screen_w - total_cards_w) / 2.0;

        let page_tab_w = 68.0;
        let g_gap = 5.0;
        let g_btn_w = (total_cards_w - 3.0 * page_tab_w - 5.0 * g_gap) / 3.0; // 143.0px
        let g_btn_h = 40.0;
        let card_h = 146.0;
        let cards_y = screen_h - card_h - 14.0;
        let g_y = cards_y - g_btn_h - 6.0;

        let grades = [
            (cache.keys.grades[0].as_str(), director.grade_fury, 100.0 * (director.grade_fury as f32 + 1.0), "+12% урон, +6% скор."),
            (cache.keys.grades[1].as_str(), director.grade_carapace, 120.0 * (director.grade_carapace as f32 + 1.0), "+2.5 брони, +5% рез."),
            (cache.keys.grades[2].as_str(), director.grade_pestilence, 150.0 * (director.grade_pestilence as f32 + 1.0), "Яд атак + Аура алтарей"),
        ];

        for (i, (name, lvl, cost, desc)) in grades.iter().enumerate() {
            let gx = cards_start_x + (i as f32) * (g_btn_w + g_gap);
            let g_hover = mx >= gx && mx <= gx + g_btn_w && my >= g_y && my <= g_y + g_btn_h;
            if g_hover {
                interaction.is_mouse_over_ui = true;
            }

            let is_max = *lvl >= crate::ecs::world::MAX_DIRECTOR_GRADE;
            let can_buy = !is_max && director.points >= *cost;
            let bg = if can_buy {
                if g_hover { Color::new(0.28, 0.20, 0.42, 0.98) } else { Color::new(0.20, 0.15, 0.30, 0.95) }
            } else {
                Color::new(0.10, 0.10, 0.15, 0.90)
            };
            let border = if can_buy { if g_hover { GOLD } else { PURPLE } } else { GRAY };

            draw_rectangle(gx, g_y, g_btn_w, g_btn_h, bg);
            draw_rectangle_lines(gx, g_y, g_btn_w, g_btn_h, 1.5, border);

            let price = if is_max {
                cache.grades[i].get(*lvl, format_args!("Ур. {lvl} · МАКС"))
            } else {
                cache.grades[i].get(*lvl, format_args!("Ур. {lvl} · {cost:.0} душ"))
            };
            fonts.draw_heading(name, gx + 6.0, g_y + 12.0, 10.5, if can_buy { GOLD } else { LIGHTGRAY });
            fonts.draw_text(price, gx + 6.0, g_y + 24.0, 10.0, WHITE);
            fonts.draw_text(desc, gx + 6.0, g_y + 36.0, 9.5, SKYBLUE);

            #[cfg(feature = "qa-panel")]
            if let Some(q) = cache.qa.as_mut() && q.left && g_hover && !can_buy {
                q.denied = Some(if is_max { "Достигнут максимум" } else { "Не хватает душ на улучшение" });
            }
            if is_mouse_button_pressed(MouseButton::Left) && g_hover && can_buy {
                if is_shift {
                    interaction.upgrade_grade_max = Some(i as u8);
                } else {
                    interaction.upgrade_grade = Some(i as u8);
                }
            }
        }

        // Переключатели Страниц Мобов: [1: ОРДА], [2: ЛЕГИОН], [3: ГЕРОИ]
        let page_tab_h = g_btn_h;
        let p1_x = cards_start_x + 3.0 * (g_btn_w + g_gap);
        let p2_x = p1_x + page_tab_w + g_gap;
        let p3_x = p2_x + page_tab_w + g_gap;

        let p1_hover = mx >= p1_x && mx <= p1_x + page_tab_w && my >= g_y && my <= g_y + page_tab_h;
        let p2_hover = mx >= p2_x && mx <= p2_x + page_tab_w && my >= g_y && my <= g_y + page_tab_h;
        let p3_hover = mx >= p3_x && mx <= p3_x + page_tab_w && my >= g_y && my <= g_y + page_tab_h;
        if p1_hover || p2_hover || p3_hover {
            interaction.is_mouse_over_ui = true;
        }

        let p1_active = director.mob_page == 0;
        let p2_active = director.mob_page == 1;
        let p3_active = director.mob_page == 2;

        // Кнопка Страница 1
        draw_rectangle(p1_x, g_y, page_tab_w, page_tab_h, if p1_active { Color::new(0.24, 0.18, 0.38, 0.98) } else { Color::new(0.10, 0.10, 0.14, 0.90) });
        draw_rectangle_lines(p1_x, g_y, page_tab_w, page_tab_h, if p1_active { 2.0 } else { 1.0 }, if p1_active { GOLD } else { GRAY });
        fonts.draw_heading(&cache.keys.pages[0], p1_x + 7.0, g_y + 13.0, 10.5, if p1_active { GOLD } else { LIGHTGRAY });
        fonts.draw_text("Тиры 1-8", p1_x + 7.0, g_y + 25.0, 9.0, if p1_active { WHITE } else { GRAY });
        if is_mouse_button_pressed(MouseButton::Left) && p1_hover {
            interaction.set_mob_page = Some(0);
        }

        // Кнопка Страница 2
        draw_rectangle(p2_x, g_y, page_tab_w, page_tab_h, if p2_active { Color::new(0.38, 0.14, 0.22, 0.98) } else { Color::new(0.10, 0.10, 0.14, 0.90) });
        draw_rectangle_lines(p2_x, g_y, page_tab_w, page_tab_h, if p2_active { 2.0 } else { 1.0 }, if p2_active { GOLD } else { GRAY });
        fonts.draw_heading(&cache.keys.pages[1], p2_x + 5.0, g_y + 13.0, 10.5, if p2_active { GOLD } else { LIGHTGRAY });
        fonts.draw_text("Тиры 9-16", p2_x + 5.0, g_y + 25.0, 9.0, if p2_active { WHITE } else { GRAY });
        if is_mouse_button_pressed(MouseButton::Left) && p2_hover {
            interaction.set_mob_page = Some(1);
        }

        // Кнопка Страница 3: ГЕРОИ
        draw_rectangle(p3_x, g_y, page_tab_w, page_tab_h, if p3_active { Color::new(0.48, 0.12, 0.18, 0.98) } else { Color::new(0.10, 0.10, 0.14, 0.90) });
        draw_rectangle_lines(p3_x, g_y, page_tab_w, page_tab_h, if p3_active { 2.0 } else { 1.0 }, if p3_active { GOLD } else { GRAY });
        fonts.draw_heading(&cache.keys.pages[2], p3_x + 5.0, g_y + 13.0, 10.5, if p3_active { GOLD } else { LIGHTGRAY });
        fonts.draw_text("Титаны", p3_x + 5.0, g_y + 25.0, 9.0, if p3_active { WHITE } else { GRAY });
        if is_mouse_button_pressed(MouseButton::Left) && p3_hover {
            interaction.set_mob_page = Some(2);
        }

        // 9. КАРТОЧКИ ПРИЗЫВА МОБОВ (Центральный блок: идеальные отступы от краев, ЛКМ = призыв, кнопка [i] = досье, Shift = на все души)
        let any_obelisk_active = active_obelisk.is_some();
        let hero_alive = director.mob_page == 2 && world.mobs.any_live_hero();
        let on_hero_cd = director.hero_cooldown > 0.0;

        // The full hand owns presses, including gutters and empty slots.
        if Rect::new(cards_start_x, cards_y, total_cards_w, card_h).contains(vec2(mx, my)) {
            interaction.is_mouse_over_ui = true;
        }
        let cards = page_cards(director.mob_page);
        for i in 0..SUMMON_KEYS.len() {
            let cx = cards_start_x + (i as f32) * (card_w + card_gap);
            let cy = cards_y;

            let Some(card) = cards.get(i) else {
                // Пустой слот для будущих героев
                draw_rectangle(cx, cy, card_w, card_h, Color::new(0.05, 0.05, 0.07, 0.70));
                draw_rectangle_lines(cx, cy, card_w, card_h, 1.0, Color::new(0.20, 0.20, 0.25, 0.40));
                let soon = "СКОРО";
                let sw = fonts.measure_text(soon, 10.0).width;
                fonts.draw_text(soon, cx + (card_w - sw) / 2.0, cy + card_h / 2.0, 10.0, DARKGRAY);
                continue;
            };

            let config = &card.config;
            let tier = config.tier;
            let is_unlocked = director.total_points_spent >= config.unlock_spent_threshold;
            let can_afford = director.points >= config.cost;

            let card_hover = mx >= cx && mx <= cx + card_w && my >= cy && my <= cy + card_h;
            if card_hover {
                interaction.is_mouse_over_ui = true;
            }

            // Кнопка [i] инфо в верхнем правом углу карточки
            let info_btn_w = 15.0;
            let info_btn_h = 15.0;
            let info_btn_x = cx + card_w - info_btn_w - 3.0;
            let info_btn_y = cy + 3.0;
            let is_info_hover = mx >= info_btn_x && mx <= info_btn_x + info_btn_w && my >= info_btn_y && my <= info_btn_y + info_btn_h;

            let bg_color = if !is_unlocked {
                Color::from_rgba(21, 24, 45, 248)
            } else if can_afford {
                if card_hover && !is_info_hover { Color::from_rgba(30, 91, 90, 252) } else { Color::from_rgba(20, 63, 64, 248) }
            } else {
                Color::new(0.18, 0.11, 0.13, 0.95)
            };

            let border_color = if !is_unlocked {
                Color::from_rgba(103, 84, 99, 222)
            } else if card_hover && !is_info_hover {
                GOLD
            } else if can_afford {
                Color::from_hex(0x59e3bf)
            } else {
                Color::new(0.8, 0.3, 0.3, 0.9)
            };

            // Фон карты
            draw_rectangle(cx, cy, card_w, card_h, bg_color);
            draw_rectangle_lines(cx, cy, card_w, card_h, if card_hover && !is_info_hover { 2.2 } else { 1.2 }, border_color);

            // Верхняя плашка: Горячая клавиша [Q..F] слева
            fonts.draw_heading(&cache.keys.summon[i], cx + 4.0, cy + 13.0, 10.5, if is_unlocked { GOLD } else { GRAY });

            // Кнопка [i] справа вверху (только для открытых мобов)
            if is_unlocked {
                draw_rectangle(info_btn_x, info_btn_y, info_btn_w, info_btn_h, if is_info_hover { Color::new(0.35, 0.15, 0.45, 0.95) } else { Color::new(0.12, 0.12, 0.18, 0.85) });
                draw_rectangle_lines(info_btn_x, info_btn_y, info_btn_w, info_btn_h, 1.0, if is_info_hover { GOLD } else { GRAY });
                fonts.draw_heading("i", info_btn_x + 5.0, info_btn_y + 11.0, 10.5, if is_info_hover { GOLD } else { LIGHTGRAY });
            }

            // Иконка / Спрайт моба
            if let Some(mob_tex) = textures.get_mob_texture(tier, 0) {
                let p_size = 28.0;
                let (pw, ph) = if tier == 2 || tier == 10 { (p_size * 1.3, p_size * 0.65) } else { (p_size, p_size) };
                let px = cx + (card_w - pw) / 2.0;
                let py = cy + 15.0 + (p_size - ph) / 2.0;
                draw_texture_ex(
                    mob_tex,
                    px,
                    py,
                    if is_unlocked { WHITE } else { Color::new(0.78, 0.75, 0.83, 0.83) },
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(pw, ph)),
                        ..Default::default()
                    },
                );
            }

            // Имя моба
            let short_name = match tier {
                1 => "Скелеты",
                2 => "Гончие",
                3 => "Культисты",
                4 => "Големы",
                5 => "Камикадзе",
                6 => "Демоны",
                7 => "Элементали",
                8 => "Жнецы",
                9 => "Фаланга",
                10 => "Ад.Гончие",
                11 => "Архикультист",
                12 => "Колоссы",
                13 => "Мучители",
                14 => "Ловчие",
                15 => "Архонты",
                16 => "Аватар",
                17 => "Пустота",
                18 => "Инферно",
                _ => "Герой",
            };
            let nw = fonts.measure_heading(short_name, 10.0).width;
            fonts.draw_heading(short_name, cx + (card_w - nw) / 2.0, cy + 49.0, 10.0, if is_unlocked { WHITE } else { Color::from_hex(0xbbb3c5) });

            let altar_cooldown = director.altar_cooldown_for_tier(tier);
            let altar_cost = card.altar_cost;
            let altar_affordable = director.points >= altar_cost;
            let altar_can_build = is_unlocked && altar_affordable && altar_cooldown <= 0.0;
            let altar_button = Rect::new(cx + 3.0, cy + 93.0, card_w - 6.0, 49.0);
            let altar_button_hover = mx >= altar_button.x
                && mx <= altar_button.x + altar_button.w
                && my >= altar_button.y
                && my <= altar_button.y + altar_button.h;

            if !is_unlocked {
                // ЕДИНЫЙ БОЛЬШОЙ ЗАМОК НА ВСЮ КАРТОЧКУ (объединяет моба и алтарь, без дублирования)
                let lock_panel = Rect::new(cx + 3.0, cy + 54.0, card_w - 6.0, card_h - 58.0);
                draw_rectangle(lock_panel.x, lock_panel.y, lock_panel.w, lock_panel.h, Color::from_rgba(11, 12, 27, 226));
                draw_rectangle_lines(lock_panel.x, lock_panel.y, lock_panel.w, lock_panel.h, 1.0, Color::new(0.38, 0.20, 0.22, 0.70));

                // Крупный навесной замок по центру
                draw_pixel_lock_large(lock_panel.x + lock_panel.w / 2.0, lock_panel.y + 22.0, Color::from_hex(0xdc6b69));

                // Требуемое число душ
                let nw = fonts.measure_heading(&card.unlock_label, 11.0).width;
                fonts.draw_heading(&card.unlock_label, lock_panel.x + (lock_panel.w - nw) / 2.0, lock_panel.y + 46.0, 11.0, Color::from_hex(0xff9084));

                if tier > crate::content::structures::MAX_ALTAR_TIER {
                    continue;
                }
                // Аккуратный затемненный бейдж хоткея алтаря внизу
                let pill_w = 46.0;
                let pill_h = 14.0;
                let pill_x = lock_panel.x + (lock_panel.w - pill_w) / 2.0;
                let pill_y = lock_panel.y + 60.0;
                draw_rectangle(pill_x, pill_y, pill_w, pill_h, Color::new(0.08, 0.08, 0.10, 0.85));
                draw_rectangle_lines(pill_x, pill_y, pill_w, pill_h, 1.0, Color::new(0.78, 0.75, 0.83, 0.83));
                if let Some(ref alt_tex) = textures.altar {
                    draw_texture_ex(
                        alt_tex,
                        pill_x + 3.0,
                        pill_y + 1.5,
                        Color::new(0.4, 0.4, 0.45, 0.7),
                        DrawTextureParams {
                            dest_size: Some(Vec2::splat(11.0)),
                            ..Default::default()
                        },
                    );
                }
                let hk_badge = cache.keys.altars[i].as_str();
                let hk_w = fonts.measure_text(hk_badge, 8.5).width;
                fonts.draw_text(hk_badge, pill_x + 16.0 + (pill_w - 18.0 - hk_w) / 2.0, pill_y + 10.5, 8.5, GRAY);
            } else {
                // ОТКРЫТЫЙ ТИР: Стоимость призыва моба, роль, подсказка и кнопка алтаря
                let cost_val = &card.cost_label;
                let cost_num_w = fonts.measure_heading(cost_val, 10.5).width;
                let icon_s = 11.0;
                let total_cost_w = cost_num_w + icon_s + 2.0;
                let start_cost_x = cx + (card_w - total_cost_w) / 2.0;
                let cost_col = if can_afford { GOLD } else { Color::new(1.0, 0.4, 0.4, 1.0) };

                if let Some(sm_tex) = textures.soul_ethereal_sm.as_ref() {
                    draw_texture_ex(
                        sm_tex,
                        start_cost_x,
                        cy + 54.0,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(icon_s, icon_s)),
                            ..Default::default()
                        },
                    );
                }
                fonts.draw_heading(cost_val, start_cost_x + icon_s + 2.0, cy + 63.5, 10.5, cost_col);

                // Роль
                let role_str = match tier {
                    1 => "x8 бойцов",
                    2 => "x5 скор.",
                    3 => "Дальники",
                    4 => "Танк 380",
                    5 => "Взрыв 220",
                    6 => "Телепорт",
                    7 => "Магия огня",
                    8 => "Титан коса",
                    9 => "x8 щитов",
                    10 => "x5 ад.псов",
                    11 => "Снайперы",
                    12 => "Танк 1450",
                    13 => "Взрыв 550",
                    14 => "Ловчие фазы",
                    15 => "Архонты огня",
                    16 => "Колосс 8500",
                    17 => "Герой 14K HP",
                    18 => "Герой 18K HP",
                    _ => "Герой",
                };
                let rw = fonts.measure_text(role_str, 9.0).width;
                fonts.draw_text(role_str, cx + (card_w - rw) / 2.0, cy + 74.5, 9.0, SKYBLUE);

                // Строка призыва
                if is_shift {
                    let call_hint = "ВСЕ [Shift]";
                    let ch_w = fonts.measure_text(call_hint, 8.5).width;
                    let spark_x = cx + (card_w - ch_w) / 2.0 - 6.0;
                    draw_pixel_lightning(spark_x, cy + 77.0, YELLOW);
                    fonts.draw_text(call_hint, spark_x + 8.0, cy + 85.5, 8.5, if card_hover { YELLOW } else { GOLD });
                } else {
                    let call_hint = "Призыв";
                    let ch_w = fonts.measure_text(call_hint, 8.5).width;
                    fonts.draw_text(call_hint, cx + (card_w - ch_w) / 2.0, cy + 85.5, 8.5, if card_hover { YELLOW } else { LIGHTGRAY });
                }

                if tier >= 17 {
                    let hero_bar = Rect::new(cx + 3.0, cy + 93.0, card_w - 6.0, 49.0);
                    let (h_bg, h_border, h_txt, h_col) = if on_hero_cd {
                        let label = cache.hero_cooldown.get(rounded_key(director.hero_cooldown, 1.0),
                            format_args!("КД: {:.0}с", director.hero_cooldown));
                        (Color::new(0.20, 0.12, 0.05, 0.95), ORANGE, label, GOLD)
                    } else if any_obelisk_active {
                        (Color::new(0.25, 0.05, 0.08, 0.95), RED, "ОБЕЛИСК!", Color::new(1.0, 0.4, 0.4, 1.0))
                    } else if hero_alive {
                        (Color::new(0.20, 0.08, 0.18, 0.95), PURPLE, "В БОЮ!", Color::new(0.9, 0.5, 1.0, 1.0))
                    } else if can_afford {
                        (Color::new(0.12, 0.32, 0.18, 0.95), GREEN, "ГОТОВ", WHITE)
                    } else {
                        (Color::new(0.12, 0.12, 0.16, 0.90), GRAY, "МАЛО ДУШ", LIGHTGRAY)
                    };
                    draw_rectangle(hero_bar.x, hero_bar.y, hero_bar.w, hero_bar.h, h_bg);
                    draw_rectangle_lines(hero_bar.x, hero_bar.y, hero_bar.w, hero_bar.h, 1.2, h_border);
                    let htw = fonts.measure_heading(h_txt, 10.0).width;
                    fonts.draw_heading(h_txt, hero_bar.x + (hero_bar.w - htw) / 2.0, hero_bar.y + 28.0, 10.0, h_col);
                } else {
                    // Кнопка алтаря
                    let hotkey_badge = cache.keys.altars[i].as_str();
                    if altar_button_hover {
                        interaction.is_mouse_over_ui = true;
                        hovered_tooltip = Some(HoverTooltip::AltarButton {
                            tier,
                            hotkey: hotkey_badge,
                            bx: altar_button.x,
                            by: altar_button.y,
                        });
                        if is_mouse_button_pressed(MouseButton::Left) && altar_can_build {
                            interaction.start_altar_placement = true;
                            interaction.altar_tier = Some(tier);
                        }
                    }

                    let pulse = (macroquad::time::get_time() * 4.5).sin() as f32 * 0.5 + 0.5;

                    if altar_can_build {
                        // Неоновый ореол готовности
                        draw_rectangle(
                            altar_button.x - 1.0,
                            altar_button.y - 1.0,
                            altar_button.w + 2.0,
                            altar_button.h + 2.0,
                            Color::new(0.95, 0.25, 0.45, 0.20 + 0.25 * pulse),
                        );
                        draw_rectangle(
                            altar_button.x,
                            altar_button.y,
                            altar_button.w,
                            altar_button.h,
                            Color::new(0.24 + 0.12 * pulse, 0.05, 0.14 + 0.08 * pulse, 0.98),
                        );
                        let border_col = if altar_button_hover { GOLD } else { Color::new(1.0, 0.40 + 0.40 * pulse, 0.50, 1.0) };
                        draw_rectangle_lines(altar_button.x, altar_button.y, altar_button.w, altar_button.h, if altar_button_hover { 2.0 } else { 1.5 }, border_col);
                    } else if altar_cooldown > 0.0 {
                        draw_rectangle(altar_button.x, altar_button.y, altar_button.w, altar_button.h, Color::new(0.08, 0.05, 0.06, 0.96));
                        draw_rectangle_lines(altar_button.x, altar_button.y, altar_button.w, altar_button.h, 1.0, Color::new(0.65, 0.25, 0.20, 0.85));
                    } else {
                        draw_rectangle(altar_button.x, altar_button.y, altar_button.w, altar_button.h, Color::new(0.08, 0.07, 0.10, 0.95));
                        draw_rectangle_lines(altar_button.x, altar_button.y, altar_button.w, altar_button.h, 1.0, Color::new(0.40, 0.32, 0.40, 0.75));
                    }

                    // Строка 1: Иконка Алтаря + бейдж Ctrl+Q..F (без слова "АЛТАРЬ"!)
                    let row1_y = altar_button.y + 3.0;
                    if let Some(ref alt_tex) = textures.altar {
                        let icon_col = if altar_can_build {
                            Color::new(1.0, 0.85 + 0.15 * pulse, 0.85 + 0.15 * pulse, 1.0)
                        } else {
                            Color::new(0.8, 0.45, 0.45, 0.85)
                        };
                        draw_texture_ex(
                            alt_tex,
                            altar_button.x + 3.0,
                            row1_y,
                            icon_col,
                            DrawTextureParams {
                                dest_size: Some(Vec2::splat(14.0)),
                                ..Default::default()
                            },
                        );
                    }
                    let pill_x = altar_button.x + 19.0;
                    let pill_y = row1_y;
                    let pill_w = altar_button.w - 22.0;
                    let pill_h = 14.0;
                    let pill_bg = if altar_can_build {
                        Color::new(0.12, 0.06, 0.15, 0.95)
                    } else {
                        Color::new(0.08, 0.08, 0.10, 0.90)
                    };
                    let pill_border = if altar_can_build {
                        if altar_button_hover { GOLD } else { Color::new(0.85, 0.65, 0.2, 0.85) }
                    } else {
                        Color::new(0.35, 0.35, 0.40, 0.60)
                    };
                    draw_rectangle(pill_x, pill_y, pill_w, pill_h, pill_bg);
                    draw_rectangle_lines(pill_x, pill_y, pill_w, pill_h, 1.0, pill_border);
                    let hk_w = fonts.measure_heading(hotkey_badge, 9.0).width;
                    let hk_col = if altar_can_build { GOLD } else { LIGHTGRAY };
                    fonts.draw_heading(hotkey_badge, pill_x + (pill_w - hk_w) / 2.0, pill_y + 10.5, 9.0, hk_col);

                    // Строка 2: Отдельная строка статуса / таймера / стоимости
                    if altar_can_build {
                        let cost_str = &card.altar_cost_label;
                        let c_w = fonts.measure_heading(cost_str, 10.0).width;
                        let s_icon_s = 10.0;
                        let g_w = fonts.measure_heading("ГОТОВ", 9.0).width;
                        let total_r2 = s_icon_s + 2.0 + c_w + 4.0 + g_w;
                        let r2_x = altar_button.x + (altar_button.w - total_r2) / 2.0;

                        if let Some(sm_tex) = textures.soul_ethereal_sm.as_ref() {
                            draw_texture_ex(
                                sm_tex,
                                r2_x,
                                altar_button.y + 21.0,
                                WHITE,
                                DrawTextureParams {
                                    dest_size: Some(Vec2::new(s_icon_s, s_icon_s)),
                                    ..Default::default()
                                },
                            );
                        }
                        fonts.draw_heading(cost_str, r2_x + s_icon_s + 2.0, altar_button.y + 30.0, 10.0, GOLD);
                        fonts.draw_heading("ГОТОВ", r2_x + s_icon_s + 2.0 + c_w + 4.0, altar_button.y + 30.0, 9.0, GREEN);

                        let hint_str = "[ЛКМ] Спавн";
                        let hw = fonts.measure_text(hint_str, 8.0).width;
                        fonts.draw_text(hint_str, altar_button.x + (altar_button.w - hw) / 2.0, altar_button.y + 42.0, 8.0, if altar_button_hover { YELLOW } else { SKYBLUE });
                    } else if altar_cooldown > 0.0 {
                        let cd_str = cache.altar_cooldowns[i].get(rounded_key(altar_cooldown, 10.0),
                            format_args!("Откат: {altar_cooldown:.1}с"));
                        let cdw = fonts.measure_heading(cd_str, 9.5).width;
                        fonts.draw_heading(cd_str, altar_button.x + (altar_button.w - cdw) / 2.0, altar_button.y + 30.0, 9.5, Color::new(1.0, 0.45, 0.35, 1.0));

                        // Полоса прогресса отката
                        let max_cd = crate::content::structures::altar_cooldown(tier);
                        let prog = (1.0 - altar_cooldown / max_cd).clamp(0.0, 1.0);
                        let bar_x = altar_button.x + 4.0;
                        let bar_y = altar_button.y + 37.0;
                        let bar_w = altar_button.w - 8.0;
                        let bar_h = 4.0;
                        draw_rectangle(bar_x, bar_y, bar_w, bar_h, Color::new(0.20, 0.08, 0.08, 0.95));
                        draw_rectangle(bar_x, bar_y, bar_w * prog, bar_h, Color::new(0.95, 0.35, 0.30, 0.95));
                        draw_rectangle_lines(bar_x, bar_y, bar_w, bar_h, 1.0, Color::new(0.50, 0.20, 0.20, 0.80));
                    } else {
                        // Не хватает душ: только число стоимости красным цветом с иконкой душ (без текста "не хватает душ"!)
                        let cost_str = &card.altar_cost_label;
                        let c_w = fonts.measure_heading(cost_str, 10.5).width;
                        let s_icon_s = 10.0;
                        let total_r2 = s_icon_s + 2.0 + c_w;
                        let r2_x = altar_button.x + (altar_button.w - total_r2) / 2.0;

                        if let Some(sm_tex) = textures.soul_ethereal_sm.as_ref() {
                            draw_texture_ex(
                                sm_tex,
                                r2_x,
                                altar_button.y + 26.0,
                                WHITE,
                                DrawTextureParams {
                                    dest_size: Some(Vec2::new(s_icon_s, s_icon_s)),
                                    ..Default::default()
                                },
                            );
                        }
                        fonts.draw_heading(cost_str, r2_x + s_icon_s + 2.0, altar_button.y + 35.0, 10.5, Color::new(1.0, 0.4, 0.4, 1.0));
                    }
                }
            }

            #[cfg(feature = "qa-panel")]
            if let Some(q) = cache.qa.as_mut() && card_hover && (q.left || q.right) {
                q.denied = if !is_unlocked {
                    Some("Карта закрыта: нужен больший расход душ")
                } else if is_info_hover {
                    None
                } else if tier < 17 && altar_button_hover {
                    if !q.left { None }
                    else if altar_cooldown > 0. { Some("Алтарь на откате") }
                    else if !altar_affordable { Some("Не хватает душ на алтарь") }
                    else { None }
                } else if !can_afford { Some("Не хватает душ на отряд") }
                else if tier < 17 { None }
                else if on_hero_cd { Some("Герой на откате") }
                else if any_obelisk_active { Some("Активен обелиск") }
                else if hero_alive { Some("Герой уже в бою") }
                else { None };
            }
            // Клик по карте:
            // 1. Клик по кнопке [i] -> открывает подробное Досье
            if is_mouse_button_pressed(MouseButton::Left) && is_info_hover && is_unlocked {
                interaction.open_dossier_tier = Some(tier);
            }
            // 2. Клик ЛКМ по самой карте -> ПРИЗЫВАЕТ МОБА!
            else if (is_mouse_button_pressed(MouseButton::Left) || is_mouse_button_pressed(MouseButton::Right))
                && card_hover && !is_info_hover && (tier >= 17 || !altar_button_hover) && is_unlocked && can_afford
            {
                if tier >= 17 {
                    let hero_can_spawn = !any_obelisk_active && !hero_alive && !on_hero_cd;
                    if hero_can_spawn {
                        interaction.direct_summon_tier = Some(tier);
                    }
                } else if is_shift {
                    interaction.direct_summon_max_tier = Some(tier);
                } else {
                    interaction.direct_summon_tier = Some(tier);
                }
            }
        }
    }

    #[cfg(feature = "qa-panel")]
    if let Some(q) = input {
        // Decorative regions and the empty hero slots are HUD, never the arena.
        interaction.is_mouse_over_ui |= q.blocked
            || Rect::new(bar_x, bar_y, bar_w, field_y + field_h - bar_y).contains(q.mouse)
            || Rect::new(timer_box_x, timer_box_y, timer_box_w, sound_btn_y + sound_btn_h - timer_box_y).contains(q.mouse)
            || Rect::new((screen_w - 659.) * 0.5, screen_h - 206., 659., 192.).contains(q.mouse)
            || Rect::new(18., 12., 172., 70.).contains(q.mouse);
    }
    // 11. Проверка наведения курсора на сущности игрового мира (Босс, Алтари, Мобы)
    if hovered_tooltip.is_none() && !interaction.is_mouse_over_ui {
        let (physical_mx, physical_my) = mouse_position();
        let world_mx = (physical_mx - screen_width() / 2.0) / cam_zoom + cam_pos.x;
        let world_my = (physical_my - screen_height() / 2.0) / cam_zoom + cam_pos.y;
        let world_mpos = Vec2::new(world_mx, world_my);
        #[cfg(feature = "qa-panel")]
        let world_mpos = input.map_or(world_mpos, |q| {
            (q.mouse - viewport.size * 0.5) * viewport.scale / cam_zoom + cam_pos
        });

        viewport.tooltip(|size, factor| {
            cache.world_hover.draw(frame, world_mpos, vec2(mx, my) * factor, size, fonts);
        });
    }

    // 12. Отрисовка активной карточки-подсказки поверх всех элементов
    if let Some(tooltip) = hovered_tooltip {
        viewport.tooltip(|size, factor| match tooltip {
            HoverTooltip::Weapon(w, slot_x, slot_y) => {
                draw_weapon_tooltip(w, slot_x * factor, slot_y * factor, size, fonts, &mut cache.panels);
            }
            HoverTooltip::Passive(p, slot_x, slot_y) => {
                draw_passive_tooltip(p, slot_x * factor, slot_y * factor, size, fonts, &mut cache.panels);
            }
            HoverTooltip::WallWidget(ww_x, ww_y) => {
                draw_wall_widget_tooltip(ww_x * factor, ww_y * factor, size, fonts);
            }
            HoverTooltip::SoulsPlaque(px, py) => {
                if let Some(director) = world.directors.first() {
                    draw_souls_plaque_tooltip(px * factor, py * factor, size.x, fonts, world, director, &mut cache.panels);
                }
            }
            HoverTooltip::AltarButton { tier, hotkey, bx, by } => {
                if let Some(director) = world.directors.first() {
                    draw_altar_button_tooltip(tier, hotkey, bx * factor, by * factor, size.x, fonts, director);
                }
            }
        });
    }

    interaction
}
