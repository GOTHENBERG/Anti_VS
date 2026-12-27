use macroquad::prelude::*;
use crate::ecs::mobs::VisibleMobRef;
use crate::ecs::components::inventory::WeaponType;
use crate::ecs::world::{MatchView, MoveClickEffect};
use crate::window_presentation::{RenderFrame};
use crate::render::font::GameFonts;
use crate::render::mob_hits::feedback::{Accents, Meter, MeterId};
use crate::render::mob_culling::{HERO_LABEL_SIZE, ViewBounds, hero_enrage_label};
#[cfg(feature = "allocation-profile")]
use crate::render::mob_culling::{MobCullProfile, MobCullingMetrics};
use crate::render::sprites::{
    draw_blood_altar, draw_environment, draw_mob_details, draw_mob_sprite, draw_obelisk,
    draw_projectile_sprite, draw_wall, WalkCycles,
};
use crate::render::textures::GameTextures;

mod stage;
use crate::render::sprites::paladin::Players;

const ALTAR_TIER_LABELS: [&str; 16] = [
    "T1", "T2", "T3", "T4", "T5", "T6", "T7", "T8", "T9", "T10", "T11", "T12", "T13", "T14", "T15", "T16",
];

pub fn render_world(frame: &RenderFrame<'_>, fonts: &GameFonts, textures: &GameTextures, cam_pos: Vec2, cam_zoom: f32) {
    render_world_with_walks(frame, fonts, textures, cam_pos, cam_zoom, None);
}

pub(crate) fn render_world_with_walks(
    frame: &RenderFrame<'_>,
    fonts: &GameFonts,
    textures: &GameTextures,
    cam_pos: Vec2,
    cam_zoom: f32,
    walks: Option<&WalkCycles>,
) {
    let world = &frame.state;
    render_world_inner(frame, fonts, textures, cam_pos, cam_zoom, walks, |view, queue| {
        let visible = world.mobs.positions().iter().zip(world.mobs.radii()).enumerate()
            .filter(|&(_, (&pos, &radius))| view.submits(pos, radius))
            .map(|(slot, _)| stage::Entry::mob(slot, world.mobs.row(slot)));
        queue.extend(visible);
    });
}

#[cfg(feature = "allocation-profile")]
pub(crate) fn render_world_profiled(
    frame: &RenderFrame<'_>,
    fonts: &GameFonts,
    textures: &GameTextures,
    cam_pos: Vec2,
    cam_zoom: f32,
    culling: &mut MobCullProfile<'_>,
) -> MobCullingMetrics {
    let world = &frame.state;
    render_world_inner(frame, fonts, textures, cam_pos, cam_zoom, None, |view, queue| {
        let metrics = culling.select(world, view);
        let visible = culling.selected().iter().map(|&index| stage::Entry::mob(index, world.mobs.row(index)));
        queue.extend(visible);
        metrics
    })
}

// Slots are frame-local and are immediately resolved against the same immutable view.
fn visible_layer_slots(
    view: ViewBounds,
    bounds: impl Iterator<Item = (Vec2, f32)>,
) -> impl Iterator<Item = usize> {
    bounds.enumerate().filter_map(move |(slot, (pos, radius))| {
        view.overlaps_radius(pos, radius).then_some(slot)
    })
}

fn visible_pool_slots<'a>(world: &MatchView<'a>, view: ViewBounds) -> impl Iterator<Item = usize> + use<'a> {
    let pools = world.acid_pools;
    visible_layer_slots(view, pools.pos.iter().copied().zip(pools.radius.iter().copied()))
}

fn visible_gem_slots<'a>(world: &MatchView<'a>, view: ViewBounds) -> impl Iterator<Item = usize> + use<'a> {
    visible_layer_slots(view, world.gems.pos.iter().map(|&pos| (pos, 35.0)))
}

fn visible_projectile_slots<'a>(world: &MatchView<'a>, view: ViewBounds) -> impl Iterator<Item = usize> + use<'a> {
    let shots = world.projectiles;
    visible_layer_slots(view, shots.pos.iter().copied().zip(shots.radius.iter().map(|r| r + 15.0)))
}

