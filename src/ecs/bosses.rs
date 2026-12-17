use super::components::combat::*;
use super::components::inventory::*;
use super::world::{BossPlayerState, MAX_BOSSES, MoveClickEffect, PlayerId, valid_boss_id};
use glam::Vec2;
use std::collections::VecDeque;

super::table::packed_table! {
    BossTable, BossPlayerState, BossRef, BossMut, BossIterMut {
        copy {
            id: PlayerId,
            boss_pos: Vec2,
            boss_vel: Vec2,
            boss_facing: Vec2,
            boss_skin: u8,
            boss_dash_cooldown: f32,
            boss_invulnerable_timer: f32,
            boss_policy_think_ticks: u32,
            boss_policy_has_cached_action: bool,
            boss_policy_move_dir: Vec2,
            boss_policy_move_mag: f32,
            boss_policy_dash: bool,
            boss_policy_dash_dir: Vec2,
            boss_policy_rest: bool,
            boss_still_time: f32,
            boss_damage_taken_timer: f32,
            boss_mushroom_still_time: f32,
            boss_poison_timer: f32,
            boss_poison_dps: f32,
            blade_squall_angle: f32,
            light_bastion_angle: f32,
            death_ray_active: Option<(Vec2, Vec2, f32)>,
            revive_progress: f32,
            revive_target_id: Option<u8>,
            pending_level_ups: usize,
            pending_relic_choices: usize,
            human_controlled: bool,
            perk_offer_id: u64,
            input_move_dir: Vec2,
            input_aim_dir: Vec2,
            input_dash_pressed: bool,
            accepted_remote_dash: Option<crate::ecs::systems::tick::AcceptedRemoteDash>,
        }
        borrow {
            boss_name: String,
            boss_health: Health,
            boss_resistances: Resistances,
            boss_inventory: BossInventory,
            level_up_options: Option<Vec<crate::ecs::components::inventory::PerkChoice>>,
            waypoints: VecDeque<Vec2>,
        }
    }
}

impl BossTable {
    pub fn from_players(players: Vec<BossPlayerState>) -> Option<Self> {
        if players.is_empty() || players.len() > MAX_BOSSES {
            return None;
        }
        let mut seen = 0u16;
        for player in &players {
            if !valid_boss_id(player.id) {
                return None;
            }
            let bit = 1u16 << player.id;
            if seen & bit != 0 {
                return None;
            }
            seen |= bit;
        }
        Some(players.into_iter().collect())
    }

    pub fn index_of(&self, id: PlayerId) -> Option<usize> {
        self.id.iter().position(|&player_id| player_id == id)
    }

    pub fn others(&self) -> impl ExactSizeIterator<Item = BossRef<'_>> + DoubleEndedIterator {
        (1..self.len()).map(|slot| self.row(slot))
    }

    pub fn others_mut(&mut self) -> impl Iterator<Item = BossMut<'_>> {
        self.iter_mut().skip(1)
    }

    /// Retain the former ally traversal order for per-actor decisions and effects.
    pub fn other_indices(&self, actor: usize) -> impl Iterator<Item = usize> + use<> {
        (1..self.len()).map(move |slot| if slot == actor { 0 } else { slot })
    }

    pub fn others_in_context(&self, actor: usize) -> impl Iterator<Item = BossRef<'_>> {
        self.other_indices(actor).map(move |slot| self.row(slot))
    }

    pub(super) fn insert(&mut self, player: BossPlayerState) -> bool {
        if self.len() == MAX_BOSSES
            || !valid_boss_id(player.id)
            || self.index_of(player.id).is_some()
        {
            return false;
        }
        self.push(player);
        true
    }
}

impl BossMut<'_> {
    pub fn queue_waypoint(&mut self, requested: Vec2, append: bool) -> Option<MoveClickEffect> {
        if !requested.is_finite() {
            return None;
        }
        let pos = requested.clamp(
            Vec2::splat(35.0),
            Vec2::new(
                crate::core::MAP_WIDTH - 35.0,
                crate::core::MAP_HEIGHT - 35.0,
            ),
        );
        if !append {
            self.waypoints.clear();
        }
        self.waypoints.push_back(pos);
        Some(MoveClickEffect {
            pos,
            timer: 0.45,
            duration: 0.45,
        })
    }

    /// Reports applied HP loss to combat telemetry and the caller's match total.
    pub fn apply_damage(
        &mut self,
        amount: f32,
        damage_type: DamageType,
        source: DamageSourceKind,
    ) -> f32 {
        let was_full = self.boss_health.current == self.boss_health.max;
        let applied = self.boss_health.take_damage(amount);
        if applied > 0.0 {
            self.boss_inventory
                .record_damage_taken(applied, damage_type, source);
            if was_full && !self.boss_health.is_alive() {
                self.boss_inventory.damage_stats.full_health_lethal_hits += 1;
            }
            *self.boss_damage_taken_timer = 3.0;
            *self.boss_still_time = 0.0;
        }
        applied
    }

    pub fn apply_poison_hazard(&mut self, dps: f32, dt: f32) -> f32 {
        if self.boss_resistances.is_immune_to(DamageType::Poison) {
            return 0.0;
        }
        let resistance = self.boss_resistances.poison_res.clamp(-0.5, 0.85);
        self.apply_damage(
            dps * (1.0 - resistance) * dt,
            DamageType::Poison,
            DamageSourceKind::Hazard,
        )
    }
}

#[cfg(feature = "architecture-audit")]
#[path = "boss_schema_audit.rs"]
mod schema_audit;
