//! Screen-space rig for the paladin. Damage, collision and aim live in the sim.
use crate::render::mob_hits::{Brace, feedback::brass};
use crate::render::{main_menu::skin_tint, textures::GameTextures};
use macroquad::prelude::*;
use std::f32::consts::TAU;

const INK: Color = Color::from_rgba(11, 10, 32, 255);
const GOLD_LEAF: Color = Color::from_rgba(255, 204, 100, 255);
const PEARL: Color = Color::from_rgba(255, 248, 215, 255);
const GLINT: Color = Color::from_rgba(88, 246, 231, 255);
const SHIELD_TOP: f32 = 8.0;
const BODY_SIZE: Vec2 = vec2(34.0, 58.0);
const BODY_Y: f32 = -33.0;

mod gait;
pub(crate) use gait::{Players, WalkCycles};

#[derive(Clone, Copy, Default)]
pub(crate) struct Pose {
    mirror: f32,
    side: f32,
    body: Vec2,
    texel_shift: Vec2,
    shield: Vec2,
    hand: Vec2,
    blade: Vec2,
    flutter: f32,
    effort: f32,
    boots: [Vec2; 2],
}

impl Pose {
    fn snap_torso(&mut self, center: Vec2, zoom: f32) {
        let origin = center + (vec2(-BODY_SIZE.x * 0.5, BODY_Y) + self.body) * zoom;
        self.texel_shift = (origin.round() - origin) / zoom;
    }
}

fn line(a: Vec2, b: Vec2, width: f32, color: Color) {
    draw_line(a.x, a.y, b.x, b.y, width, color);
}

fn mantle(pos: Vec2, pose: &Pose, skin: u8) {
    let cloth = match skin % 5 {
        1 => Color::from_rgba(62, 114, 219, 255),
        2 => Color::from_rgba(35, 166, 120, 255),
        3 => Color::from_rgba(148, 77, 226, 255),
        4 => Color::from_rgba(232, 150, 43, 255),
        _ => Color::from_rgba(226, 50, 68, 255),
    };
    let fold = Color::new(cloth.r * 0.58, cloth.g * 0.49, cloth.b * 0.75, 1.0);
    let back = |x, y| pos + vec2(-pose.side * x, y);
    let shoulder = back(4., -13.);
    let seam = back(16., 2. + pose.flutter);
    let kick = pose.effort * 11.;
    let hem = back(19. + kick, 16. - kick * 0.75 + pose.flutter);
    let tail = back(11. + kick, 20. - kick * 0.54 + pose.flutter);
    let pin = back(3., 9.);
    draw_triangle(shoulder, seam, hem, cloth);
    draw_triangle(shoulder, hem, pin, fold);
    draw_triangle(shoulder, tail, pin, cloth);
    line(seam, hem, 1.25, GOLD_LEAF);
}

fn armament(at: Vec2, direction: Vec2) {
    let across = vec2(-direction.y, direction.x);
    let guard = at + direction * 4.;
    let bevel = guard + direction * 4.;
    let tip = at + direction * 34.;
    line(at - direction * 4., guard, 4., INK);
    draw_triangle(guard, bevel - across * 3., tip, PEARL);
    draw_triangle(guard, bevel + across * 3., tip, GLINT);
    line(guard - across * 6., guard + across * 6., 2.5, GOLD_LEAF);
}

fn gauntlet(pos: Vec2, pose: &Pose) {
    let elbow = pos + vec2(6. * pose.side, -5. + pose.body.y);
    let hand = pos + pose.hand;
    line(elbow, hand, 6., INK);
    line(elbow, hand, 3.5, Color::from_hex(0xd9ba98));
    draw_circle(hand.x, hand.y, 3.6, INK);
    draw_circle(hand.x, hand.y, 2.6, GOLD_LEAF);
    draw_circle(hand.x, hand.y - 0.8, 1.1, PEARL);
}

