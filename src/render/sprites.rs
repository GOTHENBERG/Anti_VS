use std::ops::Range;

use macroquad::prelude::*;
use crate::ecs::mobs::VisibleMobRef;
use crate::render::textures::GameTextures;
use crate::render::mob_hits::{HitPose, feedback::Meter};

mod lodges;
pub(crate) use lodges::{draw_blood_altar, CONTACT as LODGE_CONTACT};

const FLOOR_TILE_SIZE: f32 = 100.0;

pub(crate) fn floor_tile_range(view_min: f32, view_max: f32, map_size: f32) -> Range<usize> {
    let map_tiles = (map_size / FLOOR_TILE_SIZE) as usize;
    let start = (view_min.max(0.0) / FLOOR_TILE_SIZE).floor() as usize;
    let end = ((view_max.max(0.0) / FLOOR_TILE_SIZE).ceil() as usize).saturating_add(1);
    start.min(map_tiles)..end.min(map_tiles)
}

/// Отрисовка фона большой карты: ореховый паркет и мягкие софиты
pub fn draw_environment(
    map_w: f32,
    map_h: f32,
    textures: &GameTextures,
    view_min_x: f32,
    view_max_x: f32,
    view_min_y: f32,
    view_max_y: f32,
) {
    clear_background(Color::from_hex(0x1a1120));
    let tile_size = FLOOR_TILE_SIZE;
    let Range { start: start_x, end: end_x } = floor_tile_range(view_min_x, view_max_x, map_w);
    let Range { start: start_y, end: end_y } = floor_tile_range(view_min_y, view_max_y, map_h);

    if let Some(tex) = &textures.walnut {
        lodges::parquet(tex, vec2(map_w, map_h), vec2(view_min_x, view_min_y),
                        vec2(view_max_x, view_max_y));
    } else {
        // Existing asset names stay compatible with old builds. No combat grid.
        let wood = [&textures.floor_dungeon_plain, &textures.floor_dungeon_cracked,
                    &textures.floor_dungeon_blood, &textures.floor_dungeon_runic];
        for (i, tile) in wood.into_iter().enumerate() {
            let Some(tex) = tile.as_ref().or(textures.floor_stone.as_ref()) else { continue };
            for y in start_y..end_y {
                for x in start_x..end_x {
                    let key = (x * 59 + y * 83 + (x ^ (y * 9)) / 3) & 3;
                    if key != i { continue; }
                    draw_texture_ex(tex, x as f32 * tile_size, y as f32 * tile_size, WHITE,
                        DrawTextureParams { dest_size: Some(Vec2::splat(tile_size)), flip_x: (x+y)%2==0, ..Default::default() });
                }
            }
        }
    }

    // Elliptical footlights and a sparse inlaid record with piano-key quarter
    // arcs. World locked: moving the camera never changes a plank or a shadow.
    let min = vec2(view_min_x, view_min_y) - 400.;
    let max = vec2(view_max_x, view_max_y) + 400.;
    for j in (min.y.max(0.) as i32 / 480)..=(max.y.min(map_h) as i32 / 480) {
        for i in (min.x.max(0.) as i32 / 640)..=(max.x.min(map_w) as i32 / 640) {
            let c = vec2(i as f32 * 640. + 160. + (j % 2) as f32 * 240., j as f32 * 480. + 120.);
            if c.x + 145. >= map_w || c.y + 110. >= map_h { continue; }
            floor_light(textures,c,vec2(570.,350.),0.12);
            if (i + 2*j) % 2 != 0 { continue; }
            let ink = Color::from_rgba(20, 7, 26, 96);
            let brass = Color::from_rgba(237, 172, 98, 58);
            draw_ellipse(c.x,c.y,108.,79.,0.,ink);
            for radius in [28., 38., 61., 72., 83., 106., 112.] {
                draw_ellipse_lines(c.x,c.y,radius,radius*0.73,0.,1.3,brass);
            }
            draw_ellipse(c.x,c.y,27.,20.,0.,Color::from_rgba(173,66,56,72));
            draw_circle(c.x,c.y,4.,brass);
            let hinge = c + vec2(112.,-58.);
            let joint = c + vec2(103.,29.);
            let needle = c + vec2(65.,45.);
            draw_circle(hinge.x,hinge.y,12.,ink);
            draw_circle_lines(hinge.x,hinge.y,9.,2.,brass);
            draw_line(hinge.x,hinge.y,joint.x,joint.y,4.,brass);
            draw_line(joint.x,joint.y,needle.x,needle.y,4.,brass);
            draw_line(needle.x,needle.y,needle.x+12.,needle.y-5.,10.,brass);
            for side in [-1., 1.] {
                for key in 0..19 {
                    let angle = (key as f32 - 9.) * 0.078;
                    let dir = vec2(angle.sin(),0.73*angle.cos()) * side;
                    let dark = matches!(key % 7, 1 | 2 | 4 | 5 | 6);
                    let a = c + dir * 88.;
                    let b = c + dir * if dark { 97. } else { 103. };
                    draw_line(a.x,a.y,b.x,b.y,4.8,brass);
                }
            }
        }
    }
    // Бархат по краям сцены
    if let Some(wall_tex) = textures.wall_brick.as_ref() {
        let wall_h = 32.0;
        if view_min_y <= wall_h + 10.0 {
            for x in start_x..end_x {
                let px = (x as f32) * tile_size;
                draw_texture_ex(wall_tex, px, 0.0, WHITE, DrawTextureParams {
                    dest_size: Some(Vec2::new(tile_size, wall_h)),
                    ..Default::default()
                });
            }
        }
        if view_max_y >= map_h - wall_h - 10.0 {
            for x in start_x..end_x {
                let px = (x as f32) * tile_size;
                draw_texture_ex(wall_tex, px, map_h - wall_h, WHITE, DrawTextureParams {
                    dest_size: Some(Vec2::new(tile_size, wall_h)),
                    ..Default::default()
                });
            }
        }
        if view_min_x <= wall_h + 10.0 {
            for y in start_y..end_y {
                let py = (y as f32) * tile_size;
                draw_texture_ex(wall_tex, 0.0, py, WHITE, DrawTextureParams {
                    dest_size: Some(Vec2::new(wall_h, tile_size)),
                    ..Default::default()
                });
            }
        }
        if view_max_x >= map_w - wall_h - 10.0 {
            for y in start_y..end_y {
                let py = (y as f32) * tile_size;
                draw_texture_ex(wall_tex, map_w - wall_h, py, WHITE, DrawTextureParams {
                    dest_size: Some(Vec2::new(wall_h, tile_size)),
                    ..Default::default()
                });
            }
        }
    }

    // 4. Огненный защитный барьер арены
    let border_color = Color::new(0.85, 0.2, 0.15, 0.85);
    draw_rectangle_lines(0.0, 0.0, map_w, map_h, 8.0, border_color);
    draw_rectangle_lines(16.0, 16.0, map_w - 32.0, map_h - 32.0, 2.0, Color::new(0.5, 0.1, 0.1, 0.4));

    // Угловые и промежуточные обелиски арены
    let pillar_spacing = 300.0;
    if view_min_y <= 50.0 || view_max_y >= map_h - 50.0 {
        let min_p = ((view_min_x.max(0.0) / pillar_spacing).floor() * pillar_spacing).max(0.0);
        let max_p = (((view_max_x / pillar_spacing).ceil() * pillar_spacing) + pillar_spacing).min(map_w);
        let mut px = min_p;
        while px <= max_p {
            if view_min_y <= 50.0 {
                draw_pillar(Vec2::new(px, 0.0));
            }
            if view_max_y >= map_h - 50.0 {
                draw_pillar(Vec2::new(px, map_h));
            }
            px += pillar_spacing;
        }
    }
    if view_min_x <= 50.0 || view_max_x >= map_w - 50.0 {
        let min_p = ((view_min_y.max(0.0) / pillar_spacing).floor() * pillar_spacing).max(0.0);
        let max_p = (((view_max_y / pillar_spacing).ceil() * pillar_spacing) + pillar_spacing).min(map_h);
        let mut py = min_p;
        while py <= max_p {
            if view_min_x <= 50.0 {
                draw_pillar(Vec2::new(0.0, py));
            }
            if view_max_x >= map_w - 50.0 {
                draw_pillar(Vec2::new(map_w, py));
            }
            py += pillar_spacing;
        }
    }
}

