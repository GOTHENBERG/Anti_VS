//! Presentation-only history for the single focused paladin. Text and color
//! use current health; interpolation is only applied to the colored geometry.
use crate::ecs::world::PlayerId;
use macroquad::prelude::*;

const FILL: f32 = 0.220;
const HOLD: f32 = 0.140;
const TRAIL: f32 = 0.340;
const FLASH: f32 = 0.145;
const MINT: u32 = 0x3cc596;
const AMBER: u32 = 0xf5ad47;
const CORAL: u32 = 0xe7525b;
const CREAM: u32 = 0xffe4b4;

fn tint(ratio: f32) -> u32 {
    if ratio <= 0.25 {
        CORAL
    } else if ratio <= 0.5 {
        AMBER
    } else {
        MINT
    }
}

fn approach(from: f32, to: f32, t: f32) -> f32 {
    to + (from - to) * (1. - t.clamp(0., 1.)).powi(5)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sample {
    target: f32,
    fill: f32,
    trail: f32,
    flash: f32,
    healing: bool,
}

impl Sample {
    fn direct(target: f32) -> Self {
        Self {
            target,
            fill: target,
            trail: target,
            ..Self::default()
        }
    }
}

#[derive(Default)]
pub(super) struct Vitals(Option<Track>);

struct Track {
    id: PlayerId,
    max: f32,
    last_time: f64,
    remaining: f32,
    target: f32,
    fill_from: f32,
    changed: f64,
    trail_from: f32,
    trail_start: f64,
    healing: bool,
    flash_start: Option<f64>,
}

impl Track {
    fn sample(&self, now: f64) -> Sample {
        let age = (now - self.changed) as f32;
        let fill = approach(self.fill_from, self.target, age / FILL);
        let trail = if self.healing {
            fill
        } else {
            let t = (now - self.trail_start) as f32 / TRAIL;
            approach(self.trail_from, self.target, t).max(fill)
        };
        let flash = self.flash_start.map_or(0., |start| {
            let age = (now - start) as f32;
            (1. - age / FLASH).clamp(0., 1.)
        });
        Sample {
            target: self.target,
            fill,
            trail,
            flash,
            healing: self.healing,
        }
    }
}

impl Vitals {
    fn observe(&mut self, id: PlayerId, hp: f32, max: f32, now: f64, remaining: f32) -> Sample {
        if !hp.is_finite() || !max.is_finite() || max <= 0. || hp <= 0. {
            self.0 = None;
            return Sample::default();
        }
        let target = (hp / max).clamp(0., 1.);
        if !now.is_finite() || !remaining.is_finite() {
            self.0 = None;
            return Sample::direct(target);
        }

        let Some(track) = self.0.as_mut().filter(|t| {
            t.id == id
                && t.max == max
                && (0.0..=0.25).contains(&(now - t.last_time))
                && (0.0..=0.21).contains(&(t.remaining - remaining))
        }) else {
            self.0 = Some(Track {
                id,
                max,
                last_time: now,
                remaining,
                target,
                fill_from: target,
                changed: now,
                trail_from: target,
                trail_start: now,
                healing: false,
                flash_start: None,
            });
            return Sample::direct(target);
        };
        track.last_time = now;
        track.remaining = remaining;
        if target != track.target {
            let previous = track.sample(now);
            let healing = target > track.target;
            // A heal cancels the old loss immediately, even in the middle of a hit.
            // During a burst the existing tail's hold does not restart on every tick.
            track.fill_from = if healing {
                previous.fill.min(track.target)
            } else {
                previous.fill.max(target)
            };
            track.trail_from = previous.trail.max(track.target);
            track.trail_start = if !healing && previous.trail > previous.target {
                track.trail_start.max(now)
            } else {
                now + f64::from(HOLD)
            };
            // All HP deltas affect the fill. Only the edge flash is rate-limited.
            let cooldown = if (target - track.target).abs() >= 0.08 {
                0.105
            } else {
                0.300
            };
            if track.healing != healing || track.flash_start.is_none_or(|at| now - at >= cooldown) {
                track.flash_start = Some(now);
            }
            track.target = target;
            track.changed = now;
            track.healing = healing;
        }
        track.sample(now)
    }

    pub(super) fn draw(&mut self, rect: Rect, id: PlayerId, hp: f32, max: f32, remaining: f32) {
        let sample = self.observe(id, hp, max, get_time(), remaining);
        let Rect { x, y, w, h } = rect;
        draw_rectangle(x, y, w, h, Color::from_hex(0x171322));
        if sample.trail > sample.fill {
            draw_rectangle(
                x + sample.fill * w,
                y,
                w * (sample.trail - sample.fill),
                h,
                Color::from_hex(CREAM),
            );
        }
        if sample.fill > 0. {
            draw_rectangle(
                x,
                y,
                w * sample.fill,
                h,
                Color::from_hex(tint(sample.target)),
            );
        }
        if sample.flash > 0. {
            let width = (1. + 2. * sample.flash).min(w);
            let at = (sample.fill * w - width / 2.).clamp(0., w - width);
            let mut glint = Color::from_hex(if sample.healing { 0xd1ffea } else { 0xfff6de });
            glint.a = sample.flash;
            draw_rectangle(x + at, y, width, h, glint);
        }
        draw_rectangle_lines(
            x,
            y,
            w,
            h,
            if h >= 20. { 2. } else { 1. },
            Color::from_hex(0xd3ad66),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_immediate_even_while_width_catches_up() {
        assert_eq!(
            [tint(0.25), tint(0.2501), tint(0.5), tint(0.5001)],
            [CORAL, AMBER, AMBER, MINT]
        );
        let mut v = Vitals::default();
        assert_eq!(v.observe(1, 100., 100., 0., 90.), Sample::direct(1.));
        let loss = v.observe(1, 25., 100., 0.02, 89.95);
        assert_eq!(loss.target, 0.25);
        assert_eq!(loss.fill, 1.);
        assert_eq!(loss.flash, 1.);
        let hold = v.observe(1, 25., 100., 0.15, 89.85);
        assert!(hold.fill < 0.3 && hold.fill > 0.25);
        assert_eq!(hold.trail, 1.);
        let fade = v.observe(1, 25., 100., 0.25, 89.75);
        assert_eq!(fade.fill, 0.25);
        assert!(fade.trail < 1. && fade.trail > 0.25);
        assert_eq!(fade.flash, 0.);
        v.observe(1, 25., 100., 0.4, 89.6);
        assert_eq!(v.observe(1, 25., 100., 0.51, 89.5), Sample::direct(0.25));
    }

    #[test]
    fn burst_keeps_first_deadline_healing_cancels_tail_ticks_are_limited() {
        let mut v = Vitals::default();
        v.observe(1, 100., 100., 0., 90.);
        v.observe(1, 80., 100., 0.05, 89.95);
        let second = v.observe(1, 79., 100., 0.12, 89.9);
        assert!(second.flash < 1.);
        let next = v.observe(1, 60., 100., 0.215, 89.8);
        assert_eq!(next.flash, 1.);
        assert!(next.trail < 1. && next.trail > next.fill);
        let healing = v.observe(1, 75., 100., 0.23, 89.8);
        assert!(healing.healing && healing.fill < 0.75);
        assert_eq!(healing.trail, healing.fill);
        let end = v.observe(1, 75., 100., 0.46, 89.6);
        assert_eq!(end.fill, 0.75);
        assert_eq!(end.flash, 0.);
    }

    #[test]
    fn identity_max_clock_gap_death_and_revival_never_replay_a_hit() {
        let mut v = Vitals::default();
        v.observe(1, 100., 100., 0., 80.);
        v.observe(1, 70., 100., 0.1, 79.9);
        for (id, hp, max, now, rem) in [
            (2, 25., 100., 0.12, 79.9),
            (2, 20., 200., 0.13, 79.9),
            (2, 15., 200., 0.15, 90.),
            (2, 14., 200., 0.13, 90.),
            (2, 13., 200., 0.5, 89.95),
            (2, 12., 200., 0.55, 89.),
            (2, 0., 200., 0.6, 89.),
            (2, 90., 200., 0.65, 89.),
        ] {
            assert_eq!(v.observe(id, hp, max, now, rem), Sample::direct(hp / max));
        }
        assert_eq!(v.observe(2, f32::NAN, 200., 0.7, 89.), Sample::default());
        assert_eq!(v.observe(2, 5., 200., 0.75, 89.), Sample::direct(0.025));
        assert_eq!(v.observe(2, 5., 0., 0.8, 89.), Sample::default());
    }
}
