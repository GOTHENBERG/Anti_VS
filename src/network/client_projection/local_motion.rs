//! Presentation-only motion for the locally controlled keyboard Boss.
//! Nothing here is encoded on the wire or sent to the simulation.
use macroquad::prelude::Vec2;
use std::time::{Duration, Instant};

const HORIZON: Duration = Duration::from_millis(150);
const CORRECTION: f32 = 0.080;
const MAX_LEAD: f32 = 24.0;
const MAX_CORRECTION: f32 = 32.0;

#[derive(Clone, Copy)]
struct Sample {
    received: Instant,
    last: Instant,
    anchor: Vec2,
    lead: Vec2,
    offset: Vec2,
    speed: f32,
    enabled: bool,
}

#[derive(Default)]
pub(super) struct LocalMotion(Option<Sample>);

impl LocalMotion {
    pub(super) fn observe(&mut self, pos: Vec2, speed: f32, received: Instant, now: Instant, continuous: bool, enabled: bool) {
        let prior = self.0.filter(|s| s.enabled && continuous && enabled
            && now.saturating_duration_since(s.received) <= HORIZON);
        let offset = prior.map_or(Vec2::ZERO, |s| {
            let correction = s.position(now) - pos;
            if correction.length_squared() <= MAX_CORRECTION * MAX_CORRECTION { correction } else { Vec2::ZERO }
        });
        self.0 = Some(Sample { received, last: now, anchor: pos, lead: Vec2::ZERO, offset,
            speed: if speed.is_finite() { speed.max(0.0) } else { 0.0 }, enabled });
    }

    pub(super) fn present(&mut self, now: Instant, direction: Vec2, active: bool) -> Option<Vec2> {
        let s = self.0.as_mut()?;
        if !active || !s.enabled {
            s.last = now; s.lead = Vec2::ZERO; s.offset = Vec2::ZERO;
            return None;
        }
        let end = now.min(s.received + HORIZON);
        let dt = end.saturating_duration_since(s.last).as_secs_f32();
        s.last = now;
        if direction.is_finite() {
            s.lead = (s.lead + direction.clamp_length_max(1.0) * s.speed * dt).clamp_length_max(MAX_LEAD);
        }
        Some(s.position(now))
    }
}

impl Sample {
    fn position(&self, now: Instant) -> Vec2 {
        let age = now.saturating_duration_since(self.received).as_secs_f32();
        // Lost input is never authoritative: after 150 ms stop extrapolating,
        // then fade the unconfirmed displacement back to the host position.
        let expiry = (1.0 - (age - HORIZON.as_secs_f32()).max(0.0) / CORRECTION).clamp(0.0, 1.0);
        self.anchor + (self.lead + self.offset * (1.0 - age / CORRECTION).clamp(0.0, 1.0))
            .clamp_length_max(MAX_LEAD) * expiry
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(t: Instant, ms: u64) -> Instant { t + Duration::from_millis(ms) }
    #[test] fn input_responds_before_the_next_host_snapshot_and_is_bounded() {
        let mut m = LocalMotion::default(); let t = Instant::now(); let p = Vec2::splat(500.);
        m.observe(p, 160., t, t, false, true);
        assert!(m.present(at(t, 10), Vec2::X, true).unwrap().x > 501.);
        assert_eq!(m.present(at(t, 150), Vec2::X, true), Some(p + Vec2::X * 24.));
        assert_eq!(m.present(at(t, 250), Vec2::X, true), Some(p));
    }
    #[test] fn discontinuities_and_pause_cancel_speculation() {
        let mut m = LocalMotion::default(); let t = Instant::now(); let p = Vec2::splat(500.);
        m.observe(p, 160., t, t, false, true);
        m.present(at(t, 40), Vec2::X, true);
        m.observe(p, 160., at(t, 40), at(t, 40), true, false);
        assert_eq!(m.present(at(t, 60), Vec2::X, true), None);
        m.observe(p * 2., 160., at(t, 80), at(t, 80), false, true);
        assert_eq!(m.present(at(t, 80), Vec2::ZERO, true), Some(p * 2.));
    }
    #[test] fn corrections_are_smoothed_but_not_permanent() {
        let mut m = LocalMotion::default(); let t = Instant::now(); let p = Vec2::splat(500.);
        m.observe(p, 160., t, t, false, true);
        let before=m.present(at(t, 50), Vec2::X, true).unwrap();
        m.observe(p, 160., at(t, 50), at(t, 50), true, true);
        assert_eq!(m.present(at(t, 50), Vec2::ZERO, true), Some(before));
        assert_eq!(m.present(at(t, 140), Vec2::ZERO, true), Some(p));
    }
}