fn draw_pillar(pos: Vec2) {
    draw_circle(pos.x, pos.y, 16.0, Color::new(0.2, 0.18, 0.22, 1.0));
    draw_circle_lines(pos.x, pos.y, 16.0, 2.0, Color::new(0.5, 0.1, 0.15, 1.0));
    draw_circle(pos.x, pos.y, 6.0, Color::new(0.9, 0.3, 0.1, 0.9));
}

pub(crate) fn floor_light(textures: &GameTextures, c: Vec2, size: Vec2, alpha: f32) {
    draw_texture_ex(&textures.pool, c.x-size.x*0.5, c.y-size.y*0.5, Color::new(1.,0.65,0.29,alpha),
        DrawTextureParams {dest_size:Some(size), ..Default::default()});
}

pub(crate) mod paladin;
pub(crate) use paladin::{draw_boss, WalkCycles};

/// Constant across idle bob, gait, flip and impact poses.
pub(crate) fn foot_offset(mob: VisibleMobRef<'_>) -> f32 {
    mob_sprite_dimensions(mob).1 * 0.39
}

pub(crate) fn draw_mob_shadow(mob: VisibleMobRef<'_>, textures:&GameTextures) {
    // Тень под мобом
    let shadow_mult = if mob.is_hero { 1.35 } else { 1.15 };
    let shadow_pos = mob.pos + vec2(0.0, foot_offset(mob));
    let shadow_radius = vec2(mob.radius * shadow_mult, mob.radius * 0.46);
    let shadow_color = Color::new(0.0, 0.0, 0.0, 0.52);
    if let Some((shadow, shadow_source)) = textures.arena_mob_shadow() {
        draw_texture_ex(shadow, shadow_pos.x - shadow_radius.x, shadow_pos.y - shadow_radius.y, shadow_color,
            DrawTextureParams { dest_size: Some(shadow_radius * 2.0), source: Some(shadow_source), ..Default::default() });
    } else {
        draw_ellipse(shadow_pos.x, shadow_pos.y, shadow_radius.x, shadow_radius.y, 0.0, shadow_color);
    }
}

/// Отрисовка моба (текстурные спрайты с процедурным fallback)
pub(crate) fn draw_mob_sprite(mob: VisibleMobRef<'_>, time: f32, textures: &GameTextures, boss_pos: Vec2, hit: HitPose) {
    let frame_idx = if mob.vel.length_squared() < 0.01 { 0 } else { (time * 8.0 + (mob.id as f32) * 0.7) as usize };
    let flip_x = mob.vel.x < -0.1 || (mob.vel.x.abs() <= 0.1 && boss_pos.x < mob.pos.x);

    // Джазовый танец мобов: при приближении к боссу мобы заражаются свинговым ритмом и начинают качаться
    let dist_to_boss = mob.pos.distance(boss_pos);
    let jazz_radius = 520.0;
    let (dance_rot, dance_bob) = if dist_to_boss < jazz_radius {
        let intensity = (1.0 - dist_to_boss / jazz_radius).powf(0.8);
        let tempo = 10.0; // быстрый свинговый темп
        let phase = (mob.id as f32) * 1.35;
        let rot = (time * tempo + phase).sin() * (0.125 * intensity);
        let bob = -((time * tempo * 2.0 + phase).sin().abs()) * (2.0 * intensity);
        (rot, bob)
    } else {
        (0.0, 0.0)
    };

    // Contact art is optional. The absolute gait clock keeps advancing under it.
    let contact = if hit.contact {
        textures.arena_mob_hurt_sprite(mob.tier, frame_idx)
    } else {
        None
    };
    if let Some((tex, source)) = contact.or_else(|| textures.arena_mob_sprite(mob.tier, frame_idx)) {
        let (draw_w, draw_h) = mob_sprite_dimensions(mob);
        let (offset, size) = hit.geometry(draw_w, draw_h);

        let tint = if mob.status.is_frozen() {
            Color::new(0.5, 0.85, 1.0, 1.0)
        } else if mob.status.burn_timer > 0.0 {
            Color::new(1.0, 0.6, 0.4, 1.0)
        } else if mob.status.poison_timer > 0.0 {
            Color::new(0.6, 1.0, 0.5, 1.0)
        } else {
            WHITE
        };

        // Покачивание/левитация при ходьбе + джазовый подскок
        let bob_y = if mob.tier == 1 || mob.tier == 5 {
            (time * 12.0 + (mob.id as f32)).sin() * 2.0
        } else if mob.tier == 3 {
            (time * 4.0 + (mob.id as f32)).sin() * 3.0 // Культист левитирует
        } else {
            0.0
        } + dance_bob;

        let layer = |texture, color| draw_texture_ex(
            texture,
            mob.pos.x - size.x / 2. + offset.x,
            mob.pos.y - size.y / 2. + bob_y + offset.y,
            color,
            DrawTextureParams {
                dest_size: Some(size), source, flip_x, rotation: dance_rot,
                pivot: Some(mob.pos), ..Default::default()
            },
        );
        layer(tex, tint);
        if hit.contact && hit.glint > 0. && source.is_some() {
            if let Some(mask) = textures.silhouette() {
                layer(mask, Color::new(1., 0.84, 0.54, 0.6 * hit.glint));
            }
        }
    } else {
        // No sprite at all: even fallback shadows must stay fixed.
        // The primitive pass supplies the same bounded brass accent.
        match mob.tier {
            1 => draw_skeleton(mob, time),
            2 => draw_hound(mob, time),
            3 => draw_cultist(mob, time),
            4 => draw_ice_golem(mob, time),
            17 => draw_void_lord(mob, time),
            18 => draw_inferno_archdemon(mob, time),
            _ => draw_kamikaze(mob, time),
        }
    }
}

