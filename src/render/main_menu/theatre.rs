//! Illuminated side leaves, laid out in the unused gutters of the start menu.
use crate::render::{font::GameFonts, textures::GameTextures};
use macroquad::prelude::*;
use std::f32::consts::TAU;

const INK: Color = Color::from_hex(0x0a0c19);
const BONE: Color = Color::from_hex(0xffedbd);
const FOIL: Color = Color::from_hex(0xf6c668);
const ROSE: Color = Color::from_hex(0xff6569);
const AQUA: Color = Color::from_hex(0x6be4d8);

fn line(a: Vec2, b: Vec2, stroke: f32, c: Color) {
    draw_line(a.x, a.y, b.x, b.y, stroke, c);
}

fn lozenge(p: Vec2, x: f32, y: f32, c: Color) {
    let top = p - vec2(0., y);
    let bottom = p + vec2(0., y);
    for side in [-1., 1.] {
        draw_triangle(top, bottom, p + vec2(x * side, 0.), c);
    }
}

fn rose(center: Vec2, r: f32, glow: Color, dark: Color) {
    // Paired panels are static: no random numbers, allocations or gameplay state.
    for i in 0..24 {
        let theta = i as f32 * TAU / 24.;
        let point = |k: f32, offset: f32| center + Vec2::from_angle(theta + offset) * (r * k);
        let tip = point(if i % 2 == 0 { 1. } else { 0.87 }, 0.);
        let left = point(0.71, -0.114);
        let right = point(0.71, 0.114);
        draw_triangle(center, left, tip, dark);
        draw_triangle(center, right, tip, glow.with_alpha(0.16));
        line(left, tip, 1.2, glow.with_alpha(0.7));
        line(tip, right, 1.2, glow.with_alpha(0.36));
        if i % 2 == 0 {
            lozenge(point(1.08, 0.), 1.6, 3., FOIL);
        }
    }
    draw_circle(center.x, center.y, 0.61 * r, INK);
    draw_circle_lines(center.x, center.y, 0.63 * r, 1.6, glow);
    draw_circle_lines(center.x, center.y, 0.68 * r, 1., FOIL.with_alpha(0.55));
}

fn leaf(x: f32, w: f32, h: f32, demon: bool, texture: Option<&Texture2D>, tint: Color) {
    let (dark, glass, rim) = if demon {
        (Color::from_hex(0x2e132d), Color::from_hex(0x721e42), ROSE)
    } else {
        (Color::from_hex(0x0c2635), Color::from_hex(0x135468), AQUA)
    };
    let cx = x + w * 0.5;
    let r = (w * 0.41).min(h * 0.21);
    let c = vec2(cx, h * 0.46);
    let top = h * 0.04;
    let bottom = h - top;
    let arch = vec2(cx, top + 12.);
    let foot = vec2(cx, bottom - 12.);
    for s in [-1., 1.] {
        let a = vec2(cx + s * r * 0.94, h * 0.21);
        let b = vec2(a.x, h * 0.79);
        draw_triangle(arch, a, c, dark);
        draw_triangle(a, b, c, dark);
        draw_triangle(b, foot, c, dark);
        for n in [0.32, 0.61, 0.94] {
            let p = vec2(cx + s * r * n, a.y);
            let q = vec2(p.x, b.y);
            line(arch, p, 1.6, glass);
            line(p, q, 1.6, glass);
            line(q, foot, 1.6, glass);
            lozenge(p, 2., 6., rim);
            lozenge(q, 2., 6., rim);
        }
        for k in 0..8 {
            let p = vec2(cx + s * r * 1.115, h * (0.135 + 0.104 * k as f32));
            lozenge(
                p,
                1.4,
                if k % 3 == 0 { 7. } else { 2. },
                FOIL.with_alpha(0.74),
            );
        }
    }
    rose(c, r, rim, glass);
    let y = c.y + r * 0.36;
    if let Some(tex) = texture {
        let size = if demon {
            vec2(1.62, 1.62) * r
        } else {
            vec2(0.93, 1.39) * r
        };
        draw_texture_ex(
            tex,
            cx - size.x * 0.5,
            y - size.y * 0.5,
            tint,
            DrawTextureParams {
                dest_size: Some(size),
                flip_x: !demon,
                ..Default::default()
            },
        );
    }
    for (p, color) in [(arch, FOIL), (foot, FOIL), (vec2(cx, h * 0.76), rim)] {
        lozenge(p, 5., 10., color);
        lozenge(p, 2., 4., INK);
    }
    line(
        vec2(cx - 0.4 * r, h * 0.76),
        vec2(cx - 9., h * 0.76),
        1.,
        rim,
    );
    line(
        vec2(cx + 9., h * 0.76),
        vec2(cx + 0.4 * r, h * 0.76),
        1.,
        rim,
    );
}

