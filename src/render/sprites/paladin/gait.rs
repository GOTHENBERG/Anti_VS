//! One presentation sample per visible frame, not a second clock or a predictor.
//! The server/offline game steps every 50 ms. Blend only the last completed
//! interval; guests already have a sampled position from ClientProjection.
use super::*;
use crate::window_presentation::LocalDrawPose;
use crate::ecs::{
    bosses::BossRef,
    world::{BossRoster, MAX_BOSSES},
};

const STRIDE: f32 = 38.;
const RELOCATE: f32 = 48.;

#[derive(Default, Clone, Copy)]
struct Step {
    anchor: Option<Vec2>,
    phase: f32,    // cycles; runs backwards for leftward travel
    effort: f32,   // eased start / stop
    side: f32,     // continuous side for worn items
    facing: f32,   // discrete target, with a dead zone around vertical
    heading: Vec2, // direction of the prop, independent of physics/aim
    axis: Vec2,    // travel in the local, unreflected walk cycle
    seconds: f32,
}

#[derive(Default)]
pub(crate) struct WalkCycles {
    before: [Option<Vec2>; MAX_BOSSES + 1],
    steps: [Step; MAX_BOSSES + 1],
}

fn approach(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from).clamp(-amount, amount)
}

fn direction(v: Vec2, facing: Vec2) -> Vec2 {
    if v.length_squared() > 4. {
        v.normalize()
    } else if facing.length_squared() > 0.05 {
        facing.normalize()
    } else {
        Vec2::X
    }
}

fn front(dir: Vec2, last: f32) -> f32 {
    if dir.x.abs() > 0.18 {
        dir.x.signum()
    } else if last != 0. {
        last
    } else {
        1.
    }
}

impl WalkCycles {
    /// Called before *each* authoritative tick, including catch-up ticks.
    pub(crate) fn before_tick(&mut self, actors: &BossRoster) {
        self.before.fill(None);
        for p in actors.iter() {
            if p.boss_health.is_alive() {
                self.before[usize::from(p.id)] = Some(p.boss_pos);
            }
        }
    }

    pub(crate) fn present(
        &mut self,
        actors: &BossRoster,
        alpha: Option<f32>,
        dt: f32,
        running: bool,
    ) {
        self.present_with_pose(actors, LocalDrawPose::default(), alpha, dt, running);
    }

    pub(crate) fn present_with_pose(
        &mut self,
        actors: &BossRoster,
        local_draw: LocalDrawPose,
        alpha: Option<f32>,
        dt: f32,
        running: bool,
    ) {
        let mut active = [false; MAX_BOSSES + 1];
        for (slot, p) in actors.iter().enumerate() {
            let i = usize::from(p.id);
            if !p.boss_health.is_alive() {
                continue;
            }
            active[i] = true;
            let step = &mut self.steps[i];
            if !running && step.anchor.is_some() {
                // The accumulator restarts at zero. On resume interpolate
                // from this held point, not from the beginning of the tick.
                self.before[i] = step.anchor;
                continue;
            }
            let from = self.before[i].zip(alpha);
            let raw = local_draw.at(slot, p.boss_pos);
            let delta = from.map_or(Vec2::ZERO, |(a, _)| raw - a);
            // A dash resets velocity, including a short dash against a wall.
            // Blend commanded locomotion only, not warps, deaths or revives.
            let moving = p.boss_vel.length_squared() > 4.;
            let warp = delta.length_squared() > RELOCATE * RELOCATE
                || (!moving && delta.length_squared() > 0.01);
            let pos = match from {
                Some((a, fraction)) if !warp && moving => {
                    a.lerp(raw, fraction.clamp(0., 1.))
                }
                _ => raw,
            };
            let walking = moving
                && !warp
                && match from {
                    Some(_) => delta.length_squared() > 0.001,
                    None => true,
                };
            let dir = direction(p.boss_vel, p.boss_facing);
            step.sample(pos, dir, walking, dt, warp);
        }
        for (i, is_active) in active.iter().enumerate() {
            if !is_active {
                self.steps[i] = Step::default();
            }
        }
        if alpha.is_none() {
            self.before.fill(None);
        }
    }

