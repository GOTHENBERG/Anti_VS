//! Reproducible art proofs. No game state, fake ticks, custom sprite loader or GPU benchmarks.
use crate::render::{
    font::GameFonts,
    sprites::draw_boss,
    textures::GameTextures,
};
use macroquad::prelude::*;

const INK: Color = Color::from_hex(0x0c0e1c);
const FOIL: Color = Color::from_hex(0xffcd72);
const AQUA: Color = Color::from_hex(0x61e5d7);

fn caption(fonts: &GameFonts, title: &str, sub: &str, w: f32, h: f32) {
    clear_background(INK);
    let x = w * 0.045;
    fonts.draw_heading(title, x, h * 0.078, h * 0.036, FOIL);
    fonts.draw_text(sub, x, h * 0.125, h * 0.022, WHITE);
    draw_line(x, h * 0.15, w - x, h * 0.15, 1.5, Color::from_hex(0x4c4050));
}

/// Invoked only via --art-review; exports contact sheets from the game.
pub async fn export(fonts: &GameFonts, textures: &GameTextures) {
    set_default_camera();
    let w = screen_width();
    let h = screen_height();
    caption(
        fonts,
        "REVERSE SURVIVOR     /     ПАЛАДИН",
        "Боковой шаг     ·     одинаковая фаза вправо и влево     ·     обычное состояние",
        w,
        h,
    );
    let scale = (w / 359.).min(h / 211.).floor().max(1.);
    let canvas = vec2(w, h);
    for i in 0..4 {
        let x = w * (0.16 + 0.226 * i as f32);
        let label = format!("0{}     /     {} мс", i + 1, 50 * i);
        fonts.draw_heading(
            &label,
            x - fonts.measure_heading(&label, h * 0.021).width * 0.5,
            h * 0.205,
            h * 0.021,
            AQUA,
        );
    }
    for (row, sign) in [(0, 1.), (1, -1.)] {
        let y = h * (0.42 + 0.38 * row as f32);
        draw_line(
            w * 0.043,
            y + 26. * scale,
            w * 0.957,
            y + 26. * scale,
            1.,
            Color::from_hex(0x43364b),
        );
        for i in 0..4 {
            let cx = w * (0.16 + 0.226 * i as f32);
            let center = vec2(cx, y);
            // Same rig, pose selection, attached shield and layer order as gameplay.
            set_camera(&Camera2D {
                target: (canvas * 0.5 - center) / scale,
                zoom: Vec2::splat(2. * scale) / canvas,
                ..Default::default()
            });
            draw_boss(
                Vec2::ZERO,
                vec2(sign * 160., 0.),
                Vec2::X * sign,
                false,
                0,
                i as f32 * 0.05,
                i as f32 * 32. / 38.,
                textures,
            );
            set_default_camera();
        }
    }
    get_screen_data().export_png("eclipse-walk.png");
    next_frame().await;
    caption(
        fonts,
        "REVERSE SURVIVOR     /     ТЕАТР ЗАТМЕНИЯ",
        "Орда     ·     Легион     ·     Титаны",
        w,
        h,
    );
    let cell_w = w * 0.91 / 6.;
    let cell_h = h * 0.8 / 3.;
    for tier in 1..=18 {
        let idx = (tier - 1) as usize;
        let x = w * 0.045 + cell_w * (idx % 6) as f32;
        let y = h * 0.17 + cell_h * (idx / 6) as f32;
        draw_rectangle(
            x + 3.,
            y + 3.,
            cell_w - 6.,
            cell_h - 6.,
            Color::from_hex(0x171c2e),
        );
        let texture = textures
            .get_mob_texture(tier, 0)
            .expect("missing roster texture");
        let size = vec2(texture.width(), texture.height());
        let size = size * (cell_w * 0.78 / size.x).min(cell_h * 0.72 / size.y);
        let at = vec2(x + cell_w * 0.5, y + cell_h * 0.45) - size * 0.5;
        draw_texture_ex(
            texture,
            at.x,
            at.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(size),
                ..Default::default()
            },
        );
        let text = format!("{tier:02}");
        let label_size = h * 0.021;
        fonts.draw_heading(
            &text,
            x + (cell_w - fonts.measure_heading(&text, label_size).width) * 0.5,
            y + cell_h * 0.925,
            label_size,
            if tier < 9 { AQUA } else { FOIL },
        );
    }
    get_screen_data().export_png("eclipse-roster.png");
    next_frame().await;
    hit_sheet(fonts, textures, w, h);
    get_screen_data().export_png("eclipse-hit.png");
    next_frame().await;
}