fn render_world_inner<R>(
    frame: &RenderFrame<'_>,
    fonts: &GameFonts,
    textures: &GameTextures,
    cam_pos: Vec2,
    cam_zoom: f32,
    walks: Option<&WalkCycles>,
    draw_mobs: impl FnOnce(ViewBounds, &mut Vec<stage::Entry>) -> R,
) -> R {
    let world = &frame.state;
    let now = get_time();
    let time = now as f32;
    let players = Players::new(world.bosses, frame.local_draw, walks, time, cam_pos, cam_zoom.max(0.15));
    // One serial covers the full world pass (structures, mobs and players).
    if let Some(store) = frame.mob_hits {
        store.borrow_mut().begin(now);
    }

    let zoom_clamped = cam_zoom.max(0.15);
    let view = ViewBounds::for_submission(cam_pos, cam_zoom, vec2(screen_width(), screen_height()));
    let in_view = |pos, radius| view.overlaps_radius(pos, radius);

    // 1. Отрисовка большой арены (сцена, паркет, софиты с фрустум-куллингом)
    draw_environment(
        crate::core::MAP_WIDTH,
        crate::core::MAP_HEIGHT,
        textures,
        view.min.x,
        view.max.x,
        view.min.y,
        view.max.y,
    );

    // 2. Кислотные лужи (Poison Pools) — мягкий полупрозрачный токсичный туман
    for slot in visible_pool_slots(world, view) {
        let pool = world.acid_pools.row(slot);
        let alpha = (pool.lifetime / 4.0).clamp(0.0, 1.0);
        let (color, border_color) = if pool.is_director_source {
            // Чумные споры Директора: ядовито-фиолетовая слизь (ранит босса)
            (
                Color::new(0.55, 0.10, 0.70, alpha * 0.22),
                Color::new(0.85, 0.25, 0.95, alpha * 0.60),
            )
        } else if pool.corrosive {
            // Разъедающая кислота босса: неоново-зеленая
            (
                Color::new(0.12, 0.75, 0.20, alpha * 0.24),
                Color::new(0.35, 0.95, 0.35, alpha * 0.65),
            )
        } else {
            (
                Color::new(0.20, 0.70, 0.15, alpha * 0.20),
                Color::new(0.40, 0.90, 0.25, alpha * 0.55),
            )
        };
        // Мягкое полупрозрачное основание лужи (не перекрывает обзор поля боя)
        draw_circle(pool.pos.x, pool.pos.y, pool.radius, color);
        draw_circle_lines(pool.pos.x, pool.pos.y, pool.radius, 1.5, border_color);

        // Внутренняя рябь / концентрическое кольцо испарения
        let ripple_r = pool.radius * 0.6 + (time * 3.5 + pool.pos.x * 0.1).sin() * 5.0;
        if ripple_r > 5.0 {
            draw_circle_lines(pool.pos.x, pool.pos.y, ripple_r, 1.0, Color::new(border_color.r, border_color.g, border_color.b, alpha * 0.35));
        }

        // Анимированные токсичные пузыри
        let b_angle = (time * 5.0 + pool.pos.x).sin() * 0.6 * pool.radius;
        let b_y = (time * 4.0 + pool.pos.y).cos() * 0.4 * pool.radius;
        draw_circle(pool.pos.x + b_angle, pool.pos.y + b_y, 3.0, border_color);
        draw_circle(pool.pos.x - b_angle * 0.7, pool.pos.y - b_y * 0.7, 2.0, border_color);
    }

    // 2.1 Инфернальные маркеры движения мыши (RTS Click Indicator) и очередь пути
    draw_move_click_effects(world.bosses.row(0), players[0].at, frame.effects.move_click_effects);

    // 3. Footprints, auras and shadows stay behind every standing object.
    stage::footprints(world, view, time);

    // 4. Кристаллы душ (Soul Gems & Magnet Orbs)
    for slot in visible_gem_slots(world, view) {
        let gem = world.gems.row(slot);
        if gem.is_magnet {
            if let Some(chest_tex) = textures.chest.as_ref() {
                let pulse = (time * 6.0).sin() * 2.5;
                let size = 26.0 + pulse;
                draw_texture_ex(
                    chest_tex,
                    gem.pos.x - size / 2.0,
                    gem.pos.y - size / 2.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(size, size)),
                        ..Default::default()
                    },
                );
            } else {
                let pulse = (time * 6.0).sin() * 2.5;
                draw_circle(gem.pos.x, gem.pos.y, 9.0 + pulse, GOLD);
                draw_circle_lines(gem.pos.x, gem.pos.y, 14.0 + pulse, 1.5, SKYBLUE);
                draw_circle(gem.pos.x, gem.pos.y, 4.0, WHITE);
            }
        } else if let Some(c_tex) = textures.soul_crystal.as_ref() {
            let (tint, scale, aura_color) = if gem.xp_value >= 1000.0 {
                (Color::new(1.0, 0.85, 0.2, 1.0), 2.2, Color::new(1.0, 0.75, 0.1, 0.6))
            } else if gem.xp_value >= 300.0 {
                (Color::new(1.0, 0.45, 0.2, 1.0), 1.8, Color::new(1.0, 0.35, 0.1, 0.5))
            } else if gem.xp_value >= 100.0 {
                (Color::new(0.85, 0.45, 1.0, 1.0), 1.5, Color::new(0.65, 0.25, 0.9, 0.4))
            } else if gem.xp_value >= 30.0 {
                (Color::new(0.4, 1.0, 0.5, 1.0), 1.25, Color::new(0.2, 0.8, 0.3, 0.35))
            } else {
                (Color::new(0.7, 0.9, 1.0, 1.0), 1.0, Color::new(0.2, 0.6, 1.0, 0.25))
            };
            let size = 18.0 * scale;
            let bob = (time * 4.0 + (gem.pos.x * 0.1)).sin() * 2.0;

            // Мягкое эфирное свечение под кристаллом души
            draw_ellipse(gem.pos.x, gem.pos.y + 6.0 * scale, 7.0 * scale, 3.2 * scale, 0.0, aura_color);

            // Если кристалл гигантский (>= 300 XP), рисуем сияющую пульсирующую корону/звезду вокруг него
            if gem.xp_value >= 300.0 {
                let pulse = (time * 6.0).sin() * 4.0;
                draw_circle_lines(gem.pos.x, gem.pos.y + bob, (size * 0.75) + pulse, 1.5, aura_color);
            }

            draw_texture_ex(
                c_tex,
                gem.pos.x - size / 2.0,
                gem.pos.y - size / 2.0 + bob,
                tint,
                DrawTextureParams {
                    dest_size: Some(Vec2::new(size, size)),
                    ..Default::default()
                },
            );
        } else {
            let size = if gem.xp_value > 50.0 { 5.5 } else { 4.0 };
            let (color, border) = if gem.xp_value > 100.0 {
                (GOLD, YELLOW)
            } else if gem.xp_value > 30.0 {
                (GREEN, LIME)
            } else {
                (SKYBLUE, Color::new(0.3, 0.9, 1.0, 1.0))
            };
            draw_circle(gem.pos.x, gem.pos.y, size, color);
            draw_circle_lines(gem.pos.x, gem.pos.y, size, 1.0, border);
        }
    }

    let culling_metrics = stage::QUEUE.with(|pool| {
        let mut queue = pool.borrow_mut();
        queue.clear();
        let metrics = draw_mobs(view, &mut queue);
        stage::paint(&mut queue, frame, fonts, textures, &players, view, time, zoom_clamped);
        metrics
    });

    // 6. Отрисовка снарядов (с обновленными эффектами для босса и мобов)
    for slot in visible_projectile_slots(world, view) {
        let proj = world.projectiles.row(slot);
        draw_projectile_sprite(proj, textures);
    }

    // 7. Луч Смерти (Death Ray)
    for (start, end, timer) in world.bosses.iter().filter_map(|boss| boss.death_ray_active) {
        let alpha = (timer / 0.35).clamp(0.0, 1.0);
        let ray_color = Color::new(0.4, 0.8, 1.0, alpha);
        let core_color = Color::new(1.0, 1.0, 1.0, alpha);

        draw_line(start.x, start.y, end.x, end.y, 22.0, ray_color);
        draw_line(start.x, start.y, end.x, end.y, 8.0, core_color);
    }

    // 7.1 Дуги цепных молний (TeslaCoil, StaticCore, UkuleleResonance, ChainLightning, StormGodWrath)
    for &(start, end, timer) in frame.effects.lightning_arcs {
        let alpha = (timer / crate::ecs::world::LIGHTNING_ARC_LIFETIME).clamp(0.0, 1.0);
        draw_line(start.x, start.y, end.x, end.y, 4.5, Color::new(0.3, 0.8, 1.0, alpha * 0.75));
        draw_line(start.x, start.y, end.x, end.y, 2.0, Color::new(1.0, 1.0, 1.0, alpha));
    }

    // 7.2 Чёрные дыры (Владыка Пустоты)
    draw_black_holes(world, time, fonts);

    // 7.3 Связующая Энергетическая цепь (Soul Link) между живыми боссами
    draw_soul_link(world, &players, time);

    // 8. Отрисовка Босса (Соло-героя)
    let bx = players[0].at.x;
    let by = players[0].at.y;

    // Аура медитации (если отдыхает и восстанавливается)
    if world.bosses.boss_still_time[0] >= 1.2 {
        let pulse = (time * 5.0).sin() * 6.0;
        draw_circle_lines(bx, by, 45.0 + pulse, 3.5, Color::new(0.2, 1.0, 0.4, 0.95));
        draw_circle_lines(bx, by, 65.0 + pulse * 1.5, 2.0, Color::new(0.3, 1.0, 0.5, 0.6));
        draw_circle(bx, by, 35.0, Color::new(0.1, 0.9, 0.3, 0.12));
    }

    // Аура Спорового Мицелия (Исцеляющие грибы и командная аура под ногами босса при остановке)
    let mush_lvl = world.bosses.boss_inventory[0].get_passive_level(crate::ecs::components::inventory::PassiveType::SporeMushroom);
    if world.bosses.boss_mushroom_still_time[0] >= 0.4 && mush_lvl > 0 {
        let aura_radius = 160.0 + (mush_lvl as f32) * 50.0;
        let pulse = (time * 4.0).sin() * 5.0;
        let ring_radius = aura_radius + pulse;

        // Биолюминесцентная грибная зона
        draw_circle(bx, by, ring_radius, Color::new(0.08, 0.85, 0.45, 0.16));
        draw_circle_lines(bx, by, ring_radius, 2.0, Color::new(0.2, 1.0, 0.6, 0.80));

        // 12 светящихся биолюминесцентных спор и грибочков по периметру мицелия
        let shroom_count = 12;
        for i in 0..shroom_count {
            let angle = (i as f32) * std::f32::consts::PI * 2.0 / (shroom_count as f32) + 0.35;
            let sx = bx + angle.cos() * (ring_radius - 10.0);
            let sy = by + angle.sin() * (ring_radius - 10.0);

            // Ножка гриба
            draw_line(sx, sy + 5.0, sx, sy - 1.0, 2.5, Color::new(0.90, 0.95, 0.85, 0.95));
            // Шляпка гриба (бирюзово-изумрудная)
            let cap_pulse = (time * 6.0 + i as f32).sin() * 1.5;
            draw_circle(sx, sy - 3.0, 5.5 + cap_pulse, Color::new(0.12, 0.95, 0.55, 0.95));
            draw_circle(sx, sy - 3.0, 2.5, Color::new(0.85, 1.0, 0.90, 1.0));
        }
    }

    // Способность: Огненная Аура / Пекло Преисподней (Fire Aura & Nether Blaze)
    let has_fire_aura = world.bosses.boss_inventory[0].has_weapon(WeaponType::FireAura);
    let has_nether_blaze = world.bosses.boss_inventory[0].has_weapon(WeaponType::NetherBlaze);
    if has_fire_aura || has_nether_blaze {
        let aura_radius = if has_nether_blaze { 150.0 } else { 110.0 };
        let flame_count = if has_nether_blaze { 12 } else { 8 };
        let pulse = (time * 6.0).sin() * 4.0;

        // Пылающее поле под ногами
        draw_circle(bx, by, aura_radius + pulse, Color::new(1.0, 0.25, 0.05, 0.15));
        draw_circle_lines(bx, by, aura_radius + pulse, 2.5, Color::new(1.0, 0.5, 0.1, 0.75));

        // Вращающиеся языки пламени по периметру
        for i in 0..flame_count {
            let angle = time * 3.5 + (i as f32) * std::f32::consts::PI * 2.0 / (flame_count as f32);
            let fx = bx + angle.cos() * (aura_radius - 8.0);
            let fy = by + angle.sin() * (aura_radius - 8.0);
            let f_pulse = (time * 12.0 + (i as f32)).sin() * 3.0;

            draw_circle(fx, fy, 7.0 + f_pulse, Color::new(1.0, 0.3, 0.05, 0.9));
            draw_circle(fx, fy, 4.0, Color::new(1.0, 0.85, 0.2, 1.0));
        }
    }

    // Способность: Ледниковая Буря (Blizzard Storm)
    if world.bosses.boss_inventory[0].has_weapon(WeaponType::BlizzardStorm) {
        let blizzard_radius = 160.0;
        let pulse = (time * 4.0).sin() * 5.0;
        draw_circle(bx, by, blizzard_radius + pulse, Color::new(0.2, 0.65, 1.0, 0.12));
        draw_circle_lines(bx, by, blizzard_radius + pulse, 2.0, Color::new(0.5, 0.85, 1.0, 0.7));

        for i in 0..8 {
            let angle = -time * 2.8 + (i as f32) * std::f32::consts::PI / 4.0;
            let sx = bx + angle.cos() * (blizzard_radius * 0.75);
            let sy = by + angle.sin() * (blizzard_radius * 0.75);
            draw_circle(sx, sy, 5.0, Color::new(0.8, 0.95, 1.0, 0.9));
            draw_circle_lines(sx, sy, 8.0, 1.0, WHITE);
        }
    }

    // Эволюция: Шквал Лезвий (BladeSquall) — вращающийся вихрь клинков
    if world.bosses.boss_inventory[0].has_weapon(WeaponType::BladeSquall) {
        let blade_count = (8 + world.bosses.boss_inventory[0].get_twin_prism_projectiles()).min(16) as usize;
        let radius = 78.0;
        for i in 0..blade_count {
            let angle = (time * 5.5) + (i as f32) * std::f32::consts::TAU / (blade_count as f32);
            let b_pos = Vec2::new(bx + angle.cos() * radius, by + angle.sin() * radius);

            if let Some(w_tex) = textures.proj_wind.as_ref() {
                draw_texture_ex(
                    w_tex,
                    b_pos.x - 12.0,
                    b_pos.y - 12.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(24.0, 24.0)),
                        rotation: angle + std::f32::consts::PI / 2.0,
                        pivot: Some(b_pos),
                        ..Default::default()
                    },
                );
            } else {
                draw_circle(b_pos.x, b_pos.y, 7.0, SKYBLUE);
                draw_circle_lines(b_pos.x, b_pos.y, 7.0, 2.0, WHITE);
                let tip = b_pos + Vec2::new(angle.cos(), angle.sin()) * 12.0;
                draw_line(b_pos.x, b_pos.y, tip.x, tip.y, 3.5, WHITE);
            }
        }
    }

    // Святой Молот (HolyHammer) — вращающиеся освященные молоты
    if world.bosses.boss_inventory[0].has_weapon(WeaponType::HolyHammer) {
        let extra_proj = world.bosses.boss_inventory[0].get_weapon(WeaponType::HolyHammer).map(|w| w.bonus_projectiles as usize).unwrap_or(0);
        let hammer_count = (2 + extra_proj + world.bosses.boss_inventory[0].get_twin_prism_projectiles()).clamp(2, 6);
        let radius = 86.0;
        for i in 0..hammer_count {
            let angle = (time * 3.8) + (i as f32) * std::f32::consts::TAU / (hammer_count as f32);
            let h_pos = Vec2::new(bx + angle.cos() * radius, by + angle.sin() * radius);

            if let Some(h_tex) = textures.icon_holy_hammer.as_ref().or(textures.proj_holy.as_ref()) {
                draw_texture_ex(
                    h_tex,
                    h_pos.x - 14.0,
                    h_pos.y - 14.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(28.0, 28.0)),
                        rotation: angle + std::f32::consts::PI / 4.0 + time * 6.0,
                        pivot: Some(h_pos),
                        ..Default::default()
                    },
                );
            } else {
                draw_circle(h_pos.x, h_pos.y, 9.0, GOLD);
                draw_circle_lines(h_pos.x, h_pos.y, 9.0, 2.0, WHITE);
                let head = h_pos + Vec2::new(angle.cos(), angle.sin()) * 8.0;
                draw_rectangle(head.x - 6.0, head.y - 4.0, 12.0, 8.0, GOLD);
            }
        }
    }

    // Эволюция: Бастион Света (LightBastion) — вращающиеся священные щиты
    if world.bosses.boss_inventory[0].has_weapon(WeaponType::LightBastion) {
        let shield_count = (3 + world.bosses.boss_inventory[0].get_twin_prism_projectiles()).min(6) as usize;
        let radius = 98.0;
        for i in 0..shield_count {
            let angle = (time * 3.5) + (i as f32) * std::f32::consts::TAU / (shield_count as f32);
            let s_pos = Vec2::new(bx + angle.cos() * radius, by + angle.sin() * radius);

            if let Some(s_tex) = textures.icon_evo_light_bastion.as_ref().or(textures.icon_shield.as_ref()) {
                draw_texture_ex(
                    s_tex,
                    s_pos.x - 16.0,
                    s_pos.y - 16.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(32.0, 32.0)),
                        rotation: angle + std::f32::consts::PI / 2.0,
                        pivot: Some(s_pos),
                        ..Default::default()
                    },
                );
            } else {
                draw_circle(s_pos.x, s_pos.y, 12.0, GOLD);
                draw_circle_lines(s_pos.x, s_pos.y, 12.0, 2.5, WHITE);
                draw_line(s_pos.x - 6.0, s_pos.y, s_pos.x + 6.0, s_pos.y, 2.0, WHITE);
                draw_line(s_pos.x, s_pos.y - 6.0, s_pos.x, s_pos.y + 6.0, 2.0, WHITE);
            }
        }
    }

    // Орбитальные Бастионы (AegisOrbiters) — защитные кристаллы-барьеры
    if world.bosses.boss_inventory[0].has_weapon(WeaponType::AegisOrbiters) {
        let bastion_count = (3 + world.bosses.boss_inventory[0].get_twin_prism_projectiles()).clamp(3, 7) as usize;
        let radius = 106.0;
        for i in 0..bastion_count {
            let angle = (-time * 2.8) + (i as f32) * std::f32::consts::TAU / (bastion_count as f32);
            let a_pos = Vec2::new(bx + angle.cos() * radius, by + angle.sin() * radius);

            if let Some(a_tex) = textures.icon_aegis_orbiters.as_ref().or(textures.icon_aegis.as_ref()) {
                draw_texture_ex(
                    a_tex,
                    a_pos.x - 15.0,
                    a_pos.y - 15.0,
                    Color::new(0.4, 0.95, 1.0, 0.95),
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(30.0, 30.0)),
                        rotation: angle,
                        pivot: Some(a_pos),
                        ..Default::default()
                    },
                );
            } else {
                draw_circle(a_pos.x, a_pos.y, 10.0, Color::new(0.2, 0.85, 1.0, 0.85));
                draw_circle_lines(a_pos.x, a_pos.y, 10.0, 2.0, WHITE);
            }
        }
    }

    // Эволюция: Несокрушимая Крепость (InvincibleBastion) — сверхпрочное силовое поле и крепости
    if world.bosses.boss_inventory[0].has_weapon(WeaponType::InvincibleBastion) {
        let bastion_count = (4 + world.bosses.boss_inventory[0].get_twin_prism_projectiles()).clamp(4, 8) as usize;
        let radius = 125.0;
        let pulse = (time * 4.0).sin() * 3.0;

        // Силовое кольцо между бастионами
        draw_circle_lines(bx, by, radius + pulse, 2.5, Color::new(0.3, 0.9, 1.0, 0.65));
        draw_circle(bx, by, radius + pulse, Color::new(0.1, 0.6, 1.0, 0.08));

        for i in 0..bastion_count {
            let angle = (-time * 3.4) + (i as f32) * std::f32::consts::TAU / (bastion_count as f32);
            let a_pos = Vec2::new(bx + angle.cos() * (radius + pulse), by + angle.sin() * (radius + pulse));

            if let Some(a_tex) = textures.icon_aegis_orbiters.as_ref().or(textures.icon_aegis.as_ref()) {
                draw_texture_ex(
                    a_tex,
                    a_pos.x - 18.0,
                    a_pos.y - 18.0,
                    GOLD,
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(36.0, 36.0)),
                        rotation: angle,
                        pivot: Some(a_pos),
                        ..Default::default()
                    },
                );
            } else {
                draw_circle(a_pos.x, a_pos.y, 13.0, GOLD);
                draw_circle_lines(a_pos.x, a_pos.y, 13.0, 3.0, WHITE);
            }
        }
    }

    // Орбитальный Гримуар / Инфернальная Литургия: вращающиеся книги/скрижали
    let has_scriptures = world.bosses.boss_inventory[0].has_weapon(WeaponType::SacredScriptures);
    let has_liturgy = world.bosses.boss_inventory[0].has_weapon(WeaponType::InfernalLiturgy);
    if has_scriptures || has_liturgy {
        let book_count = (if has_liturgy { 4 } else { 2 }) + world.bosses.boss_inventory[0].get_twin_prism_projectiles() as usize;
        let radius = if has_liturgy { 114.0 } else { 90.0 };
        let book_col = if has_liturgy { ORANGE } else { GOLD };
        let speed = if has_liturgy { 5.0 } else { 4.2 };
        for i in 0..book_count {
            let angle = (time * speed) + (i as f32) * std::f32::consts::TAU / (book_count as f32);
            let p_pos = Vec2::new(bx + angle.cos() * radius, by + angle.sin() * radius);
            if let Some(b_tex) = textures.icon_cooldown_tome.as_ref().or(textures.icon_book.as_ref()) {
                draw_texture_ex(
                    b_tex,
                    p_pos.x - 14.0,
                    p_pos.y - 14.0,
                    book_col,
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(28.0, 28.0)),
                        rotation: angle + std::f32::consts::PI / 2.0,
                        pivot: Some(p_pos),
                        ..Default::default()
                    },
                );
            } else {
                draw_circle(p_pos.x, p_pos.y, 8.0, book_col);
                draw_circle_lines(p_pos.x, p_pos.y, 8.0, 2.0, WHITE);
            }
        }
    }

    // Защитный барьер Астрального Савана / Савана Кровавого Императора
    if world.bosses.boss_inventory[0].astral_cloak_charges > 0 {
        let charges = world.bosses.boss_inventory[0].astral_cloak_charges;
        let is_shroud = world.bosses.boss_inventory[0].has_weapon(WeaponType::BloodEmperorShroud);
        let ring_col = if is_shroud {
            Color::new(0.9, 0.15, 0.25, 0.75 + (time * 4.0).sin() * 0.2)
        } else {
            Color::new(0.3, 0.8, 1.0, 0.7 + (time * 4.0).sin() * 0.2)
        };
        let barrier_rad = 36.0 + (charges as f32 * 4.0);
        draw_circle_lines(bx, by, barrier_rad, 2.5, ring_col);
        draw_circle_lines(bx, by, barrier_rad + 4.0, 1.0, Color::new(ring_col.r, ring_col.g, ring_col.b, 0.35));
    }

    // Name and halo are navigation markers, not part of the depth-sorted body.
    if world.bosses.boss_health[0].is_alive() {
        crate::render::sprites::paladin::nimbus(players[0].at, world.bosses.boss_invulnerable_timer[0] > 0., time);
        draw_boss_name(&world.bosses.boss_name[0], players[0].at, fonts, Color::new(0.95, 0.88, 0.68, 0.96));
    } else {
        draw_downed_boss(
            players[0].at,
            world.bosses.revive_progress[0],
            &world.bosses.boss_name[0],
            textures,
            fonts,
        );
    }

    for (slot, player) in world.bosses.iter().enumerate().skip(1) {
        if !in_view(players[slot].at, 72.0) {
            continue;
        }
        if player.boss_health.is_alive() {
            crate::render::sprites::paladin::nimbus(players[slot].at, player.boss_invulnerable_timer > 0., time);
            draw_boss_name(&player.boss_name, players[slot].at, fonts, Color::new(0.55, 0.85, 1.0, 0.98));
            let hp = Meter::observe(frame.mob_hits, MeterId::Player(player.id), player.boss_health.current, player.boss_health.max);
            hp.draw(Rect::new(players[slot].at.x - 24., players[slot].at.y + 35., 48., 4.), SKYBLUE);
        } else {
            draw_downed_boss(
                players[slot].at,
                player.revive_progress,
                &player.boss_name,
                textures,
                fonts,
            );
        }
    }

    // 9. Отрисовка частиц
    for p in frame.effects.particles {
        if !in_view(p.pos, p.radius + 5.0) {
            continue;
        }
        let alpha = (p.lifetime / p.max_lifetime).clamp(0.0, 1.0);
        let mut color = p.color;
        color.a = alpha;
        draw_circle(p.pos.x, p.pos.y, p.radius, color);
    }
    if let Some(store) = frame.mob_hits {
        store.borrow().draw_finishes(zoom_clamped, in_view);
    }
    stage::captions(frame, view, fonts, zoom_clamped);
    culling_metrics
}

