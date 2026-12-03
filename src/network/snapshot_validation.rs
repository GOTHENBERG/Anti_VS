use std::collections::HashSet;

use super::snapshot_v1::*;
use crate::content::structures::{STRUCTURE_OBELISK, STRUCTURE_WALL, is_altar_structure_type};
use crate::core::time::{FIXED_SIM_DT, MAX_CAP_TICKS, ticks_to_seconds};
use crate::ecs::components::inventory::{
    MAX_PASSIVE_LEVEL, MAX_PASSIVE_SLOTS, MAX_WEAPON_LEVEL, MAX_WEAPON_SLOTS,
};
use crate::ecs::world::{MAX_BOSSES, MAX_DIRECTOR_GRADE, valid_boss_id};
use crate::protocol::commands::NetVec2;

// Allow off-arena spawns and fast motion, while keeping renderer/grid arithmetic bounded.
const MAX_GEOMETRY: f32 = 1_000_000.0;
const MAX_TEXT_BYTES: usize = 256;

fn finite(values: &[f32]) -> bool {
    values.iter().all(|value| value.is_finite())
}

fn nonnegative(values: &[f32]) -> bool {
    values
        .iter()
        .all(|value| value.is_finite() && *value >= 0.0)
}

fn vector(vector: NetVec2) -> bool {
    [vector.x, vector.y]
        .into_iter()
        .all(|component| component.abs() <= MAX_GEOMETRY)
}

fn radius(radius: f32) -> bool {
    (0.0..=MAX_GEOMETRY).contains(&radius)
}

fn text(value: &str) -> bool {
    value.len() <= MAX_TEXT_BYTES
}

fn unique_ids(ids: impl ExactSizeIterator<Item = u64>, seen: &mut HashSet<u64>) -> bool {
    seen.clear();
    seen.reserve(ids.len());
    ids.into_iter().all(|id| id != 0 && seen.insert(id))
}

impl World {
    pub(super) fn is_valid(&self) -> bool {
        let max_seconds = ticks_to_seconds(MAX_CAP_TICKS);
        if !(1..=MAX_BOSSES).contains(&self.bosses.len())
            || self.mobs.len() > 600
            || self.projectiles.len() > 320
            || self.gems.len() > 350
            || self.acid_pools.len() > 128
            || self.structures.len() > 2_048
            || self.black_holes.len() > 64
            || self.lightning_arcs.len() > MAX_LIGHTNING_ARCS
            || !(FIXED_SIM_DT..=max_seconds).contains(&self.match_duration_secs)
            || !(0.0..=max_seconds).contains(&self.game_time)
            || self.simulation_tick > MAX_CAP_TICKS
            || !(0.0..=2.0).contains(&self.soul_link_tension)
        {
            return false;
        }
        // IDs are scoped to each collection. References may point outside the interest area.
        let mut seen = HashSet::new();
        self.ids_fit_projection()
            && self.valid_bosses()
            && unique_ids(self.mobs.iter().map(|mob| mob.id), &mut seen)
            && unique_ids(
                self.projectiles.iter().map(|projectile| projectile.id),
                &mut seen,
            )
            && unique_ids(self.gems.iter().map(|gem| gem.id), &mut seen)
            && unique_ids(
                self.structures.iter().map(|structure| structure.id),
                &mut seen,
            )
            && unique_ids(self.black_holes.iter().map(|hole| hole.id), &mut seen)
            && self.pause_initiator.as_deref().is_none_or(text)
            && self.bosses.iter().all(Boss::is_valid)
            && self.director.as_ref().is_none_or(Director::is_valid)
            && self.mobs.iter().all(Mob::is_valid)
            && self.projectiles.iter().all(Projectile::is_valid)
            && self
                .gems
                .iter()
                .all(|gem| vector(gem.pos) && nonnegative(&[gem.xp_value]))
            && self.structures.iter().all(Structure::is_valid)
            && self.acid_pools.iter().all(Acid::is_valid)
            && self.black_holes.iter().all(BlackHole::is_valid)
            && self
                .lightning_arcs
                .iter()
                .all(|&(a, b, timer)| vector(a) && vector(b) && timer.is_finite())
    }
}

impl Health {
    fn is_valid(&self) -> bool {
        self.max.is_finite() && self.max > 0.0 && (0.0..=self.max).contains(&self.current)
    }
}

impl Resistances {
    fn is_valid(&self) -> bool {
        self.flat_armor.is_finite()
            && [
                self.physical_res,
                self.fire_res,
                self.ice_res,
                self.poison_res,
                self.holy_res,
            ]
            .into_iter()
            .all(|res| (-1.0..=1.0).contains(&res))
    }
}