pub(super) fn mob_sprite_dimensions(mob: VisibleMobRef<'_>) -> (f32, f32) {
    let size = match mob.tier {
        1 | 5 => 30.0,
        2 | 11 => 36.0,
        3 | 13 => 32.0,
        4 => 48.0,
        6 | 10 => 38.0,
        7 => 42.0,
        8 => 62.0,
        9 => 34.0,
        12 => 54.0,
        14 => 40.0,
        15 => 46.0,
        16 => 72.0,
        17 if mob.is_hero => 140.0,
        17 => 38.0,
        18 => 155.0,
        _ => 32.0,
    };
    if mob.tier == 2 || mob.tier == 10 {
        (size * 1.5, size * 0.85)
    } else {
        (size, size)
    }
}

pub(crate) fn draw_mob_details(mob: VisibleMobRef<'_>, time: f32, textures: &GameTextures, boss_pos: Vec2, zoom: f32, meter: Option<Meter>) {
    if let Some(bar) = meter {
        let (w, h, lift, rim) = if mob.tier == 4 { (40., 5., 30., SKYBLUE) } else { (60., 6., 42., GOLD) };
        bar.draw(Rect::new(mob.pos.x - w * 0.5, mob.pos.y - lift, w, h), rim);
    }
    if textures.get_mob_texture(mob.tier, 0).is_some() {
        let (_, draw_h) = mob_sprite_dimensions(mob);
        // Джазовые парящие нотки над танцующими в ритм существами
        if zoom >= 0.5 && mob.id % 3 == 0 && mob.pos.distance_squared(boss_pos) < 280.0 * 280.0 {
            let note_time = time * 3.5 + (mob.id as f32);
            let note_y = mob.pos.y - draw_h / 2.0 - 7.0 - (note_time.sin() * 3.0);
            let note_x = mob.pos.x + (note_time.cos() * 5.0);
            draw_circle(note_x, note_y, 2.0, Color::new(1.0, 0.85, 0.3, 0.8));
            draw_line(note_x + 1.2, note_y, note_x + 1.2, note_y - 5.5, 1.2, Color::new(1.0, 0.85, 0.3, 0.8));
            draw_line(note_x + 1.2, note_y - 5.5, note_x + 4.2, note_y - 4.5, 1.2, Color::new(1.0, 0.85, 0.3, 0.8));
        }

        // Элитный Чемпион (Золотая аура и корона)
        if mob.is_elite {
            let crown_y = mob.pos.y - draw_h / 2.0 - 6.0;
            let pulse = (time * 8.0 + (mob.id as f32)).sin() * 2.0;
            draw_circle_lines(mob.pos.x, mob.pos.y, mob.radius * 1.35 + pulse, 2.0, GOLD);
            draw_circle(mob.pos.x, crown_y, 4.0, GOLD);
            draw_circle(mob.pos.x - 5.0, crown_y + 1.0, 3.0, YELLOW);
            draw_circle(mob.pos.x + 5.0, crown_y + 1.0, 3.0, YELLOW);
        }

        // Искрящийся фитиль камикадзе (Тир 5)
        if mob.tier == 5 && zoom >= 0.5 {
            let spark_pulse = (time * 30.0).sin() * 3.0;
            let spark_pos = mob.pos + Vec2::new(0.0, -draw_h / 2.0 - 2.0);
            draw_circle(spark_pos.x, spark_pos.y, 3.5 + spark_pulse, ORANGE);
            draw_circle(spark_pos.x, spark_pos.y, 1.5, YELLOW);
        }
    }
}

fn draw_void_lord(mob: VisibleMobRef<'_>, time: f32) {
    let p = mob.pos;
    let r = mob.radius;
    let pulse = (time * 5.0).sin() * 3.0;

    // Тень под титаном

    // Темная аура Бездны
    draw_circle(p.x, p.y, r + pulse, Color::new(0.12, 0.02, 0.22, 0.6));
    draw_circle_lines(p.x, p.y, r + pulse, 2.5, Color::new(0.65, 0.20, 0.95, 0.85));

    // Центральное монолитное тело Бездны
    draw_circle(p.x, p.y, r * 0.7, Color::new(0.02, 0.02, 0.05, 1.0));
    draw_circle_lines(p.x, p.y, r * 0.7, 2.0, Color::new(0.4, 0.1, 0.7, 0.9));

    // Фиолетовые пульсирующие крылья / сегменты тьмы
    for i in 0..6 {
        let angle = time * 1.5 + (i as f32) * (std::f32::consts::PI / 3.0);
        let wx = p.x + angle.cos() * (r * 0.9);
        let wy = p.y + angle.sin() * (r * 0.9);
        draw_circle(wx, wy, r * 0.22, Color::new(0.35, 0.08, 0.55, 0.85));
    }

    // Сияющее звездное око
    draw_circle(p.x, p.y - 4.0, 8.0, Color::new(0.85, 0.40, 1.0, 1.0));
    draw_circle(p.x, p.y - 4.0, 3.5, WHITE);
}