fn draw_details<'a>(
    visible_mobs: impl Iterator<Item = VisibleMobRef<'a>> + Clone,
    time: f32,
    textures: &GameTextures,
    fonts: &GameFonts,
    boss_pos: Vec2,
    zoom: f32,
    hits: Option<&crate::render::mob_hits::HitStore>,
) {
    let status_sides = if zoom < 0.5 { 6 } else { 12 };
    for mob in visible_mobs {
        let meter = || Meter::observe(hits, MeterId::Mob(mob.id, mob.tier), mob.health.current, mob.health.max);
        let small = (!mob.is_hero && matches!(mob.tier, 4 | 8)).then(meter);
        draw_mob_details(mob, time, textures, boss_pos, zoom, small);

        // Наложение статусных эффектов (заморозка, горение, яд)
        if mob.status.is_frozen() {
            draw_poly(mob.pos.x, mob.pos.y, status_sides, mob.radius + 3.0, 0.0, Color::new(0.5, 0.85, 1.0, 0.4));
            draw_poly_lines(mob.pos.x, mob.pos.y, status_sides, mob.radius + 3.0, 0.0, 1.5, WHITE);
        } else if mob.status.burn_timer > 0.0 {
            let flame_pulse = (time * 15.0 + (mob.id as f32)).sin() * 2.0;
            draw_poly_lines(mob.pos.x, mob.pos.y, status_sides, mob.radius + flame_pulse, 0.0, 1.5, ORANGE);
        } else if mob.status.poison_timer > 0.0 {
            draw_poly_lines(mob.pos.x, mob.pos.y, status_sides, mob.radius + 1.0, 0.0, 1.5, LIME);
        }

        if mob.is_hero {
            let bar_w = 110.0;
            let bar_h = 7.0;
            let bar_x = mob.pos.x - bar_w / 2.0;
            let bar_y = mob.pos.y - mob.radius - 22.0;

            meter().draw(Rect::new(bar_x, bar_y, bar_w, bar_h), if mob.tier == 17 { VIOLET } else { GOLD });

            let label = hero_enrage_label(mob);
            let enrage_color = if mob.hero_enrage_timer > 0.0 {
                GOLD
            } else {
                let p = (time * 10.0).sin() * 5.0;
                draw_circle_lines(mob.pos.x, mob.pos.y, mob.radius + 6.0 + p, 2.5, Color::new(1.0, 0.15, 0.15, 0.95));
                RED
            };
            let width = fonts.measure_heading(&label, HERO_LABEL_SIZE).width;
            fonts.draw_heading(&label, mob.pos.x - width / 2.0, bar_y - 5.0, HERO_LABEL_SIZE, enrage_color);
        }
    }
}