fn aegis(at: Vec2, guard: bool) {
    let wine = Color::from_hex(0x734152);
    for (scale, fill) in [(1., INK), (0.86, GOLD_LEAF), (0.7, wine)] {
        let v = |x, y| at + vec2(x, y) * scale;
        let top = v(0., -SHIELD_TOP);
        let tip = v(0., 11.);
        for sign in [-1., 1.] {
            let fill = if scale == 0.7 && sign < 0. {
                Color::from_hex(0xa75c43)
            } else {
                fill
            };
            let rim = v(sign * 8., -5.);
            let bevel = v(sign * 7., 4.);
            draw_triangle(top, rim, bevel, fill);
            draw_triangle(top, bevel, tip, fill);
        }
    }
    line(
        at + vec2(-6., -4.),
        at + vec2(0., -SHIELD_TOP + 2.),
        1.,
        PEARL,
    );
    let flare = if guard { GLINT } else { PEARL };
    line(at + vec2(0., -4.), at + vec2(0., 6.), 1.8, flare);
    line(at + vec2(-4., 0.), at + vec2(4., 0.), 1.8, flare);
}

pub fn draw_boss(
    pos: Vec2,
    vel: Vec2,
    facing: Vec2,
    invulnerable: bool,
    skin: u8,
    time: f32,
    walk_phase: f32,
    textures: &GameTextures,
) {
    boss_floor(pos, time);
    let pose = gait::idle_preview(vel, facing, time, walk_phase);
    boss_body(
        pos,
        &pose,
        invulnerable,
        skin,
        textures,
        Brace::default(),
        1.,
    );
    nimbus(pos, invulnerable, time);
}

pub(crate) fn boss_floor(pos: Vec2, time: f32) {
    let pulse = (time * 4.).sin();
    draw_ellipse(pos.x, pos.y + 17., 24., 9., 0., Color::new(0., 0., 0., 0.6));
    draw_ellipse(
        pos.x,
        pos.y + 16.,
        28. + pulse,
        12.,
        0.,
        Color::new(1., 0.72, 0.25, 0.17),
    );
    draw_ellipse_lines(pos.x, pos.y + 16., 28. + pulse, 12., 0., 1.2, GOLD_LEAF);
}

// Articulated greaves under the authored tunic. Draw joints directly instead
// of fading two complete poses into a second transparent pair of boots.
fn greaves(pos: Vec2, pose: &Pose, tint: Color) {
    let dye = |hex| {
        let c = Color::from_hex(hex);
        Color::new(c.r * tint.r, c.g * tint.g, c.b * tint.b, 1.)
    };
    let arc = |p: Vec2, q: Vec2, width: f32, color: Color| {
        line(p, q, width, color);
        draw_circle(p.x, p.y, width * 0.5, color);
        draw_circle(q.x, q.y, width * 0.5, color);
    };
    // A short split tabard under the original plate and cloth.
    draw_triangle(
        pos + vec2(-8., 5.),
        pos + vec2(6., 6.),
        pos + vec2(2., 16.),
        dye(0x721a38),
    );
    draw_triangle(
        pos + vec2(-7., 6.),
        pos + vec2(-2., 9.),
        pos + vec2(-6., 16.),
        dye(0xad2a43),
    );
    for (i, sign) in [(1, 1.), (0, -1.)] {
        let sole = pos + pose.boots[i];
        let hip = pos + vec2(3.2 * sign, 4.) + pose.body;
        let heel = sole - vec2(0., 3.);
        let bend = 2.1 + (pos.y + 22.5 - sole.y).max(0.) * 0.55;
        let knee = hip.lerp(heel, 0.5) + vec2(pose.side * bend, -1.6);
        let toe = heel + vec2(2.6 * pose.side, 0.3);
        let armor = dye(if i == 0 { 0xc49369 } else { 0x684451 });
        arc(hip, knee, 8., INK);
        arc(knee, heel, 7.6, INK);
        arc(knee, heel, 4.8, armor);
        arc(heel, toe, 5.9, dye(0x302333));
        line(
            heel + vec2(-2., -3.2),
            heel + vec2(2., -3.2),
            1.5,
            dye(0xefb562),
        );
        line(
            heel - vec2(0., 0.9),
            toe - vec2(0., 0.9),
            1.4,
            dye(0xffedcb),
        );
    }
}