fn draw_inferno_archdemon(mob: VisibleMobRef<'_>, time: f32) {
    let p = mob.pos;
    let r = mob.radius;
    let flame_p = (time * 8.0).sin() * 4.0;

    // Тень под колоссом

    // Пылающее адское поле
    draw_circle(p.x, p.y, r + flame_p, Color::new(0.85, 0.15, 0.02, 0.4));
    draw_circle_lines(p.x, p.y, r + flame_p, 2.5, Color::new(1.0, 0.45, 0.10, 0.9));

    // Обсидиановое тело
    draw_circle(p.x, p.y, r * 0.75, Color::new(0.12, 0.04, 0.04, 1.0));
    draw_circle_lines(p.x, p.y, r * 0.75, 2.2, Color::new(0.85, 0.25, 0.05, 0.95));

    // Лавовые жилы
    draw_circle(p.x, p.y, r * 0.35, Color::new(1.0, 0.55, 0.05, 0.85));
    draw_circle(p.x, p.y, r * 0.18, Color::new(1.0, 0.90, 0.35, 1.0));

    // Рога демона
    draw_line(p.x - r * 0.4, p.y - r * 0.5, p.x - r * 0.7, p.y - r * 0.9, 4.0, Color::new(0.2, 0.05, 0.05, 1.0));
    draw_line(p.x + r * 0.4, p.y - r * 0.5, p.x + r * 0.7, p.y - r * 0.9, 4.0, Color::new(0.2, 0.05, 0.05, 1.0));
}

/// Тир 1: Скелет-пехотинец (процедурный fallback)
fn draw_skeleton(mob: VisibleMobRef<'_>, time: f32) {
    let p = mob.pos;
    let dir = mob.vel.normalize_or_zero();
    let norm = Vec2::new(-dir.y, dir.x);
    let wobble = (time * 10.0 + (mob.id as f32)).sin() * 2.0;

    draw_circle(p.x, p.y + 2.0, 7.0, Color::new(0.8, 0.8, 0.8, 1.0));

    let head = p + Vec2::new(wobble, -8.0);
    draw_circle(head.x, head.y, 6.0, Color::new(0.9, 0.9, 0.9, 1.0));
    draw_circle(head.x + dir.x * 2.0 - norm.x * 2.0, head.y - 1.0, 1.5, BLACK);
    draw_circle(head.x + dir.x * 2.0 + norm.x * 2.0, head.y - 1.0, 1.5, BLACK);

    let sword_base = p + norm * 8.0;
    let sword_tip = sword_base + dir * 14.0;
    draw_line(sword_base.x, sword_base.y, sword_tip.x, sword_tip.y, 2.5, Color::new(0.65, 0.45, 0.35, 1.0));

    let shield_pos = p - norm * 8.0;
    draw_circle(shield_pos.x, shield_pos.y, 6.0, Color::new(0.5, 0.35, 0.2, 1.0));
    draw_circle_lines(shield_pos.x, shield_pos.y, 6.0, 1.0, Color::new(0.7, 0.7, 0.7, 1.0));
}

/// Тир 2: Чёрная гончая (процедурный fallback)
fn draw_hound(mob: VisibleMobRef<'_>, time: f32) {
    let p = mob.pos;
    let dir = if mob.vel.length_squared() > 1.0 { mob.vel.normalize() } else { Vec2::X };
    let norm = Vec2::new(-dir.y, dir.x);
    let run_bob = (time * 18.0 + (mob.id as f32)).sin() * 3.0;

    let body_pos = p + Vec2::new(0.0, run_bob);
    draw_ellipse(body_pos.x, body_pos.y, 13.0, 8.0, 0.0, Color::new(0.18, 0.12, 0.14, 1.0));
    draw_ellipse_lines(body_pos.x, body_pos.y, 13.0, 8.0, 0.0, 1.5, Color::new(0.35, 0.15, 0.1, 1.0));

    let head = body_pos + dir * 12.0;
    draw_circle(head.x, head.y, 6.0, Color::new(0.15, 0.1, 0.12, 1.0));
    draw_circle(head.x + norm.x * 2.5, head.y - 1.5, 1.5, RED);
    draw_circle(head.x - norm.x * 2.5, head.y - 1.5, 1.5, RED);
    draw_triangle(head, head - dir * 4.0 + norm * 5.0, head + dir * 2.0 + norm * 3.0, Color::new(0.3, 0.1, 0.1, 1.0));
    draw_triangle(head, head - dir * 4.0 - norm * 5.0, head + dir * 2.0 - norm * 3.0, Color::new(0.3, 0.1, 0.1, 1.0));
}

/// Тир 3: Культист-стрелок (процедурный fallback)
fn draw_cultist(mob: VisibleMobRef<'_>, time: f32) {
    let p = mob.pos;
    let float_y = (time * 4.0 + (mob.id as f32)).sin() * 2.5;

    let top = p + Vec2::new(0.0, -12.0 + float_y);
    let bot_l = p + Vec2::new(-9.0, 10.0 + float_y);
    let bot_r = p + Vec2::new(9.0, 10.0 + float_y);
    draw_triangle(top, bot_l, bot_r, Color::new(0.35, 0.12, 0.45, 1.0));
    draw_triangle_lines(top, bot_l, bot_r, 1.5, Color::new(0.55, 0.2, 0.7, 1.0));

    let head = p + Vec2::new(0.0, -8.0 + float_y);
    draw_circle(head.x, head.y, 7.0, Color::new(0.2, 0.05, 0.25, 1.0));
    draw_circle(head.x - 2.5, head.y + 1.0, 1.5, Color::new(0.9, 0.5, 1.0, 1.0));
    draw_circle(head.x + 2.5, head.y + 1.0, 1.5, Color::new(0.9, 0.5, 1.0, 1.0));

    let staff_base = p + Vec2::new(12.0, 10.0 + float_y);
    let staff_top = p + Vec2::new(12.0, -18.0 + float_y);
    draw_line(staff_base.x, staff_base.y, staff_top.x, staff_top.y, 2.5, Color::new(0.4, 0.25, 0.15, 1.0));
    let pulse = (time * 8.0).sin() * 1.5;
    draw_circle(staff_top.x, staff_top.y, 4.5 + pulse, Color::new(0.8, 0.2, 0.9, 1.0));
    draw_circle(staff_top.x, staff_top.y, 2.0, WHITE);
}

