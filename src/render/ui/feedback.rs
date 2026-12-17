//! Screen-space labels for both roles. One label per confirmed notice, never
//! inferred from the HP bar. The guest without notices gets no invented numbers.
use super::{GameFonts, RenderFrame};
use crate::window_presentation::{FloatKind, FloatingTextEntity};
use macroquad::prelude::*;

const ACCENTS: usize = 16;
const LIFETIME: f32 = 0.8;

#[derive(Clone, Copy, Debug)]
struct Pose {
    delta: Vec2,
    size: f32,
    alpha: f32,
    bold: bool,
}

fn pose(text: &FloatingTextEntity, accent: bool) -> Pose {
    let t = (1. - text.lifetime / LIFETIME).clamp(0., 1.);
    if text.kind == FloatKind::Label {
        return Pose {
            delta: Vec2::ZERO,
            size: 16. * text.scale,
            alpha: 1. - t,
            bold: false,
        };
    }
    let side = if text.lane & 1 == 0 { -1. } else { 1. };
    let row = f32::from((text.lane / 2) % 3);
    let fan = 1. - (1. - t).powi(3);
    let critical = text.kind == FloatKind::Critical;
    let bold = critical && accent;
    let shake = if bold && t < 0.16 {
        (t * 110.).sin() * 2. * (1. - t / 0.16)
    } else {
        0.
    };
    let x = side * (if critical { 34. } else { 17. } + (25. + 9. * row) * fan) + shake;
    let y = -18. * row - 55. * (1. - (1. - t).powi(2)) - 10. * t;
    let pop = if t < 0.08 {
        0.68 + t * 5.
    } else {
        1. + (0.16 - t).max(0.)
    };
    let fade = ((1. - t) / 0.38).clamp(0., 1.);
    Pose {
        delta: vec2(x, y),
        size: (16. * text.scale * pop).clamp(11., 28.),
        alpha: fade * fade * (3. - 2. * fade),
        bold,
    }
}

// Keep the center available for status tags, even just after a shield broke.
// Reserve the same strip throughout the arc, independent of skipped labels.
fn opening_lane(text: &FloatingTextEntity, delta: Vec2, half: f32, zoom: f32) -> Vec2 {
    if text.kind != FloatKind::BossDamage {
        return delta;
    }
    let extra = half + 22. + 11. * zoom;
    vec2(delta.x + extra.copysign(delta.x), delta.y)
}

fn above_or_beside(
    mut label: Vec2,
    half: f32,
    size: f32,
    boss: Vec2,
    zoom: f32,
    top: f32,
    side: f32,
) -> Vec2 {
    let clearance = 68. * zoom + 5.;
    if (label.x - boss.x).abs() < half + 23. * zoom + 2.
        && label.y > boss.y - clearance
        && label.y - size < boss.y + 32. * zoom
    {
        if boss.y - clearance - size >= top {
            label.y = boss.y - clearance;
        } else {
            // A small viewport may leave no gap between the head and the HUD.
            label.x = boss.x + side * (half + 25. * zoom + 4.);
        }
    }
    label
}

// If an arc later starts crossing a player, keep it on its original side
// rather than abruptly teleporting the baseline above the nameplate.
fn avoid_crossing(
    mut label: Vec2,
    anchor: Vec2,
    boss: Vec2,
    half: f32,
    size: f32,
    zoom: f32,
    side: f32,
) -> Vec2 {
    if label.y > boss.y - 68. * zoom - 5. && label.y - size < boss.y + 32. * zoom {
        let side = if (anchor.x - boss.x).abs() > 1. {
            (anchor.x - boss.x).signum()
        } else {
            side
        };
        let clearance = half + 23. * zoom + 2.;
        if (label.x - boss.x).abs() < clearance {
            label.x = boss.x + side * clearance;
        }
    }
    label
}

// Small, untyped notices (e.g. an absorbed strike) rise in their own lane
// from the original world point. Don't attach them to the moving boss or
// infer event types from their text. Reserve one extra step for the gait.
fn small_notice(base: Vec2, half: f32, size: f32, boss: Vec2, zoom: f32, top: f32) -> Vec2 {
    let mut p = base;
    if p.y >= top - 48. * zoom {
        p.y = (p.y - 72. * zoom - 8.).max(top + size);
    }
    above_or_beside(
        p,
        half + 9. * zoom,
        size,
        boss,
        zoom,
        top,
        (base.x - boss.x).signum(),
    )
}