const SPLIT: f32 = 34. / 48.;

// A local brace, not a displacement. Keep the cuirass hem planted and
// the Nearest-filtered origin on the pixel grid. Both shoulders flare
// equally. Lower the guard just enough to keep the visor fully open.
fn brace_geometry(pose: &Pose, press: f32, zoom: f32) -> (Vec2, Vec2, Vec2) {
    let widen = (3.6 * press * zoom).round() / zoom;
    let dip = (9. * press * zoom).round() / zoom;
    let delta = vec2(-widen, dip);
    let size = vec2(BODY_SIZE.x + 2. * widen, BODY_SIZE.y * SPLIT - dip);
    let shield = pose.shield + vec2(2.4 * pose.side * press, 0.42 * dip);
    (delta, size, shield)
}

pub(crate) fn boss_body(
    pos: Vec2,
    pose: &Pose,
    invulnerable: bool,
    skin: u8,
    textures: &GameTextures,
    hit: Brace,
    zoom: f32,
) {
    let (shift, size, guard) = brace_geometry(pose, hit.press, zoom);
    mantle(pos, pose, skin);
    armament(pos + pose.hand, pose.blade);
    if let Some(tex) = textures
        .knight_idle
        .first()
        .or_else(|| textures.knight_walk.first())
    {
        let tint = if invulnerable {
            Color::new(1., 1., 0.58, 1.)
        } else {
            skin_tint(skin)
        };
        greaves(pos, pose, tint);
        // Keep helmet, cuirass and tassets on one rigid layer. The bottom
        // fourteen source rows contain the old pre-baked foot positions.
        let origin = pos + vec2(-BODY_SIZE.x * 0.5, BODY_Y) + pose.body + pose.texel_shift + shift;
        let paint = |image: &Texture2D, ink| {
            draw_texture_ex(
                image,
                origin.x,
                origin.y,
                ink,
                DrawTextureParams {
                    source: Some(Rect::new(0., 0., tex.width(), tex.height() * SPLIT)),
                    dest_size: Some(size),
                    flip_x: pose.mirror < 0.,
                    ..Default::default()
                },
            )
        };
        paint(tex, tint);
        if hit.glow > 0.
            && let Some(light) = &textures.knight_light
        {
            paint(light, Color::new(1., 1., 1., 0.79 * hit.glow));
        }
        let tab = pos + pose.body + pose.texel_shift;
        draw_triangle(
            tab + vec2(-5., 6.),
            tab + vec2(5., 6.),
            tab + vec2(0., 11.2),
            INK,
        );
        draw_triangle(
            tab + vec2(-2.6, 5.),
            tab + vec2(2.8, 5.),
            tab + vec2(0., 9.6),
            Color::new(0.99 * tint.r, 0.89 * tint.g, 0.72 * tint.b, 1.),
        );
    } else {
        draw_ellipse(pos.x, pos.y, 16. - shift.x, 16. - shift.y * 0.4, 0., PEARL);
        let face = pos + vec2(0., -16. + shift.y * 0.52);
        draw_circle(face.x, face.y, 9., GOLD_LEAF);
        line(face - Vec2::X * 6., face + Vec2::X * 6., 2., INK);
    }
    gauntlet(pos, pose);
    aegis(pos + guard, invulnerable);
    if hit.spark > 0. {
        brass(pos, vec2(46., 48.), hit.flank, hit.spark);
    }
}

