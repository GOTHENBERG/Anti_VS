use std::time::Duration;

pub const GAME_DURATION_SECS: f32 = 1020.0;
pub const SIM_TICKS_PER_SECOND: u32 = 20;
pub const FIXED_SIM_DT: f32 = 1.0 / SIM_TICKS_PER_SECOND as f32;
const SIM_TICK_MS: u32 = 1_000 / SIM_TICKS_PER_SECOND;
const SIM_TICK: Duration = Duration::from_millis(SIM_TICK_MS as u64);
const DEFAULT_CAP_TICKS: u32 = GAME_DURATION_SECS as u32 * SIM_TICKS_PER_SECOND;
const MAX_MATCH_MINUTES: u32 = 180;
pub const MAX_CAP_TICKS: u32 = MAX_MATCH_MINUTES * 60 * SIM_TICKS_PER_SECOND;

fn seconds_to_ticks(seconds: f32) -> u32 {
    (f64::from(seconds) * f64::from(SIM_TICKS_PER_SECOND)).round() as u32
}

pub fn ticks_to_seconds(ticks: u32) -> f32 {
    ticks as f32 / SIM_TICKS_PER_SECOND as f32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BossDecisionInterval(u32);

impl BossDecisionInterval {
    pub const DEFAULT: Self = Self(4);

    /// Preserve the training CLI's 50–200 ms range and nearest-tick rounding.
    pub fn from_millis(ms: f32) -> Self {
        if ms.is_nan() {
            return Self::DEFAULT;
        }
        Self(seconds_to_ticks((ms / 1_000.0).clamp(
            FIXED_SIM_DT,
            Self::DEFAULT.millis() as f32 / 1_000.0,
        )))
    }

    pub fn ticks(self) -> u32 {
        self.0
    }

    pub const fn millis(self) -> u32 {
        self.0 * SIM_TICK_MS
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchRules {
    cap_ticks: u32,
    boss_decision: BossDecisionInterval,
}

impl Default for MatchRules {
    fn default() -> Self {
        Self {
            cap_ticks: DEFAULT_CAP_TICKS,
            boss_decision: BossDecisionInterval::DEFAULT,
        }
    }
}

impl MatchRules {
    pub const DIRECTOR_DECISION_TICKS: u32 = 8;

    pub fn from_host_minutes(minutes: f32) -> Option<Self> {
        (1.0..=MAX_MATCH_MINUTES as f32)
            .contains(&minutes)
            .then(|| Self::with_cap_seconds(minutes * 60.0))
    }

    pub fn training(seconds: f32, boss_decision: BossDecisionInterval) -> Self {
        let cap = if seconds.is_finite() {
            seconds.max(30.0)
        } else {
            seconds
        };
        Self {
            boss_decision,
            ..Self::with_cap_seconds(cap)
        }
    }

    /// Also decodes the seconds field in protocol v2 snapshots. Rounds to the
    /// nearest tick, with exact positive half-ticks rounded up.
    pub fn with_cap_seconds(seconds: f32) -> Self {
        if seconds.is_finite() {
            Self {
                cap_ticks: seconds_to_ticks(seconds).clamp(1, MAX_CAP_TICKS),
                ..Self::default()
            }
        } else {
            Self::default()
        }
    }

    pub fn cap_ticks(self) -> u32 {
        self.cap_ticks
    }

    pub fn cap_seconds(self) -> f32 {
        ticks_to_seconds(self.cap_ticks)
    }

    pub fn boss_decision(self) -> BossDecisionInterval {
        self.boss_decision
    }

    pub fn director_decision_due(tick: u32) -> bool {
        tick > 0 && (tick - 1).is_multiple_of(Self::DIRECTOR_DECISION_TICKS)
    }
}

/// Window and host catch up by at most four ticks. A long frame discards all
/// time beyond the 200 ms budget, including any excess fractional remainder.
#[derive(Default)]
pub struct FrameTickAccumulator {
    pending: Duration,
}

impl FrameTickAccumulator {
    const MAX_TICKS_PER_FRAME: u32 = 4;
    const MAX_BACKLOG: Duration =
        Duration::from_millis((SIM_TICK_MS * Self::MAX_TICKS_PER_FRAME) as u64);

    pub fn advance_frame(&mut self, elapsed_secs: f32) -> u32 {
        if elapsed_secs.is_finite() && elapsed_secs > 0.0 {
            let elapsed =
                Duration::from_secs_f32(elapsed_secs.min(Self::MAX_BACKLOG.as_secs_f32()));
            self.pending = (self.pending + elapsed).min(Self::MAX_BACKLOG);
        }
        let ticks = (self.pending.as_nanos() / SIM_TICK.as_nanos()) as u32;
        self.pending -= SIM_TICK * ticks;
        ticks
    }

    /// Elapsed portion of a single fixed tick. Read-only render interpolation;
    /// consumers cannot change the tick count or advance the game clock.
    pub fn render_fraction(&self) -> f32 {
        self.pending.as_secs_f32() / SIM_TICK.as_secs_f32()
    }

    pub fn reset(&mut self) {
        self.pending = Duration::ZERO;
    }
}

/// HUD projection of authoritative ticks and cap.
#[derive(Debug, Clone)]
pub struct GameClock {
    elapsed_ticks: u32,
    cap_ticks: u32,
}

impl GameClock {
    pub fn from_world(world: &crate::ecs::world::World) -> Self {
        Self::from_ticks(world.simulation_tick, world.match_rules)
    }

    pub fn from_ticks(elapsed_ticks: u32, rules: MatchRules) -> Self {
        Self { elapsed_ticks, cap_ticks: rules.cap_ticks() }
    }

    pub fn sync(&mut self, world: &crate::ecs::world::World) {
        *self = Self::from_world(world);
    }

    pub fn time_remaining_secs(&self) -> f32 {
        ticks_to_seconds(self.cap_ticks.saturating_sub(self.elapsed_ticks))
    }

    pub fn remaining_display_seconds(&self) -> u32 {
        self.cap_ticks.saturating_sub(self.elapsed_ticks) / SIM_TICKS_PER_SECOND
    }

    pub fn elapsed_display_seconds(&self) -> u32 {
        self.elapsed_ticks / SIM_TICKS_PER_SECOND
    }

    pub fn formatted_elapsed(&self) -> String {
        let elapsed = self.elapsed_display_seconds();
        format!("{:02}:{:02}", elapsed / 60, elapsed % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displayed_seconds_follow_the_tick_and_stop_at_the_cap() {
        let mut clock = GameClock { elapsed_ticks: 0, cap_ticks: 60 * SIM_TICKS_PER_SECOND };
        for (tick, elapsed, remaining) in [(0, 0, 60), (1, 0, 59), (19, 0, 59), (20, 1, 59),
            (21, 1, 58), (1200, 60, 0), (1220, 61, 0), (0, 0, 60)] {
            clock.elapsed_ticks = tick;
            assert_eq!((clock.elapsed_display_seconds(), clock.remaining_display_seconds()), (elapsed, remaining));
        }
    }

    #[test]
    fn match_cap_uses_nearest_whole_tick_and_mode_limits() {
        for (seconds, ticks) in [(30.0, 600), (60.0, 1_200), (300.0, 6_000), (1020.0, 20_400)] {
            let rules = MatchRules::with_cap_seconds(seconds);
            assert_eq!(rules.cap_ticks(), ticks);
            assert_eq!(rules.cap_seconds(), seconds);
        }
        assert_eq!(MatchRules::with_cap_seconds(30.024).cap_ticks(), 600);
        assert_eq!(MatchRules::with_cap_seconds(30.026).cap_ticks(), 601);
        assert_eq!(MatchRules::with_cap_seconds(1.125).cap_ticks(), 23);
        assert_eq!(MatchRules::with_cap_seconds(-1.0).cap_ticks(), 1);
        assert_eq!(
            MatchRules::with_cap_seconds(f32::INFINITY),
            MatchRules::default()
        );
        assert_eq!(
            MatchRules::with_cap_seconds(f32::MAX).cap_seconds(),
            10_800.0
        );
        assert_eq!(MatchRules::from_host_minutes(f32::NAN), None);
        assert_eq!(MatchRules::from_host_minutes(0.5), None);
        assert_eq!(MatchRules::from_host_minutes(180.5), None);
        assert_eq!(
            MatchRules::from_host_minutes(1.0).unwrap().cap_seconds(),
            60.0
        );
        assert_eq!(
            MatchRules::from_host_minutes(180.0).unwrap().cap_seconds(),
            10_800.0
        );
        assert_eq!(
            MatchRules::training(1.0, BossDecisionInterval::DEFAULT).cap_seconds(),
            30.0
        );
        assert_eq!(
            MatchRules::training(f32::NAN, BossDecisionInterval::DEFAULT),
            MatchRules::default()
        );
    }

    #[test]
    fn decision_intervals_are_whole_ticks() {
        for (ms, ticks) in [(50, 1), (100, 2), (150, 3), (200, 4)] {
            let interval = BossDecisionInterval::from_millis(ms as f32);
            assert_eq!(interval.ticks(), ticks);
            assert_eq!(interval.millis(), ms);
        }
        assert_eq!(BossDecisionInterval::from_millis(-1.0).ticks(), 1);
        assert_eq!(BossDecisionInterval::from_millis(500.0).ticks(), 4);
        assert_eq!(BossDecisionInterval::from_millis(116.0).millis(), 100);
        assert_eq!(
            BossDecisionInterval::from_millis(f32::NAN),
            BossDecisionInterval::DEFAULT
        );
        assert_eq!(
            (0..=18)
                .filter(|tick| MatchRules::director_decision_due(*tick))
                .collect::<Vec<_>>(),
            [1, 9, 17]
        );
    }

    #[test]
    fn frame_budget_keeps_small_remainder_and_drops_backlog() {
        let mut clock = FrameTickAccumulator::default();
        assert_eq!(clock.advance_frame(0.031), 0);
        assert_eq!(clock.advance_frame(0.024), 1);
        assert_eq!(clock.advance_frame(0.0455), 1);
        assert_eq!(clock.advance_frame(2.0), 4);
        assert_eq!(clock.advance_frame(0.049), 0);
        assert_eq!(clock.advance_frame(f32::NAN), 0);
        assert_eq!(clock.advance_frame(0.0015), 1);
        clock.advance_frame(0.04);
        clock.reset();
        assert_eq!(clock.advance_frame(0.022), 0);
        assert_eq!(clock.advance_frame(0.03), 1);
    }
}