/// Freeze gait time on the sheet to isolate the reaction. Render the active
/// arena atlas with the actual observer rather than enlarged menu portraits.
fn hit_sheet(fonts: &GameFonts, textures: &GameTextures, w: f32, h: f32) {
    use crate::{
        ecs::{mobs::MobTable, world::MobEntity},
        render::{
            mob_hits::MobHits,
            sprites::{draw_mob_sprite, mob_sprite_dimensions},
        },
    };
    caption(
        fonts,
        &format!(
            "REVERSE SURVIVOR     /     УДАР     /     v{}",
            textures.mob_pack_version()
        ),
        "Потеря 20% здоровья     ·     фаза шага зафиксирована     ·     масштаб по рядам разный",
        w,
        h,
    );
    let samples = [
        ("ДО УДАРА", -1),
        ("32 мс", 32),
        ("76 мс", 76),
        ("122 мс", 122),
        ("185 мс", 185),
    ];
    let cx = |i: usize| w * (0.263 + 0.153 * i as f32);
    let canvas = vec2(w, h);
    for (i, (label, _)) in samples.iter().enumerate() {
        let size = h * 0.022;
        fonts.draw_heading(
            label,
            cx(i) - fonts.measure_heading(label, size).width * 0.5,
            h * 0.201,
            size,
            if i == 1 { FOIL } else { AQUA },
        );
    }
    for (row, (tier, sign)) in [(1, 1.), (2, -1.), (3, 1.), (4, -1.), (17, 1.)]
        .into_iter()
        .enumerate()
    {
        let cy = h * (0.295 + 0.152 * row as f32);
        let (label, color) = if textures.arena_mob_hurt_sprite(tier, 0).is_some() {
            ("+ поза", FOIL)
        } else {
            ("движение", AQUA)
        };
        draw_rectangle(
            w * 0.045,
            cy - h * 0.073,
            w * 0.91,
            h * 0.145,
            Color::from_hex(0x171c2e),
        );
        fonts.draw_heading(
            &format!("T{tier:02}"),
            w * 0.061,
            cy - h * 0.002,
            h * 0.028,
            WHITE,
        );
        fonts.draw_text(label, w * 0.061, cy + h * 0.032, h * 0.020, color);
        let mut mobs = MobTable::with_capacity(1);
        let mut mob = MobEntity::new_test(1, Vec2::ZERO, tier);
        mob.radius = crate::content::mobs::get_mob_base_stats(tier).base_rad;
        mob.vel.x = sign * 48.;
        mob.is_hero = tier == 17;
        mobs.push(mob);
        let (mw, mh) = mob_sprite_dimensions(mobs.visible().row(0));
        let scale = (w * 0.134 / mw).min(h * 0.129 / mh);
        let mut hits = MobHits::default();
        hits.begin(0.);
        let base = hits.observe(mobs.visible().row(0));
        mobs.row_mut(0).health.take_damage(20.);
        let m = mobs.visible().row(0);
        hits.begin(1.);
        hits.observe(m);
        for (i, (_, ms)) in samples.iter().enumerate() {
            let pose = if *ms < 0 {
                base
            } else {
                hits.begin(1. + f64::from(*ms) / 1000.);
                hits.observe(m)
            };
            let center = vec2(cx(i), cy);
            set_camera(&Camera2D {
                target: (canvas * 0.5 - center) / scale,
                zoom: Vec2::splat(2. * scale) / canvas,
                ..Default::default()
            });
            crate::render::sprites::draw_mob_shadow(m, textures);
            draw_mob_sprite(m, 0., textures, vec2(900., 900.), pose);
            let mut accents = crate::render::mob_hits::feedback::Accents::default();
            accents.queue(m.pos, vec2(mw, mh), pose, scale);
            accents.draw();
            set_default_camera();
        }
    }
}
