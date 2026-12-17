//! The shared playfield geometry is also used for a read-only preview of
//! ordinary movement. It changes no actor, input, cooldown or projectile.
use crate::{
    content::structures::STRUCTURE_WALL,
    core::{
        MAP_HEIGHT, MAP_WIDTH,
        math::calculate_lead_target,
        time::{FIXED_SIM_DT, SIM_TICKS_PER_SECOND},
    },
    ecs::structures::StructureTable,
};
use glam::Vec2;

const ARENA_INSET: f32 = 35.;
const BOSS_WALL_RADIUS: f32 = 18.; // Not the separate 24-unit damage body.
pub(super) const CAST_LIFETIME: f32 = 2.5;
const COUNT: usize = (CAST_LIFETIME * SIM_TICKS_PER_SECOND as f32) as usize;

#[inline]
pub(super) fn inside_arena(pos: Vec2) -> Vec2 {
    Vec2::new(
        pos.x.clamp(ARENA_INSET, MAP_WIDTH - ARENA_INSET),
        pos.y.clamp(ARENA_INSET, MAP_HEIGHT - ARENA_INSET),
    )
}

/// Same one-pass circle separation and center epsilon as live movement.
/// The primary actor also removes inward velocity; co-op only moves the center.
#[inline]
pub(super) fn separate(pos: Vec2, center: Vec2, radius: f32) -> Option<(Vec2, Vec2)> {
    let delta = pos - center;
    let d2 = delta.length_squared();
    let clearance = BOSS_WALL_RADIUS + radius;
    if d2 < clearance * clearance && d2 > 0.001 {
        let normal = delta / d2.sqrt();
        Some((center + normal * clearance, normal))
    } else {
        None
    }
}

/// Preserve packed slot order for wall separation; other structure kinds never
/// need their health, radius or position read for this operation.
pub(super) fn living_wall_slots(structures: &StructureTable) -> impl Iterator<Item = usize> + '_ {
    structures.structure_type.iter().enumerate().filter_map(|(slot, &kind)| {
        (kind == STRUCTURE_WALL && structures.health[slot].is_alive()).then_some(slot)
    })
}

/// One preview per targeted player in this volley, never across ticks.
/// None keeps the existing open-space calculation bit-for-bit.
pub(super) struct WalkPreview {
    points: [Vec2; COUNT],
    first_change: usize,
    stationary: bool,
}

impl WalkPreview {
    pub(super) fn sample(pos: Vec2, intent: Vec2, structures: &StructureTable) -> Option<Self> {
        let end = pos + intent * CAST_LIFETIME;
        // A small ordered shortlist, once per player. Keep a safety band
        // outside the walking range and a conservative one-unit f32 margin.
        // Unusual wall stacks can push us out of that band: in that case
        // replay the step from its start with the full table, in live order.
        let band = intent.length() * CAST_LIFETIME + 48.;
        let mut slots = [0usize; 24];
        let mut used = 0;
        let mut full = false;
        for i in living_wall_slots(structures) {
            if structures.pos[i].distance_squared(pos)
                > (band + 1. + structures.radius[i] + BOSS_WALL_RADIUS).powi(2)
            {
                continue;
            }
            if used == slots.len() {
                full = true;
                break;
            }
            slots[used] = i;
            used += 1;
        }
        if used == 0 && inside_arena(pos) == pos && inside_arena(end) == end {
            return None;
        }

        let mut trace = Self {
            points: [pos; COUNT],
            first_change: COUNT,
            stationary: false,
        };
        let mut at = pos;
        for (k, point) in trace.points.iter_mut().enumerate() {
            // Cast follows the current command and boundary clamp. The wall
            // pass still runs later THIS tick, before combat. On subsequent
            // ticks repeat held intent, not the previously clipped velocity.
            let elapsed = k as f32 * FIXED_SIM_DT;
            let raw = if k == 0 {
                at
            } else {
                at + intent * FIXED_SIM_DT
            };
            at = inside_arena(raw);
            if !full && at.distance_squared(pos) > band * band {
                full = true;
            }
            if !full {
                for &i in &slots[..used] {
                    if k > 0 && structures.lifetime[i] <= elapsed {
                        continue;
                    }
                    if let Some((next, _)) = separate(at, structures.pos[i], structures.radius[i]) {
                        at = next;
                        if at.distance_squared(pos) > band * band {
                            full = true;
                            break;
                        }
                    }
                }
            }
            if full {
                at = inside_arena(raw);
                for i in living_wall_slots(structures) {
                    if k > 0 && structures.lifetime[i] <= elapsed {
                        continue;
                    }
                    if let Some((next, _)) = separate(at, structures.pos[i], structures.radius[i]) {
                        at = next;
                    }
                }
            }
            if raw != at {
                trace.first_change = trace.first_change.min(k);
            }
            *point = at;
        }
        trace.stationary = trace.points.iter().all(|&p| p == trace.points[0]);
        (trace.first_change < COUNT).then_some(trace)
    }

    // Keep the game's usual lead whenever the constraint would be reached
    // only after the ordinary cast. For constrained motion sample a position
    // from the game ticks, not a straight segment through a barricade.
    pub(super) fn direction(&self, origin: Vec2, pos: Vec2, intent: Vec2, speed: f32) -> Vec2 {
        if self.stationary {
            return (self.points[0] - origin).normalize_or_zero();
        }
        if self.first_change > 0
            && let Some(usual) = calculate_lead_target(origin, pos, intent, speed)
            && usual.distance(origin) <= speed * (self.first_change as f32 * FIXED_SIM_DT)
        {
            return (usual - origin).normalize_or_zero();
        }
        let mut target = self.points[COUNT - 1];
        for (k, &point) in self.points.iter().enumerate().skip(self.first_change) {
            // The projectile advances once during its spawn tick.
            let reach = ((k + 1) as f32 * FIXED_SIM_DT) * speed;
            if point.distance_squared(origin) <= reach * reach {
                target = point;
                break;
            }
        }
        (target - origin).normalize_or_zero()
    }
}

#[cfg(test)]
mod tests;