    pub(super) fn anchor(&self, id: u8, raw: Vec2) -> Vec2 {
        self.steps[usize::from(id)].anchor.unwrap_or(raw)
    }
}

impl Step {
    fn sample(&mut self, pos: Vec2, dir: Vec2, moving: bool, dt: f32, warp: bool) {
        let delta = self.anchor.map_or(Vec2::ZERO, |last| pos - last);
        let stride = delta.length();
        let dt = dt.clamp(0., 0.1);
        let fresh = self.anchor.is_none() || warp || stride > RELOCATE;
        let face = front(dir, self.facing);
        if fresh {
            *self = Self {
                facing: face,
                side: face,
                heading: dir,
                axis: dir * face,
                ..Self::default()
            };
        }
        self.anchor = Some(pos);
        self.seconds = (self.seconds + dt) % 32.;
        self.facing = face;
        self.side = approach(self.side, face, 16. * dt);
        let angle = self.heading.perp_dot(dir).atan2(self.heading.dot(dir));
        self.heading = Vec2::from_angle(angle.clamp(-21. * dt, 21. * dt))
            .rotate(self.heading)
            .normalize_or_zero();
        if moving && !fresh {
            // On a reversal the last displayed fraction may still be
            // travelling the opposite way from this tick's input.
            let sign = if delta.dot(dir) < 0. { -face } else { face };
            self.phase = (self.phase + sign * stride / STRIDE).rem_euclid(1.);
            self.axis = self.axis.lerp(dir * face, 1. - (-26. * dt).exp());
        }
        self.effort = approach(self.effort, if moving { 1. } else { 0. }, dt * 9.);
        if self.effort == 0. {
            self.phase = 0.;
        }
    }

    // For half a cycle a planted foot moves backwards at the exact speed
    // of the body. The other foot lifts, passes and lands without a hard cut.
    fn boot(&self, leg: f32) -> Vec2 {
        let t = (self.phase + if leg > 0. { 0. } else { 0.5 }).fract();
        let u = (t * 2. - 1.).max(0.);
        let x = if t <= 0.5 {
            STRIDE * (0.25 - t)
        } else {
            STRIDE * (0.5 * u * u * (3. - 2. * u) - 0.25)
        };
        let swing = 16. * u * u * (1. - u) * (1. - u);
        let rest = vec2(leg * 6.25, 22.5);
        let foot = vec2(
            leg * (6.25 - 4.85 * self.axis.x) + self.axis.x * x,
            22.5 + self.axis.y * x * 0.28 - 5.1 * swing,
        );
        rest.lerp(foot, self.effort)
    }

    fn pose(&self) -> Pose {
        let effort = self.effort;
        let side = self.side;
        let swing = (self.phase * TAU).cos();
        let breath = (self.seconds * TAU * 0.5).sin();
        let lift = 0.48 * breath * (1. - effort) + (swing * swing - 0.5) * 1.32 * effort;
        let sway = swing * 1.75 * effort * side;
        let mirror = if side < 0. { -1. } else { 1. };
        Pose {
            side,
            mirror,
            effort,
            body: vec2(1.55 * effort * side, lift),
            texel_shift: Vec2::ZERO,
            shield: vec2(-10.5 * side - sway, 3. + lift),
            hand: vec2(12.5 * side + sway, 1.5 + lift),
            blade: (self.heading + vec2(0., -0.28 + sway * 0.04)).normalize_or_zero(),
            flutter: 1.1 * breath * (1. - effort) + swing * 2.55 * effort,
            boots: [self.boot(-1.), self.boot(1.)],
        }
    }
}

#[derive(Default, Clone, Copy)]
pub(crate) struct Player {
    pub(crate) at: Vec2,
    pub(crate) pose: Pose,
}

pub(super) fn idle_preview(v: Vec2, facing: Vec2, time: f32, phase: f32) -> Pose {
    let dir = direction(v, facing);
    let side = front(dir, 1.);
    Step {
        side,
        facing: side,
        heading: dir,
        axis: dir * side,
        seconds: time,
        phase: (phase * 0.25 * side).rem_euclid(1.),
        effort: if v.length_squared() > 4. { 1. } else { 0. },
        ..Step::default()
    }
    .pose()
}