/// Тир 4: Ледяной голем (процедурный fallback)
fn draw_ice_golem(mob: VisibleMobRef<'_>, _time: f32) {
    let p = mob.pos;
    draw_circle(p.x, p.y, 20.0, Color::new(0.25, 0.65, 0.85, 1.0));
    draw_circle_lines(p.x, p.y, 20.0, 3.0, Color::new(0.7, 0.9, 1.0, 1.0));
    draw_circle(p.x - 18.0, p.y - 8.0, 10.0, Color::new(0.35, 0.75, 0.95, 1.0));
    draw_circle(p.x + 18.0, p.y - 8.0, 10.0, Color::new(0.35, 0.75, 0.95, 1.0));

}

/// Тир 5: Камикадзе (процедурный fallback)
fn draw_kamikaze(mob: VisibleMobRef<'_>, time: f32) {
    let p = mob.pos;
    let dir = mob.vel.normalize_or_zero();
    let frenzied_bob = (time * 24.0 + (mob.id as f32)).sin() * 2.0;

    let barrel_pos = p - dir * 4.0 + Vec2::new(0.0, frenzied_bob);
    draw_circle(barrel_pos.x, barrel_pos.y, 14.0, Color::new(0.85, 0.15, 0.15, 1.0));
    draw_circle_lines(barrel_pos.x, barrel_pos.y, 14.0, 2.0, Color::new(0.2, 0.2, 0.2, 1.0));

    let head = p + dir * 8.0 + Vec2::new(0.0, frenzied_bob - 2.0);
    draw_circle(head.x, head.y, 7.0, Color::new(0.85, 0.45, 0.2, 1.0));
    draw_circle(head.x - 2.5, head.y - 1.0, 2.0, YELLOW);
    draw_circle(head.x + 2.5, head.y - 1.0, 2.0, YELLOW);

    let fuse_top = barrel_pos + Vec2::new(0.0, -18.0);
    draw_line(barrel_pos.x, barrel_pos.y - 12.0, fuse_top.x, fuse_top.y, 2.0, Color::new(0.6, 0.4, 0.2, 1.0));
    let spark_pulse = (time * 30.0).sin() * 3.0;
    draw_circle(fuse_top.x, fuse_top.y, 4.0 + spark_pulse, ORANGE);
    draw_circle(fuse_top.x, fuse_top.y, 2.0, YELLOW);
}

pub(crate) fn draw_wall(pos: Vec2, hp: Meter, lifetime: f32, max_lifetime: f32, textures: &GameTextures) {
    let size = 50.0;
    let half = size * 0.5;

    // Тень под баррикадой

    if let Some(wall_tex) = textures.wall.as_ref() {
        draw_texture_ex(
            wall_tex,
            pos.x - half,
            pos.y - half,
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2::new(size, size)),
                ..Default::default()
            },
        );
    } else {
        draw_rectangle(pos.x - half, pos.y - half, size, size, Color::new(0.2, 0.2, 0.25, 0.95));
        draw_rectangle_lines(pos.x - half, pos.y - half, size, size, 2.0, GRAY);
    }

    // Полоска здоровья (HP)
    let bar_w = 40.0;
    let bar_h = 4.0;
    let bar_y = pos.y - half - 10.0;
    hp.draw(Rect::new(pos.x - bar_w * 0.5, bar_y, bar_w, bar_h), WHITE);

    // Тонкая полоска времени жизни (60с)
    if max_lifetime > 0.0 {
        let life_pct = (lifetime / max_lifetime).clamp(0.0, 1.0);
        draw_rectangle(pos.x - bar_w * 0.5, bar_y + bar_h + 1.0, bar_w * life_pct, 2.0, SKYBLUE);
    }
}

pub(crate) fn draw_obelisk(pos: Vec2, active: bool, textures: &GameTextures) {
    let art = if active { &textures.obelisk_active } else { &textures.obelisk_dormant };
    if let Some(tex) = art {
        draw_texture_ex(tex,pos.x - 128., pos.y - 128., WHITE,
            DrawTextureParams { dest_size: Some(Vec2::splat(256.)), ..Default::default() });
    } else {
        draw_rectangle(pos.x-32.,pos.y-104.,64.,208.,Color::from_hex(0x3e2746));
        draw_poly(pos.x,pos.y,4,24.,0., if active { GOLD } else { PURPLE });
    }
}