pub(super) fn backdrop(rect: Rect, textures: &GameTextures, skin: u8) {
    clear_background(INK);
    let x = rect.x;
    let h = screen_height();
    if x >= 78. {
        leaf(
            0.,
            x,
            h,
            true,
            textures.hero_inferno_archdemon.as_ref(),
            WHITE,
        );
        leaf(
            x + rect.w,
            x,
            h,
            false,
            textures.knight_idle.first(),
            super::skin_tint(skin),
        );
    }
    draw_rectangle(x, rect.y, rect.w, rect.h, Color::from_hex(0x111425));
    draw_rectangle_lines(x, rect.y, rect.w, rect.h, 1.6, Color::from_hex(0x866143));
    draw_rectangle_lines(
        x + 5.,
        rect.y + 5.,
        rect.w - 10.,
        rect.h - 10.,
        1.,
        Color::from_hex(0x383044),
    );
    for side in [0., 1.] {
        let y = rect.y + rect.h * side;
        let center = vec2(rect.x + rect.w / 2., y);
        line(center - vec2(60., 0.), center + vec2(60., 0.), 2., FOIL);
        lozenge(center, 15., 8., FOIL);
        lozenge(center, 11., 5., INK);
        lozenge(center, 2., 5., ROSE);
        for edge in [x + 5., x + rect.w - 5.] {
            lozenge(vec2(edge, y + (1. - 2. * side) * 5.), 4., 5., FOIL);
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Seal {
    Eye,
    Sun,
    Link,
}

pub(super) fn choice(rect: Rect, seal: Seal, label: &str, hover: bool, fonts: &GameFonts) {
    let (edge, fill) = match seal {
        Seal::Eye => (ROSE, Color::from_hex(0x351b31)),
        Seal::Sun => (FOIL, Color::from_hex(0x302638)),
        Seal::Link => (AQUA, Color::from_hex(0x142d38)),
    };
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    if hover {
        draw_rectangle(rect.x, rect.y, rect.w, rect.h, edge.with_alpha(0.16));
    }
    draw_rectangle_lines(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        if hover { 2.5 } else { 1.4 },
        edge,
    );
    let size = (rect.w - 100.).max(0.) / fonts.measure_heading(label, 14.).width;
    let size = (size * 14.).clamp(9., 14.);
    let width = fonts.measure_heading(label, size).width;
    let y = rect.y + rect.h * 0.5;
    if width + 86. < rect.w {
        let c = vec2(rect.x + 26., y);
        match seal {
            Seal::Eye => {
                lozenge(c, 15., 8., edge);
                lozenge(c, 11., 6., INK);
                lozenge(c, 3., 6., FOIL);
            }
            Seal::Sun => {
                for n in 0..8 {
                    let v = Vec2::from_angle(n as f32 * TAU / 8.);
                    line(c + v * 9., c + v * 13., 1.5, edge);
                }
                draw_circle_lines(c.x, c.y, 7., 2., edge);
                line(c - vec2(0., 9.), c + vec2(0., 9.), 1.5, FOIL);
            }
            Seal::Link => {
                for dx in [-5., 5.] {
                    lozenge(c + vec2(dx, 0.), 9., 10., edge);
                    lozenge(c + vec2(dx, 0.), 6., 7., fill);
                }
            }
        }
        lozenge(vec2(rect.x + rect.w - 21., y), 3., 6., edge);
    }
    fonts.draw_heading(
        label,
        rect.x + (rect.w - width) * 0.5,
        y + size * 0.36,
        size,
        if hover { BONE } else { WHITE },
    );
}