fn duplicate_tag(text: &FloatingTextEntity, later: &[FloatingTextEntity]) -> bool {
    // Skip only a nearby, identical small label in the same short burst;
    // the latest one remains. Numbers and other label kinds never merge.
    later.iter().take(8).any(|other| {
        other.kind == FloatKind::Label
            && other.scale == text.scale
            && other.lifetime - text.lifetime <= 0.16
            && text.pos.distance_squared(other.pos) < 44. * 44.
            && other.text == text.text
    })
}

pub(crate) fn draw_floaters(
    frame: &RenderFrame<'_>,
    fonts: &GameFonts,
    camera: Vec2,
    zoom: f32,
    boss_ui: bool,
) {
    let screen = vec2(screen_width(), screen_height());
    let project = |p: Vec2| (p - camera) * zoom + screen * 0.5;
    let top = if boss_ui {
        super::boss::feedback_top(screen.x)
    } else {
        130. * super::HudViewport::director(screen).scale
    };
    let mut budget = ACCENTS;
    // The original label cap is 300. No extra allocation or new random calls per frame.
    for (index, text) in frame.effects.floating_texts.iter().enumerate() {
        let base = project(text.pos);
        if !base.is_finite()
            || base.x < -150.
            || base.x > screen.x + 150.
            || base.y < -60.
            || base.y > screen.y + 170.
        {
            continue;
        }
        let typed = text.kind != FloatKind::Label;
        let accent = typed && budget > 0;
        if accent {
            budget -= 1;
        }
        let pose = pose(text, accent);
        let half = fonts.measure_heading(&text.text, pose.size).width * 0.5;
        let side = if text.lane & 1 == 0 { -1. } else { 1. };
        let mut anchor = base;
        if !typed && text.scale <= 1. {
            if duplicate_tag(text, &frame.effects.floating_texts[index + 1..]) {
                continue;
            }
            let focus = project(frame.state.bosses.boss_pos[0]);
            anchor = small_notice(base, half, pose.size, focus, zoom, top);
            for boss in frame.state.bosses.others() {
                anchor = above_or_beside(
                    anchor,
                    half + 9. * zoom,
                    pose.size,
                    project(boss.boss_pos),
                    zoom,
                    top,
                    side,
                );
            }
        } else {
            for slot in 0..frame.state.bosses.len() {
                let boss = project(frame.state.bosses.boss_pos[slot]);
                if typed {
                    anchor = above_or_beside(anchor, half, 28., boss, zoom, top, side);
                } else if (base.x - boss.x).abs() <= half + 17. * zoom
                    && (base.y - boss.y).abs() <= 68. * zoom
                {
                    // The original nameplate clearance for Dash and other labels.
                    anchor.y = anchor.y.min(boss.y - 68. * zoom - pose.size * 0.2);
                }
            }
        }
        let mut pos = anchor + opening_lane(text, pose.delta, half, zoom);
        if typed {
            // Only visible labels are constrained; offscreen notices stay offscreen.
            if base.y >= top - 48. * zoom && base.y <= screen.y {
                pos.y = pos.y.max(top + pose.size + 2.);
            }
            // Stay outside the face even if the arc started below another player.
            for slot in 0..frame.state.bosses.len() {
                let boss = project(frame.state.bosses.boss_pos[slot]);
                pos = avoid_crossing(pos, anchor, boss, half, pose.size, zoom, side);
            }
        }
        let x = pos.x - half;
        let mut color = text.color;
        color.a *= pose.alpha;
        if accent {
            fonts.draw_heading(
                &text.text,
                x + 1.,
                pos.y + 1.,
                pose.size,
                Color::new(0.04, 0.025, 0.06, pose.alpha),
            );
        }
        if pose.bold {
            fonts.draw_heading(&text.text, x + 1., pos.y, pose.size, color);
        }
        fonts.draw_heading(&text.text, x, pos.y, pose.size, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(kind: FloatKind, lane: u8, lifetime: f32) -> FloatingTextEntity {
        FloatingTextEntity {
            kind,
            lane,
            lifetime,
            scale: 1.4,
            pos: Vec2::ZERO,
            vel: Vec2::ZERO,
            text: String::new(),
            color: WHITE,
        }
    }

    #[test]
    fn sequential_numbers_split_then_rise_and_fade_without_moving_labels() {
        let a = pose(&label(FloatKind::Damage, 0, 0.8), true);
        let b = pose(&label(FloatKind::Damage, 1, 0.8), true);
        assert!(a.delta.x < 0. && b.delta.x > 0.);
        let later = pose(&label(FloatKind::Damage, 0, 0.1), true);
        assert!(later.delta.x < a.delta.x && later.delta.y < a.delta.y);
        assert!(later.alpha < a.alpha);
        assert_eq!(pose(&label(FloatKind::Damage, 1, 0.), true).alpha, 0.);
        assert_eq!(
            pose(&label(FloatKind::Label, 1, 0.4), true).delta,
            Vec2::ZERO
        );
        assert!(!pose(&label(FloatKind::Damage, 1, 0.4), true).bold);
        assert!(pose(&label(FloatKind::Critical, 1, 0.4), true).bold);
        assert!(!pose(&label(FloatKind::Critical, 1, 0.4), false).bold);
        for step in 0..=80 {
            let p = pose(&label(FloatKind::Critical, 2, step as f32 / 100.), true);
            assert!((11.0..=28.0).contains(&p.size));
            assert!((0.0..=1.0).contains(&p.alpha));
        }
    }

    #[test]
    fn incoming_arc_stops_short_of_the_face_without_snapping_up_or_across() {
        let boss = vec2(640., 360.);
        let label = vec2(711., 310.);
        let p = avoid_crossing(label, vec2(775., 343.), boss, 51., 21., 1.45, -1.);
        assert_eq!(p.y, label.y);
        assert!(p.x > boss.x + 51. + 23. * 1.45);
    }

    #[test]
    fn incoming_numbers_clear_the_center_tag_on_both_sides() {
        for zoom in [0.4, 0.95, 1.45] {
            for lane in 0..6 {
                for i in 0..=48 {
                    let n = label(FloatKind::BossDamage, lane, 0.8 - i as f32 / 60.);
                    let delta = pose(&n, true).delta;
                    for half in [8., 16., 31.] {
                        let p = opening_lane(&n, delta, half, zoom);
                        assert!(p.x.abs() - half >= 38. + 10. * zoom);
                        assert_eq!(p.x.signum(), delta.x.signum());
                        assert_eq!(p.y, delta.y);
                        let other = label(FloatKind::Damage, lane, n.lifetime);
                        assert_eq!(opening_lane(&other, delta, half, zoom), delta);
                    }
                }
            }
        }
    }

    #[test]
    fn small_notices_also_leave_the_helm_and_hud_clear() {
        for (boss, top) in [(vec2(640., 360.), 130.), (vec2(320., 180.), 154.)] {
            for zoom in [0.4, 0.95, 1.45] {
                for x in [-10., 0., 10.] {
                    let p = small_notice(boss + vec2(x, -6.), 32., 16., boss, zoom, top);
                    assert!(p.y <= boss.y - 68. * zoom || (p.x - boss.x).abs() > 32. + 30. * zoom);
                    assert!(p.y >= top + 16.);
                }
                let other = boss + Vec2::X * 100.;
                assert_eq!(small_notice(other, 32., 16., boss, zoom, top).x, other.x);
            }
        }
    }

    #[test]
    fn only_duplicate_small_tags_in_a_burst_share_a_label() {
        let a = label(FloatKind::Label, 0, 0.70);
        let mut b = label(FloatKind::Label, 1, 0.80);
        let dup = |b: &FloatingTextEntity| duplicate_tag(&a, std::slice::from_ref(b));
        assert!(dup(&b));
        b.kind = FloatKind::Damage;
        assert!(!dup(&b));
        b.kind = FloatKind::Label;
        b.pos.x = 120.;
        assert!(!dup(&b));
        b.pos.x = 0.;
        b.text = "other".to_owned();
        assert!(!dup(&b));
    }

    #[test]
    fn both_zoom_extremes_keep_numbers_above_or_beside_the_face() {
        for (boss, top) in [(vec2(640., 360.), 130.), (vec2(320., 180.), 154.)] {
            for zoom in [0.25, 0.4, 0.95, 2.0] {
                let p = above_or_beside(boss, 55., 23., boss, zoom, top, -1.);
                assert!(p.y <= boss.y - 68. * zoom || boss.x - p.x > 55. + 23. * zoom);
            }
        }
    }
}