impl Boss {
    fn is_valid(&self) -> bool {
        vector(self.pos)
            && vector(self.vel)
            && vector(self.facing)
            && self.skin < 5
            && self.name.chars().count() <= 32
            && self.health.is_valid()
            && self.resistances.is_valid()
            && self.inventory.is_valid()
            && finite(&[
                self.invulnerable_timer,
                self.poison_timer,
                self.still_time,
                self.mushroom_still_time,
                self.dash_cooldown,
                self.blade_squall_angle,
                self.light_bastion_angle,
            ])
            && nonnegative(&[self.poison_dps, self.revive_progress])
            && self
                .death_ray
                .is_none_or(|(a, b, timer)| vector(a) && vector(b) && timer.is_finite())
            && self.level_up_options.as_ref().is_none_or(|choices| {
                (1..=3).contains(&choices.len())
                    && choices.iter().all(|choice| match choice {
                        PerkChoice::LimitBreakDamage { weapon_idx, name }
                        | PerkChoice::LimitBreakCooldown { weapon_idx, name }
                        | PerkChoice::LimitBreakProjectiles { weapon_idx, name } => {
                            usize::from(*weapon_idx) < self.inventory.weapons.len() && text(name)
                        }
                        _ => true,
                    })
            })
    }
}

impl Inventory {
    fn is_valid(&self) -> bool {
        self.weapons.len() <= MAX_WEAPON_SLOTS
            && self.passives.len() <= MAX_PASSIVE_SLOTS
            && self.level > 0
            && nonnegative(&[self.current_xp, self.xp_to_next_level])
            && self.xp_to_next_level > 0.0
            && self.astral_cloak_charges <= 4
            && self.last_chosen_perk.as_deref().is_none_or(text)
            && self.perk_announcement_timer.is_finite()
            && self.weapons.iter().all(|weapon| {
                (1..=MAX_WEAPON_LEVEL).contains(&weapon.level)
                    && nonnegative(&[weapon.base_cooldown, weapon.damage])
                    && weapon.cooldown_timer.is_finite()
            })
            && self
                .passives
                .iter()
                .all(|passive| (1..=MAX_PASSIVE_LEVEL).contains(&passive.level))
    }
}

impl Mob {
    fn is_valid(&self) -> bool {
        self.target_boss_id.is_none_or(valid_boss_id)
            && (1..=18).contains(&self.tier)
            && vector(self.pos)
            && vector(self.vel)
            && radius(self.radius)
            && self.health.is_valid()
            && self.hero_enrage_timer.is_finite()
            && finite(&[
                self.status.burn_timer,
                self.status.slow_timer,
                self.status.poison_timer,
                self.status.freeze_timer,
            ])
            && nonnegative(&[self.status.burn_dps, self.status.poison_dps])
            && (0.0..=1.0).contains(&self.status.slow_factor)
    }
}

impl Projectile {
    fn is_valid(&self) -> bool {
        vector(self.pos)
            && vector(self.vel)
            && radius(self.radius)
            && nonnegative(&[self.damage])
            && self.lifetime.is_finite()
    }
}

impl Structure {
    fn is_valid(&self) -> bool {
        (matches!(self.structure_type, STRUCTURE_WALL | STRUCTURE_OBELISK)
            || is_altar_structure_type(self.structure_type))
            && vector(self.pos)
            && radius(self.radius)
            && self.health.is_valid()
            && self.resistances.is_valid()
            // Permanent structures use -1 for lifetime. Expiring timers may cross zero.
            && finite(&[self.pulse_timer, self.spawn_timer, self.lifetime, self.max_lifetime, self.state_timer])
    }
}

impl Acid {
    fn is_valid(&self) -> bool {
        vector(self.pos)
            && radius(self.radius)
            && nonnegative(&[self.dps])
            && self.lifetime.is_finite()
    }
}

impl BlackHole {
    fn is_valid(&self) -> bool {
        self.owner_id != 0
            && vector(self.center_pos)
            && radius(self.radius)
            && radius(self.orbit_dist)
            && finite(&[
                self.orbit_angle,
                self.orbit_speed,
                self.duration,
                self.spin_angle,
            ])
    }
}

impl Director {
    fn is_valid(&self) -> bool {
        self.mob_page <= 2
            && [self.grade_fury, self.grade_carapace, self.grade_pestilence]
                .into_iter()
                .all(|grade| grade <= MAX_DIRECTOR_GRADE)
            && finite(&[
                self.points,
                self.income_rate,
                self.total_points_spent,
                self.income_timer,
                self.altar_cooldown,
                self.altar_max_cooldown,
                self.wall_cooldown,
                self.wall_max_cooldown,
                self.time_since_last_spawn,
                self.hero_cooldown,
                self.hero_max_cooldown,
            ])
            && finite(&self.squad_cooldowns)
            && finite(&self.altar_tier_cooldowns)
    }
}