fn draw_boss_name(name: &str, pos: Vec2, fonts: &GameFonts, color: Color) {
    let name_width = fonts.measure_heading(name, 13.0).width;
    fonts.draw_heading(name, pos.x - name_width * 0.5, pos.y - 49.0, 13.0, color);
}

fn draw_downed_boss(pos: Vec2, revive_progress: f32, name: &str, textures: &GameTextures, fonts: &GameFonts) {
    let radius = crate::ecs::systems::coop::REVIVE_RADIUS;
    draw_circle(pos.x, pos.y, radius, Color::new(0.12, 0.55, 0.85, 0.12));
    draw_circle_lines(pos.x, pos.y, radius, 2.0, Color::new(0.35, 0.8, 1.0, 0.85));

    let progress = (revive_progress / crate::ecs::systems::coop::REVIVE_SECONDS).clamp(0.0, 1.0);
    let segments = (progress * 36.0).ceil() as usize;
    for i in 0..segments {
        let a0 = (i as f32 / 36.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let a1 = ((i + 1) as f32 / 36.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        draw_line(
            pos.x + a0.cos() * (radius - 3.0),
            pos.y + a0.sin() * (radius - 3.0),
            pos.x + a1.cos() * (radius - 3.0),
            pos.y + a1.sin() * (radius - 3.0),
            4.0,
            SKYBLUE,
        );
    }

    if let Some(frame) = textures.knight_idle.first() {
        draw_texture_ex(
            frame,
            pos.x - 22.0,
            pos.y - 22.0,
            Color::new(0.55, 0.62, 0.68, 0.82),
            DrawTextureParams {
                dest_size: Some(Vec2::new(44.0, 44.0)),
                rotation: std::f32::consts::FRAC_PI_2,
                pivot: Some(pos),
                ..Default::default()
            },
        );
    } else {
        draw_ellipse(pos.x, pos.y + 7.0, 25.0, 9.0, 0.0, Color::new(0.22, 0.27, 0.31, 0.9));
        draw_circle(pos.x - 16.0, pos.y - 3.0, 7.0, Color::new(0.55, 0.62, 0.68, 0.85));
    }
    draw_boss_name(name, pos, fonts, SKYBLUE);
    let remaining = (crate::ecs::systems::coop::REVIVE_SECONDS - revive_progress.max(0.0)).max(0.0);
    fonts.draw_heading(&format!("ВОСКРЕШЕНИЕ {:.1}с", remaining), pos.x - 50.0, pos.y + 63.0, 10.0, SKYBLUE);
}

fn draw_move_click_effects(boss: crate::ecs::bosses::BossRef<'_>, origin: Vec2, effects: &[MoveClickEffect]) {
    // 1. Отрисовка очереди маршрута (Shift-waypoint path)
    if !boss.waypoints.is_empty() {
        let mut prev = origin;
        for &wp in boss.waypoints {
            draw_line(prev.x, prev.y, wp.x, wp.y, 2.0, Color::new(0.92, 0.28, 0.16, 0.45));
            draw_circle(wp.x, wp.y, 4.0, Color::new(1.0, 0.60, 0.18, 0.75));
            draw_circle_lines(wp.x, wp.y, 6.5, 1.2, Color::new(0.92, 0.22, 0.12, 0.85));
            prev = wp;
        }
    }

    // 2. Анимированный расплывающийся инфернальный кружок на месте клика (ПКМ RTS)
    for eff in effects {
        let dur = eff.duration.max(0.001);
        let progress = (1.0 - (eff.timer / dur)).clamp(0.0, 1.0); // 0.0 -> 1.0
        let fade = (eff.timer / dur).clamp(0.0, 1.0);
        let alpha = fade * fade;

        // Внешнее расширяющееся инфернальное кольцо
        let outer_r = 8.0 + progress * 24.0;
        let outer_col = Color::new(1.0, 0.32, 0.12, alpha * 0.95);
        draw_circle_lines(eff.pos.x, eff.pos.y, outer_r, 2.2, outer_col);

        // Внутреннее вторичное пульсирующее кольцо
        let inner_r = 4.0 + progress * 13.0;
        let inner_col = Color::new(0.95, 0.70, 0.20, alpha * 0.75);
        draw_circle_lines(eff.pos.x, eff.pos.y, inner_r, 1.6, inner_col);

        // 4 рунических засечки, направленные к центру (тактический dark-fantasy стиль)
        let rot = progress * 0.4;
        for i in 0..4 {
            let angle = (i as f32) * std::f32::consts::FRAC_PI_2 + rot;
            let dir = Vec2::new(angle.cos(), angle.sin());
            let p1 = eff.pos + dir * (outer_r - 3.0);
            let p2 = eff.pos + dir * (outer_r + 6.0);
            draw_line(p1.x, p1.y, p2.x, p2.y, 2.0, Color::new(1.0, 0.85, 0.30, alpha));
        }

        // Яркая точка в центре
        let dot_r = (1.0 - progress) * 3.5;
        if dot_r > 0.5 {
            draw_circle(eff.pos.x, eff.pos.y, dot_r, Color::new(1.0, 0.50, 0.15, alpha));
        }
    }
}

/// Отрисовка связующей Энергетической цепи (Soul Link) между живыми боссами.
/// Кольцевая топология, электрические струны, бегущие плазменные импульсы и нити воссоединения.
fn draw_soul_link(world: &MatchView<'_>, players: &Players, time: f32) {
    let ring = crate::ecs::systems::coop::SoulLinkRing::from_bosses(world.bosses);
    for (a_slot, b_slot) in ring.edges() {
        let a = players[a_slot].at;
        let b = players[b_slot].at;
        let diff = b - a;
        let dist = diff.length();
        if dist <= 0.01 { continue; }
        let dir = diff / dist;
        let normal = Vec2::new(-dir.y, dir.x);
        let t_boost = world.soul_link_tension.clamp(0.0, 1.5);
        let aura_w = 8.0 + t_boost * 4.0;
        let wave_amp = 4.5 * (1.0 - t_boost * 0.4).max(0.25);

        // 1. Мягкое широкое свечение (Аура Души усиливается от натяжения XPBD)
        draw_line(a.x, a.y, b.x, b.y, aura_w, Color::new(0.15 + t_boost * 0.25, 0.70, 0.95, 0.28 + t_boost * 0.14));

        // 2. Энергетический луч
        draw_line(a.x, a.y, b.x, b.y, 3.5 + t_boost, Color::new(0.35 + t_boost * 0.3, 0.90, 1.0, 0.75));

        // 3. Белый плазменный сердечник
        draw_line(a.x, a.y, b.x, b.y, 1.5, Color::new(0.95, 1.0, 1.0, 0.95));

        // 4. Волновые электрические колебания вдоль цепи (натянутая струна вибрирует с меньшей амплитудой)
        let segments = (dist / 28.0).ceil() as usize;
        for s in 0..segments {
            let t1 = (s as f32) / (segments as f32);
            let t2 = ((s + 1) as f32) / (segments as f32);
            let p1 = a + diff * t1;
            let p2 = a + diff * t2;
            let wave1 = (time * 16.0 + t1 * 18.0).sin() * wave_amp;
            let wave2 = (time * 16.0 + t2 * 18.0).sin() * wave_amp;
            let wp1 = p1 + normal * wave1;
            let wp2 = p2 + normal * wave2;
            draw_line(wp1.x, wp1.y, wp2.x, wp2.y, 1.5, Color::new(0.6, 1.0, 0.85, 0.8));
        }

        // 5. Бегущие плазменные импульсы / руны по цепи
        let pulse_count = 3;
        for k in 0..pulse_count {
            let t = (time * 0.45 + (k as f32) / (pulse_count as f32)) % 1.0;
            let pulse_pos = a + diff * t;
            let p_glow = (time * 8.0 + k as f32).sin() * 1.5;
            draw_circle(pulse_pos.x, pulse_pos.y, 4.0 + p_glow, Color::new(0.9, 1.0, 1.0, 0.9));
            draw_circle_lines(pulse_pos.x, pulse_pos.y, 7.0 + p_glow, 1.2, Color::new(0.2, 0.9, 1.0, 0.8));
        }
    }

    // Анимация восстановления связи при возрождении павшего босса
    let check_revive = |pos: Vec2, rev_prog: f32| {
        if rev_prog > 0.0 {
            let prog = (rev_prog / crate::ecs::systems::coop::REVIVE_SECONDS).clamp(0.0, 1.0);
            for &slot in ring.boss_slots() {
                let bp = players[slot].at;
                let diff = pos - bp;
                let d = diff.length();
                if d <= 1200.0 {
                    let cur_end = bp + diff * prog;
                    draw_line(bp.x, bp.y, cur_end.x, cur_end.y, 2.5, Color::new(0.3, 1.0, 0.6, 0.65));
                    let spark_p = (time * 12.0).sin() * 3.0;
                    draw_circle(cur_end.x, cur_end.y, 5.0 + spark_p, Color::new(0.5, 1.0, 0.7, 0.9));
                }
            }
        }
    };

    if !world.bosses.boss_health[0].is_alive() {
        check_revive(players[0].at, world.bosses.revive_progress[0]);
    }
    for coop in world.bosses.others() {
        if !coop.boss_health.is_alive() {
            check_revive(coop.boss_pos, coop.revive_progress);
        }
    }
}

/// Отрисовка чёрных дыр: предупреждение (1с красный круг и руна) и активный вращающийся космический вихрь
fn draw_black_holes(world: &MatchView<'_>, time: f32, fonts: &GameFonts) {
    for bh in world.black_holes.iter() {
        let cp = bh.center_pos;
        if !bh.is_active {
            // 1с красное предупреждение
            let warn_pulse = (time * 14.0).sin() * 4.0;
            draw_circle(cp.x, cp.y, bh.radius, Color::new(1.0, 0.08, 0.08, 0.22));
            draw_circle_lines(cp.x, cp.y, bh.radius + warn_pulse, 2.5, Color::new(1.0, 0.2, 0.2, 0.9));
            draw_circle_lines(cp.x, cp.y, bh.radius * 0.5, 1.5, RED);

            let warn_txt = "! СИНГУЛЯРНОСТЬ !";
            let wtw = fonts.measure_heading(warn_txt, 11.0).width;
            fonts.draw_heading(warn_txt, cp.x - wtw / 2.0, cp.y + 4.0, 11.0, Color::new(1.0, 0.3, 0.3, 1.0));
        } else {
            // Активный гравитационный вихрь
            let pull_r = bh.radius * 2.5;

            // Зона притяжения (мягкая гравитационная линза)
            draw_circle(cp.x, cp.y, pull_r, Color::new(0.12, 0.04, 0.22, 0.14));
            draw_circle_lines(cp.x, cp.y, pull_r, 1.2, Color::new(0.45, 0.15, 0.75, 0.45));

            // Вращающийся аккреционный диск (спиральные кольца)
            let spin = bh.spin_angle;
            let n_rings = 4;
            for r in 0..n_rings {
                let frac = (r as f32 + 1.0) / (n_rings as f32);
                let ring_r = bh.radius * frac;
                let rot = spin * (1.5 - frac * 0.5);
                let col = if r % 2 == 0 {
                    Color::new(0.55, 0.15, 0.90, 0.65)
                } else {
                    Color::new(0.20, 0.45, 1.00, 0.65)
                };
                draw_circle_lines(cp.x, cp.y, ring_r, 2.0, col);

                // Искрящиеся звезды/частицы горизонта событий
                for k in 0..3 {
                    let angle = rot + (k as f32) * (std::f32::consts::PI * 2.0 / 3.0);
                    let px = cp.x + angle.cos() * ring_r;
                    let py = cp.y + angle.sin() * ring_r;
                    draw_circle(px, py, 3.2, Color::new(0.9, 0.8, 1.0, 0.9));
                }
            }

            // Черное ядро сингулярности (абсолютная тьма)
            draw_circle(cp.x, cp.y, bh.radius * 0.65, Color::new(0.01, 0.01, 0.03, 1.0));
            draw_circle_lines(cp.x, cp.y, bh.radius * 0.65, 2.5, Color::new(0.85, 0.35, 1.0, 0.95));
            draw_circle_lines(cp.x, cp.y, bh.radius * 0.68, 1.2, WHITE);
        }
    }
}

#[cfg(test)]
mod layer_selection_tests {
    use super::*;
    use crate::ecs::components::combat::{DamageType, Faction};
    use crate::ecs::world::{AcidPoolEntity, ProjectileEntity, SoulGemEntity, World};

    #[test]
    fn wide_presentation_selects_same_order_and_only_builds_visible_rows() {
        let mut state = World::seeded(81, true);
        let view = ViewBounds { min: vec2(1000.0, 1000.0), max: vec2(1100.0, 1100.0) };
        // Per layer: interior, just touching left, just outside left, and touching bottom-right.
        // Most entries of a large frame are off-screen and must not construct display rows.
        for i in 0..1024 {
            let (pool, gem, shot) = match i {
                11 => (vec2(1050.0, 1050.0), vec2(1050.0, 1050.0), vec2(1050.0, 1050.0)),
                77 => (vec2(992.0, 1050.0), vec2(965.0, 1050.0), vec2(980.0, 1050.0)),
                78 => (vec2(991.0, 1050.0), vec2(964.0, 1050.0), vec2(979.0, 1050.0)),
                902 => (vec2(1108.0, 1108.0), vec2(1135.0, 1135.0), vec2(1120.0, 1120.0)),
                _ => (vec2(400.0, 400.0), vec2(400.0, 400.0), vec2(400.0, 400.0)),
            };
            state.acid_pools.push(AcidPoolEntity {
                id: 0, pos: pool, radius: 8.0, lifetime: 1.0, dps: 10.0, corrosive: true,
                is_director_source: true, owner_boss_id: None,
            });
            state.gems.push(SoulGemEntity { id: i + 2000, pos: gem, xp_value: 1.0, is_magnet: false });
            state.projectiles.push(ProjectileEntity {
                id: i + 4000, pos: shot, prev_pos: shot, vel: vec2(2.0, 0.0),
                radius: 5.0, damage: 10.0, damage_type: DamageType::Physical, armor_penetration: 0.0,
                pierce: 1, lifetime: 1.0, faction: Faction::Director, owner_boss_id: None,
                homing_strength: 0.0, source_weapon: None,
            });
        }
        let world = state.match_view();
        let mut old_rows = 0;
        let old_pools: Vec<_> = world.acid_pools.iter().filter_map(|p| {
            old_rows += 1;
            view.overlaps_radius(p.pos, p.radius).then_some(p.id)
        }).collect();
        let old_gems: Vec<_> = world.gems.iter().filter_map(|g| {
            old_rows += 1;
            view.overlaps_radius(g.pos, 35.0).then_some(g.id)
        }).collect();
        let old_shots: Vec<_> = world.projectiles.iter().filter_map(|p| {
            old_rows += 1;
            view.overlaps_radius(p.pos, p.radius + 15.0).then_some(p.id)
        }).collect();

        let mut new_rows = 0;
        let new_pools: Vec<_> = visible_pool_slots(&world, view).map(|i| {
            new_rows += 1;
            world.acid_pools.row(i).id
        }).collect();
        let new_gems: Vec<_> = visible_gem_slots(&world, view).map(|i| {
            new_rows += 1;
            world.gems.row(i).id
        }).collect();
        let new_shots: Vec<_> = visible_projectile_slots(&world, view).map(|i| {
            new_rows += 1;
            world.projectiles.row(i).id
        }).collect();
        assert_eq!((new_pools, new_gems, new_shots), (old_pools, old_gems, old_shots));
        assert_eq!((old_rows, new_rows), (3072, 9));
    }
}
