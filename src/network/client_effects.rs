use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use macroquad::prelude::Vec2;

use super::snapshot_v1::MAX_LIGHTNING_ARCS;
use crate::core::time::FIXED_SIM_DT;
use crate::ecs::world::{BossRoster, DEATH_RAY_LIFETIME, LIGHTNING_ARC_LIFETIME, PlayerId};
use crate::window_presentation::{PresentationState};
use crate::protocol::commands::NetVec2;

// At most six live host ticks fit in a trace's lifetime. Keep a fixed bound
// even if snapshots at one tick report more distinct traces than expected.
const MAX_TRACES: usize = (MAX_LIGHTNING_ARCS + crate::ecs::world::MAX_BOSSES) * 6;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Trace {
    expires_tick: u32,
    boss: Option<PlayerId>,
    start: [u32; 2],
    end: [u32; 2],
}

type Segment = (Vec2, Vec2, f32);

impl Trace {
    fn segment(self, remaining: Duration) -> Segment {
        let point = |[x, y]: [u32; 2]| Vec2::new(f32::from_bits(x), f32::from_bits(y));
        (point(self.start), point(self.end), remaining.as_secs_f32())
    }
}

/// V1 carries remaining seconds for fixed endpoints. The host expiry tick
/// distinguishes a later cast along the same path from another sample of this cast.
#[derive(Default)]
pub(super) struct ClientEffects {
    tick: u32,
    // Keep wall-clock expirations until the host tick passes them, including
    // through pause or delayed delivery. A repeat can shorten an expiry.
    deadlines: BTreeMap<Trace, Instant>,
}

impl ClientEffects {
    pub fn accept(
        &mut self,
        tick: u32,
        received: Instant,
        arcs: impl IntoIterator<Item = (NetVec2, NetVec2, f32)>,
        bosses: &BossRoster,
    ) {
        if tick < self.tick {
            return;
        }
        self.tick = tick;
        while self
            .deadlines
            .first_key_value()
            .is_some_and(|(trace, _)| trace.expires_tick <= tick)
        {
            self.deadlines.pop_first();
        }
        for (start, end, remaining) in arcs {
            self.observe(
                None,
                start.into(),
                end.into(),
                remaining.min(LIGHTNING_ARC_LIFETIME),
                received,
            );
        }
        for boss in bosses.iter() {
            if let Some((start, end, remaining)) = boss.death_ray_active {
                self.observe(
                    Some(boss.id),
                    start,
                    end,
                    remaining.min(DEATH_RAY_LIFETIME),
                    received,
                );
            }
        }
    }

    fn observe(
        &mut self,
        boss: Option<PlayerId>,
        start: Vec2,
        end: Vec2,
        seconds: f32,
        received: Instant,
    ) {
        if !seconds.is_finite() || seconds <= FIXED_SIM_DT * 0.0001 {
            return;
        }
        // Timer subtraction uses f32 on the host. Recover the exclusive end
        // tick without rounding an exact boundary one tick up.
        let ticks_left = (seconds / FIXED_SIM_DT - 0.0001).ceil().max(1.0) as u32;
        let bits = |point: Vec2| point.to_array().map(|x| (x + 0.0).to_bits());
        let trace = Trace {
            expires_tick: self.tick + ticks_left,
            boss,
            start: bits(start),
            end: bits(end),
        };
        let deadline = received + Duration::from_secs_f32(seconds);
        if let Some(previous) = self.deadlines.get_mut(&trace) {
            *previous = (*previous).min(deadline);
        } else if self.deadlines.len() < MAX_TRACES {
            self.deadlines.insert(trace, deadline);
        }
    }

    pub fn sample(
        &self,
        now: Instant,
        bosses: &mut BossRoster,
        presentation: &mut PresentationState,
    ) {
        let remaining = |end: Instant| {
            end.checked_duration_since(now)
                .filter(|left| !left.is_zero())
        };
        for boss in bosses.iter_mut() {
            *boss.death_ray_active = None;
        }
        presentation.replace_replicated_arcs(self.deadlines.iter().filter_map(|(&trace, &end)| {
            match trace.boss {
                None => remaining(end).map(|duration| trace.segment(duration)),
                Some(id) => {
                    // Iteration is by host expiry, so the newest cast wins for a Boss.
                    if let Some(index) = bosses.index_of(id) {
                        bosses.death_ray_active[index] =
                            remaining(end).map(|duration| trace.segment(duration));
                    }
                    None
                }
            }
        }));
    }
}