pub(crate) fn nimbus(pos: Vec2, invulnerable: bool, time: f32) {
    let pulse = (time * 4.).sin();
    // Broken nimbus. Leave an open slit above the crown.
    let halo = pos + vec2(0., -36. + pulse);
    let rim = if invulnerable { GLINT } else { GOLD_LEAF };
    for sign in [-1., 1.] {
        let v = |x: f32, y: f32| halo + vec2(x * sign, y);
        line(v(2., -2.), v(10., 0.), 1.5, rim);
        line(v(10., 0.), v(3., 2.), 1.5, rim);
    }
    line(halo - vec2(0., 3.), halo + vec2(0., 3.), 1.5, PEARL);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_filter_uses_integer_origin_without_snapping_feet() {
        for zoom in [0.4, 0.95, 1.45, 2.] {
            for i in 0..128 {
                let center = vec2(619.37, 291.22) + vec2(0.32, 0.11) * i as f32;
                let mut pose = gait::idle_preview(Vec2::X * 160., Vec2::X, 0., i as f32 / 12.);
                let old = pose;
                pose.snap_torso(center, zoom);
                let origin = center
                    + (vec2(-BODY_SIZE.x * 0.5, BODY_Y) + pose.body + pose.texel_shift) * zoom;
                assert!((origin.round() - origin).abs().max_element() < 0.0001);
                assert!((pose.texel_shift * zoom).abs().max_element() <= 0.5001);
                assert_eq!(old.boots, pose.boots);
                assert!(
                    pose.shield.y - SHIELD_TOP
                        > BODY_Y + 21. * BODY_SIZE.y / 48. + pose.body.y + pose.texel_shift.y
                );
            }
        }
    }

    #[test]
    fn brace_keeps_the_original_hem_footwork_aim_and_visor_clearance() {
        for zoom in [0.40, 0.95, 1.45, 2.] {
            for i in 0..240 {
                let dir = Vec2::from_angle(TAU * i as f32 / 240.);
                let mut p = gait::idle_preview(dir * 160., -dir, i as f32 * 0.02, i as f32 / 9.);
                p.snap_torso(vec2(653.45, 309.3) + dir * 13., zoom);
                let before = p;
                for press in [-0.15, 0., 0.47, 0.78, 1.] {
                    let (offset, size, guard) = brace_geometry(&p, press, zoom);
                    assert!((offset.x + size.x * 0.5 - BODY_SIZE.x * 0.5).abs() < 0.001);
                    assert!((offset.y + size.y - BODY_SIZE.y * SPLIT).abs() < 0.001);
                    let chin = BODY_Y + p.body.y + p.texel_shift.y + offset.y + size.y * 21. / 34.;
                    assert!(guard.y - SHIELD_TOP > chin);
                    assert_eq!(p.boots, before.boots);
                    assert_eq!((p.hand, p.blade), (before.hand, before.blade));
                    if press == 0. {
                        assert_eq!(offset, Vec2::ZERO);
                        assert_eq!(guard, p.shield);
                    }
                    if press >= 0.78 {
                        assert!(offset.y * zoom >= 2.);
                    }
                }
            }
        }
    }

    #[test]
    fn mirrored_walk_keeps_guard_clear_of_every_head_pose() {
        // Lowest helmet pixel including lead outline and raised/lowered frames.
        let chin = BODY_Y + 21. * BODY_SIZE.y / 48.;
        for phase in 0..240 {
            let t = phase as f32 / 120.;
            let left = gait::idle_preview(-Vec2::X * 140., Vec2::X, t, 20. * t);
            let right = gait::idle_preview(Vec2::X * 140., -Vec2::X, t, 20. * t);
            assert!((left.body.y - right.body.y).abs() < 0.0001);
            assert!((left.shield.x + right.shield.x).abs() < 0.0001);
            assert!((left.shield.y - right.shield.y).abs() < 0.0001);
            for dir in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y, vec2(-1., 1.)] {
                for velocity in [dir * 140., Vec2::ZERO] {
                    let p = gait::idle_preview(velocity, dir, t, 20. * t);
                    assert!(p.shield.y - SHIELD_TOP > chin + p.body.y);
                    assert!(p.blade.is_finite());
                }
            }
        }
    }
}