/// Отрисовка снаряда с высокодетализированными эффектами для атак босса и мобов
pub fn draw_projectile_sprite(proj: crate::ecs::projectiles::ProjectileRef<'_>, textures: &GameTextures) {
    let pos = proj.pos;
    let vel = proj.vel;
    let radius = proj.radius;
    let dir = vel.normalize_or_zero();
    let norm = Vec2::new(-dir.y, dir.x);
    let angle = dir.y.atan2(dir.x);

    // 1. Атаки сил Директора / мобов
    if proj.faction == crate::ecs::components::combat::Faction::Director {
        // Огненный шар элементаля (Тир 7)
        if proj.damage_type == crate::ecs::components::combat::DamageType::Fire {
            if let Some(tex) = textures.proj_fire.as_ref() {
                let size = radius * 3.0;
                draw_texture_ex(
                    tex,
                    pos.x - size / 2.0,
                    pos.y - size / 2.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(size, size)),
                        rotation: angle,
                        pivot: Some(pos),
                        ..Default::default()
                    },
                );
            } else {
                draw_circle(pos.x, pos.y, radius, ORANGE);
                draw_circle(pos.x, pos.y, radius * 0.5, YELLOW);
            }
            return;
        }

        // Взмах косы Жнеца Смерти (Тир 8)
        if proj.damage_type == crate::ecs::components::combat::DamageType::True {
            if let Some(tex) = textures.proj_scythe.as_ref() {
                let rot = get_time() as f32 * 12.0;
                let size = radius * 3.2;
                draw_texture_ex(
                    tex,
                    pos.x - size / 2.0,
                    pos.y - size / 2.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(Vec2::new(size, size)),
                        rotation: rot,
                        pivot: Some(pos),
                        ..Default::default()
                    },
                );
            } else {
                draw_circle(pos.x, pos.y, radius, PURPLE);
                draw_circle_lines(pos.x, pos.y, radius, 2.0, RED);
            }
            return;
        }

        // Демоническая стрела крови и теней (Культисты, Тир 3)
        let tip = pos + dir * (radius * 2.2);
        let back_l = pos - dir * (radius * 1.2) + norm * (radius * 0.9);
        let back_r = pos - dir * (radius * 1.2) - norm * (radius * 0.9);

        // Внешнее кровавое оперение
        draw_triangle(tip, back_l, back_r, Color::new(0.75, 0.05, 0.20, 0.95));
        draw_triangle_lines(tip, back_l, back_r, 1.5, Color::new(0.95, 0.2, 0.35, 1.0));

        // Внутренний сгусток темной магии
        draw_circle(pos.x, pos.y, radius * 0.65, Color::new(0.35, 0.0, 0.55, 0.95));
        draw_circle(pos.x, pos.y, radius * 0.35, Color::new(0.9, 0.2, 0.6, 1.0));

        // Дымный теневой след
        let trail_len = radius * 3.5;
        draw_line(
            pos.x,
            pos.y,
            pos.x - dir.x * trail_len,
            pos.y - dir.y * trail_len,
            3.5,
            Color::new(0.45, 0.0, 0.6, 0.45),
        );
        draw_line(
            pos.x,
            pos.y,
            pos.x - dir.x * (trail_len * 0.6),
            pos.y - dir.y * (trail_len * 0.6),
            2.0,
            Color::new(0.85, 0.1, 0.3, 0.7),
        );
        return;
    }

    // 2. Атаки Босса (Соло-героя) по видам вооружения
    if let Some(w_kind) = proj.source_weapon {
        match w_kind {
            // Клинок Ветра: светящийся ветряной клинок
            crate::ecs::components::inventory::WeaponType::WindBlade | crate::ecs::components::inventory::WeaponType::BladeSquall => {
                if let Some(tex) = textures.proj_wind.as_ref() {
                    let size = radius * 3.4;
                    draw_line(pos.x - dir.x * 18.0, pos.y - dir.y * 18.0, pos.x, pos.y, 2.5, Color::new(0.4, 0.9, 0.9, 0.5));
                    draw_texture_ex(
                        tex,
                        pos.x - size / 2.0,
                        pos.y - size / 2.0,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(size, size)),
                            rotation: angle,
                            pivot: Some(pos),
                            ..Default::default()
                        },
                    );
                    return;
                }
                let tip = pos + dir * (radius * 2.2);
                let wing1 = pos + norm * (radius * 1.5) - dir * (radius * 0.4);
                let wing2 = pos - norm * (radius * 1.5) - dir * (radius * 0.4);
                let tail = pos - dir * radius;

                draw_triangle(tip, wing1, tail, Color::new(0.5, 1.0, 0.9, 0.95));
                draw_triangle(tip, wing2, tail, Color::new(0.5, 1.0, 0.9, 0.95));
                draw_line(wing1.x, wing1.y, tip.x, tip.y, 2.5, WHITE);
                draw_line(wing2.x, wing2.y, tip.x, tip.y, 2.5, WHITE);
                draw_line(pos.x - dir.x * 24.0, pos.y - dir.y * 24.0, pos.x, pos.y, 3.0, Color::new(0.3, 0.9, 0.8, 0.6));
                return;
            }
            // Скипетр Арканы: пульсирующая сфера тайной магии
            crate::ecs::components::inventory::WeaponType::ArcaneScepter | crate::ecs::components::inventory::WeaponType::DeathRay => {
                if let Some(tex) = textures.proj_magic.as_ref() {
                    let size = radius * 3.2;
                    let rot = get_time() as f32 * 8.0;
                    draw_texture_ex(
                        tex,
                        pos.x - size / 2.0,
                        pos.y - size / 2.0,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(size, size)),
                            rotation: rot,
                            pivot: Some(pos),
                            ..Default::default()
                        },
                    );
                    return;
                }
                draw_circle(pos.x, pos.y, radius * 1.3, Color::new(0.7, 0.2, 1.0, 0.5));
                draw_circle(pos.x, pos.y, radius * 0.85, Color::new(0.9, 0.4, 1.0, 0.95));
                draw_circle(pos.x, pos.y, radius * 0.4, WHITE);
                return;
            }
            // Святой Молот: сияющий золотой молот паладинов
            crate::ecs::components::inventory::WeaponType::HolyHammer | crate::ecs::components::inventory::WeaponType::LightBastion => {
                if let Some(tex) = textures.proj_holy.as_ref() {
                    let rot = get_time() as f32 * 12.0;
                    let size = radius * 3.2;
                    draw_circle(pos.x, pos.y, radius * 1.15, Color::new(1.0, 0.88, 0.3, 0.35));
                    draw_texture_ex(
                        tex,
                        pos.x - size / 2.0,
                        pos.y - size / 2.0,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(size, size)),
                            rotation: rot,
                            pivot: Some(pos),
                            ..Default::default()
                        },
                    );
                    return;
                }
                let rot_time = get_time() as f32 * 12.0;
                let h_dir = Vec2::new(rot_time.cos(), rot_time.sin());
                let h_norm = Vec2::new(-h_dir.y, h_dir.x);
                // Сияющая золотая аура святого молота
                draw_circle(pos.x, pos.y, radius * 1.35, Color::new(1.0, 0.90, 0.35, 0.45));
                draw_circle_lines(pos.x, pos.y, radius * 1.35, 1.5, GOLD);
                // Рукоять из освященной стали с золотым навершием
                draw_line(pos.x - h_dir.x * 12.0, pos.y - h_dir.y * 12.0, pos.x + h_dir.x * 6.0, pos.y + h_dir.y * 6.0, 3.5, GOLD);
                draw_circle(pos.x - h_dir.x * 12.0, pos.y - h_dir.y * 12.0, 3.0, WHITE);
                // Массивный боёк боевого молота
                let head_c = pos + h_dir * 8.0;
                draw_line(head_c.x - h_norm.x * 9.0, head_c.y - h_norm.y * 9.0, head_c.x + h_norm.x * 9.0, head_c.y + h_norm.y * 9.0, 7.5, GOLD);
                draw_line(head_c.x - h_norm.x * 7.0, head_c.y - h_norm.y * 7.0, head_c.x + h_norm.x * 7.0, head_c.y + h_norm.y * 7.0, 3.5, WHITE);
                return;
            }
            // Ледяные Осколки: ограненные кристаллы льда
            crate::ecs::components::inventory::WeaponType::IceShards => {
                if let Some(tex) = textures.proj_ice.as_ref() {
                    let size = radius * 3.2;
                    draw_texture_ex(
                        tex,
                        pos.x - size / 2.0,
                        pos.y - size / 2.0,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(size, size)),
                            rotation: angle,
                            pivot: Some(pos),
                            ..Default::default()
                        },
                    );
                    return;
                }
                let p_front = pos + dir * (radius * 2.0);
                let p_back = pos - dir * (radius * 1.5);
                let p_left = pos + norm * (radius * 0.9);
                let p_right = pos - norm * (radius * 0.9);
                draw_triangle(p_front, p_left, p_back, Color::new(0.4, 0.85, 1.0, 0.95));
                draw_triangle(p_front, p_right, p_back, Color::new(0.7, 0.95, 1.0, 0.95));
                draw_line(p_front.x, p_front.y, p_back.x, p_back.y, 2.0, WHITE);
                return;
            }
            // Чумные Сферы и Токсичный Мор: ядовитые сгустки кислоты
            crate::ecs::components::inventory::WeaponType::PoisonOrbs | crate::ecs::components::inventory::WeaponType::ToxicPestilence => {
                if let Some(tex) = textures.proj_poison.as_ref() {
                    let size = radius * 3.2;
                    let rot = get_time() as f32 * 6.0;
                    draw_texture_ex(
                        tex,
                        pos.x - size / 2.0,
                        pos.y - size / 2.0,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(size, size)),
                            rotation: rot,
                            pivot: Some(pos),
                            ..Default::default()
                        },
                    );
                    return;
                }
                draw_circle(pos.x, pos.y, radius * 1.2, Color::new(0.1, 0.95, 0.25, 0.85));
                draw_circle(pos.x, pos.y, radius * 0.7, Color::new(0.4, 1.0, 0.3, 1.0));
                draw_circle(pos.x, pos.y, radius * 0.35, WHITE);
                draw_circle_lines(pos.x, pos.y, radius * 1.2, 1.5, LIME);
                return;
            }
            // Топор Палача и Вихревой Секач: вращающиеся секиры
            crate::ecs::components::inventory::WeaponType::ExecutionerAxe | crate::ecs::components::inventory::WeaponType::WhirlwindCleaver => {
                if let Some(tex) = textures.proj_axe.as_ref() {
                    let rot = get_time() as f32 * 14.0;
                    let size = radius * 2.8;
                    draw_texture_ex(
                        tex,
                        pos.x - size / 2.0,
                        pos.y - size / 2.0,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(size, size)),
                            rotation: rot,
                            pivot: Some(pos),
                            ..Default::default()
                        },
                    );
                    return;
                }
            }
            // Небесный Лук и Звездопадный Залп: стрелы света
            crate::ecs::components::inventory::WeaponType::CelestialBow | crate::ecs::components::inventory::WeaponType::StarfallBarrage => {
                if let Some(tex) = textures.proj_arrow.as_ref() {
                    let size = radius * 3.0;
                    draw_texture_ex(
                        tex,
                        pos.x - size / 2.0,
                        pos.y - size / 2.0,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(size, size)),
                            rotation: angle,
                            pivot: Some(pos),
                            ..Default::default()
                        },
                    );
                    return;
                }
            }
            // Грозовая Сфера и Гнев Грозы: сфера молнии
            crate::ecs::components::inventory::WeaponType::ThunderOrb | crate::ecs::components::inventory::WeaponType::ThunderstormWrath => {
                if let Some(tex) = textures.proj_lightning.as_ref() {
                    let size = radius * 2.8;
                    let rot = get_time() as f32 * 8.0;
                    draw_texture_ex(
                        tex,
                        pos.x - size / 2.0,
                        pos.y - size / 2.0,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(size, size)),
                            rotation: rot,
                            pivot: Some(pos),
                            ..Default::default()
                        },
                    );
                    return;
                }
            }
            // Кровавые Кинжалы и Кровавая Жатва: летящие кинжалы
            crate::ecs::components::inventory::WeaponType::BloodDaggers | crate::ecs::components::inventory::WeaponType::BloodHarvest => {
                if let Some(tex) = textures.proj_dagger.as_ref() {
                    let size = radius * 2.8;
                    draw_texture_ex(
                        tex,
                        pos.x - size / 2.0,
                        pos.y - size / 2.0,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(size, size)),
                            rotation: angle,
                            pivot: Some(pos),
                            ..Default::default()
                        },
                    );
                    return;
                }
            }
            // Рой Микроракет и Осада Судного Дня: скоростные ракеты с реактивным следом
            crate::ecs::components::inventory::WeaponType::MissileSwarm | crate::ecs::components::inventory::WeaponType::DoomsdayBarrage => {
                let m_len = radius * 2.2;
                let m_w = radius * 0.75;
                let flame_len = radius * 2.2 + (get_time() as f32 * 25.0).sin() * 4.0;
                draw_line(pos.x, pos.y, pos.x - dir.x * flame_len, pos.y - dir.y * flame_len, 3.5, ORANGE);
                draw_line(pos.x, pos.y, pos.x - dir.x * (flame_len * 0.6), pos.y - dir.y * (flame_len * 0.6), 2.0, YELLOW);
                let tip = pos + dir * m_len;
                let back_l = pos - dir * (m_len * 0.5) + norm * m_w;
                let back_r = pos - dir * (m_len * 0.5) - norm * m_w;
                draw_triangle(tip, back_l, back_r, Color::new(0.35, 0.38, 0.45, 1.0));
                let warhead = pos + dir * (m_len * 0.5);
                draw_triangle(tip, warhead + norm * (m_w * 0.8), warhead - norm * (m_w * 0.8), RED);
                return;
            }
            // Черная дыра и Горизонт событий: гравитационная червоточина
            crate::ecs::components::inventory::WeaponType::SingularityOrb | crate::ecs::components::inventory::WeaponType::EventHorizon => {
                let pulse = (get_time() as f32 * 10.0).sin() * 2.5;
                draw_circle(pos.x, pos.y, radius * 1.35 + pulse, Color::new(0.45, 0.05, 0.7, 0.35));
                draw_circle_lines(pos.x, pos.y, radius * 1.2, 2.0, Color::new(0.85, 0.4, 1.0, 0.85));
                draw_circle(pos.x, pos.y, radius * 0.85, BLACK);
                draw_circle_lines(pos.x, pos.y, radius * 0.6, 1.5, WHITE);
                return;
            }
            // Кровавый Гиперлуч и Инфернальный Катаклизм: плазменные лучи
            crate::ecs::components::inventory::WeaponType::BrimstoneRay | crate::ecs::components::inventory::WeaponType::InfernalCataclysm => {
                let ray_len = radius * 2.8;
                draw_line(pos.x - dir.x * ray_len, pos.y - dir.y * ray_len, pos.x + dir.x * ray_len, pos.y + dir.y * ray_len, radius * 1.2, Color::new(0.9, 0.15, 0.1, 0.85));
                draw_line(pos.x - dir.x * ray_len, pos.y - dir.y * ray_len, pos.x + dir.x * ray_len, pos.y + dir.y * ray_len, radius * 0.5, Color::new(1.0, 0.8, 0.2, 1.0));
                draw_circle(pos.x, pos.y, radius * 0.85, WHITE);
                return;
            }
            // Цепная Молния и Гнев Бури: пульсирующий электрический шар с синими искрами
            crate::ecs::components::inventory::WeaponType::ChainLightning | crate::ecs::components::inventory::WeaponType::StormGodWrath => {
                if let Some(tex) = textures.proj_lightning.as_ref() {
                    let size = radius * 3.2;
                    let rot = get_time() as f32 * 10.0;
                    draw_texture_ex(
                        tex,
                        pos.x - size / 2.0,
                        pos.y - size / 2.0,
                        WHITE,
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(size, size)),
                            rotation: rot,
                            pivot: Some(pos),
                            ..Default::default()
                        },
                    );
                    return;
                }
                draw_circle(pos.x, pos.y, radius * 1.3, Color::new(0.3, 0.8, 1.0, 0.4));
                draw_circle(pos.x, pos.y, radius * 0.85, Color::new(0.6, 0.95, 1.0, 0.9));
                draw_circle(pos.x, pos.y, radius * 0.4, WHITE);
                return;
            }
            // Клинок Веры и Небесный Вердикт: вращающийся священный бумеранг
            crate::ecs::components::inventory::WeaponType::FaithBoomerang | crate::ecs::components::inventory::WeaponType::HeavenlyJudgment => {
                let rot = get_time() as f32 * 14.0;
                let b_dir = Vec2::new(rot.cos(), rot.sin());
                let b_norm = Vec2::new(-b_dir.y, b_dir.x);
                draw_line(pos.x - b_dir.x * radius * 1.6, pos.y - b_dir.y * radius * 1.6, pos.x + b_dir.x * radius * 1.6, pos.y + b_dir.y * radius * 1.6, 3.5, GOLD);
                draw_line(pos.x - b_norm.x * radius * 1.6, pos.y - b_norm.y * radius * 1.6, pos.x + b_norm.x * radius * 1.6, pos.y + b_norm.y * radius * 1.6, 3.5, GOLD);
                draw_circle(pos.x, pos.y, radius * 0.5, WHITE);
                return;
            }
            // Руническая Призма и Искривление Пространства: многогранный кристалл
            crate::ecs::components::inventory::WeaponType::RunicPrism | crate::ecs::components::inventory::WeaponType::SpatialShatter => {
                let rot = get_time() as f32 * 8.0;
                let p1 = pos + Vec2::new(rot.cos(), rot.sin()) * radius * 1.5;
                let p2 = pos + Vec2::new((rot + 2.094).cos(), (rot + 2.094).sin()) * radius * 1.5;
                let p3 = pos + Vec2::new((rot + 4.188).cos(), (rot + 4.188).sin()) * radius * 1.5;
                draw_triangle(p1, p2, p3, Color::new(0.4, 0.9, 1.0, 0.85));
                draw_triangle_lines(p1, p2, p3, 2.0, WHITE);
                draw_circle(pos.x, pos.y, radius * 0.4, WHITE);
                return;
            }
            // Голодные Призраки и Вопль Банши: эфирные духи
            crate::ecs::components::inventory::WeaponType::SoulPhantoms | crate::ecs::components::inventory::WeaponType::BansheeWail => {
                if let Some(tex) = textures.soul_ethereal.as_ref().or(textures.proj_magic.as_ref()) {
                    let size = radius * 3.2;
                    draw_texture_ex(
                        tex,
                        pos.x - size / 2.0,
                        pos.y - size / 2.0,
                        Color::new(0.8, 0.4, 1.0, 0.9),
                        DrawTextureParams {
                            dest_size: Some(Vec2::new(size, size)),
                            rotation: angle,
                            pivot: Some(pos),
                            ..Default::default()
                        },
                    );
                    return;
                }
                draw_circle(pos.x, pos.y, radius * 1.1, Color::new(0.6, 0.2, 0.9, 0.7));
                draw_circle(pos.x, pos.y, radius * 0.6, WHITE);
                return;
            }
            _ => {}
        }
    }

    // Текстурный fallback
    if let Some(tex) = textures.get_projectile_texture(proj.damage_type) {
        let size = radius * 3.2;
        draw_texture_ex(
            tex,
            pos.x - size / 2.0,
            pos.y - size / 2.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2::new(size, size)),
                rotation: angle,
                pivot: Some(pos),
                ..Default::default()
            },
        );
    } else {
        // Общий процедурный fallback
        draw_circle(pos.x, pos.y, radius, WHITE);
        draw_circle(pos.x, pos.y, radius * 0.6, GOLD);
    }
}