pub(crate) struct Players([Player; MAX_BOSSES]);
impl std::ops::Index<usize> for Players {
    type Output = Player;
    fn index(&self, slot: usize) -> &Self::Output {
        &self.0[slot]
    }
}
impl Players {
    fn actor_at(p: BossRef<'_>, slot: usize, local_draw: LocalDrawPose, walks: Option<&WalkCycles>) -> Vec2 {
        let raw = local_draw.at(slot, p.boss_pos);
        walks.map_or(raw, |w| w.anchor(p.id, raw))
    }

    pub(crate) fn new(
        actors: &BossRoster,
        local_draw: LocalDrawPose,
        walks: Option<&WalkCycles>,
        time: f32,
        camera: Vec2,
        zoom: f32,
    ) -> Self {
        let sample = |slot, p: BossRef<'_>| {
            let step = walks
                .map(|w| &w.steps[usize::from(p.id)])
                .filter(|step| step.anchor.is_some());
            Player {
                at: Self::actor_at(p, slot, local_draw, walks),
                pose: step.map_or_else(
                    || idle_preview(p.boss_vel, p.boss_facing, time, time * 640. / STRIDE),
                    Step::pose,
                ),
            }
        };
        let mut rows = [Player::default(); MAX_BOSSES];
        for (slot, p) in actors.iter().enumerate() {
            let mut player = sample(slot, p);
            // Only the nearest-filtered piece must land on a stable texel
            // footprint. Keep the interpolated feet, sort key and props exact.
            let screen = (player.at - camera) * zoom + vec2(screen_width(), screen_height()) * 0.5;
            player.pose.snap_torso(screen, zoom);
            rows[slot] = player;
        }
        Self(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::world::BossPlayerState;

    fn boss(x: f32) -> BossRoster {
        BossRoster::from_players(vec![BossPlayerState::new(1, Vec2::X * x, "", 0)]).unwrap()
    }

    #[test]
    fn frame_pose_preserves_sampled_walk_anchor_priority_and_remote_rows() {
        let bits = |p: Vec2| [p.x.to_bits(), p.y.to_bits()];
        let a = BossRoster::from_players(vec![
            BossPlayerState::new(4, Vec2::X * 80., "local", 0),
            BossPlayerState::new(1, Vec2::Y * 50., "other", 0),
        ]).unwrap();
        let first = LocalDrawPose(Some(Vec2::X * 96.));
        let second = LocalDrawPose(Some(Vec2::X * 100.));
        let mut walk = WalkCycles::default();
        assert_eq!(bits(Players::actor_at(a.row(0), 0, first, None)), bits(Vec2::X * 96.));
        assert_eq!(bits(Players::actor_at(a.row(1), 1, first, None)), bits(Vec2::Y * 50.));
        walk.present_with_pose(&a, first, None, 0.016, true);
        walk.present_with_pose(&a, second, None, 0.016, false);
        // Paused gait keeps its anchor. Raw labels still see the current draw position.
        assert_eq!(bits(Players::actor_at(a.row(0), 0, second, Some(&walk))), bits(Vec2::X * 96.));
        assert_eq!(bits(second.at(0, a.boss_pos[0])), bits(Vec2::X * 100.));
        assert_eq!(bits(a.boss_pos[0]), bits(Vec2::X * 80.));
        assert_eq!(bits(Players::actor_at(a.row(1), 1, second, Some(&walk))), bits(Vec2::Y * 50.));
    }

    #[test]
    fn sampled_translation_tracks_the_real_clock_without_predicting_or_moving_world() {
        use crate::core::time::FrameTickAccumulator;
        for fps in [30u32, 60, 120, 144] {
            let mut tracked = WalkCycles::default();
            let mut actor = boss(0.);
            let mut clock = FrameTickAccumulator::default();
            let dt = 1. / fps as f32;
            for frame in 1..=2 * fps {
                for _ in 0..clock.advance_frame(dt) {
                    tracked.before_tick(&actor);
                    actor.boss_vel[0] = Vec2::X * 160.;
                    actor.boss_pos[0].x += 8.;
                }
                let raw = actor.boss_pos[0];
                tracked.present(&actor, Some(clock.render_fraction()), dt, true);
                let shown = tracked.anchor(1, raw);
                assert_eq!(actor.boss_pos[0], raw);
                assert!((shown.x - (160. * (frame as f32 * dt - 0.05)).max(0.)).abs() < 0.001);
                assert!(shown.x <= raw.x && (raw.x - shown.x) <= 8.001);
            }
        }
    }

    #[test]
    fn dash_pause_stops_warps_and_already_interpolated_guests_are_not_replayed() {
        let mut w = WalkCycles::default();
        let mut a = boss(0.);
        a.boss_vel[0] = Vec2::X * 160.;
        for _ in 0..3 {
            w.before_tick(&a);
            a.boss_pos[0].x += 8.;
        }
        w.present(&a, Some(0.5), 0.016, true);
        assert_eq!(w.anchor(1, Vec2::ZERO).x, 20.);
        let phase = w.steps[1].phase;
        w.present(&a, Some(0.), 0.1, false);
        assert_eq!(w.anchor(1, Vec2::ZERO).x, 20.);
        assert_eq!(w.steps[1].phase, phase);
        w.present(&a, Some(0.5), 0.025, true);
        assert_eq!(w.anchor(1, Vec2::ZERO).x, 22.);
        w.before_tick(&a);
        a.boss_pos[0].x += 12.;
        a.boss_vel[0] = Vec2::ZERO;
        w.present(&a, Some(0.), 0.016, true);
        assert_eq!(w.anchor(1, Vec2::ZERO).x, 36.);
        w.before_tick(&a);
        a.boss_pos[0].x += 180.;
        a.boss_vel[0] = Vec2::X * 160.;
        w.present(&a, Some(0.2), 0.016, true);
        assert_eq!(w.anchor(1, Vec2::ZERO).x, 216.);
        a.boss_pos[0].x = 217.;
        w.present(&a, None, 0.016, true);
        assert_eq!(w.anchor(1, Vec2::ZERO).x, 217.);
    }

    #[test]
    fn near_the_turn_foot_phase_tracks_shown_motion_not_the_new_target() {
        let mut s = Step::default();
        s.sample(Vec2::ZERO, Vec2::X, true, 1. / 60., false);
        s.sample(vec2(2., 0.), -Vec2::X, true, 1. / 60., false);
        assert!((s.phase * STRIDE - 2.).abs() < 0.001);
        s.sample(vec2(1., 0.), -Vec2::X, true, 1. / 60., false);
        assert!((s.phase * STRIDE - 1.).abs() < 0.001);
    }

    #[test]
    fn plant_is_stationary_and_both_boots_move() {
        for leg in [-1., 1.] {
            let mut s = Step {
                axis: Vec2::X,
                effort: 1.,
                ..Default::default()
            };
            for i in 0..=50 {
                let phase = i as f32 / 100.;
                s.phase = phase + if leg < 0. { 0.5 } else { 0. };
                let boot = s.boot(leg);
                assert!((boot.y - 22.5).abs() < 0.001);
                assert!((boot.x + phase * STRIDE - (leg * 1.4 + STRIDE * 0.25)).abs() < 0.001);
            }
            s.phase = if leg < 0. { 0.25 } else { 0.75 };
            assert!(s.boot(leg).y < 18.);
        }
    }

    #[test]
    fn vertical_input_keeps_the_previous_side_and_a_reversal_is_not_a_pop() {
        let mut s = Step::default();
        s.sample(Vec2::ZERO, -Vec2::X, true, 0.016, false);
        for i in 0..8 {
            s.sample(
                vec2(0., i as f32),
                vec2(0.03, 1.).normalize(),
                true,
                1. / 60.,
                false,
            );
            assert_eq!(s.side, -1.);
        }
        let mut last = s.pose();
        for i in 0..12 {
            s.sample(vec2(i as f32, 8.), Vec2::X, true, 1. / 60., false);
            let p = s.pose();
            assert!((p.shield - last.shield).length() < 4.);
            assert!(p.shield.y - SHIELD_TOP > BODY_Y + 21. * BODY_SIZE.y / 48. + p.body.y);
            assert!(p.blade.is_finite());
            last = p;
        }
        assert_eq!(s.side, 1.);
    }
}
