use rayon::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::ai::simulation::run_headless_simulation_with_frame_recorder;
use crate::core::time::MatchRules;
use crate::ecs::components::inventory::DamageTypeBreakdown;
use crate::ecs::world::{MAX_BOSSES, World};

pub(crate) fn run(output: impl std::io::Write) -> std::io::Result<()> {
    let (Some(boss), Some(director)) = crate::ai::load_trained_models() else {
        return Err(std::io::Error::other("нужна активная пара моделей"));
    };
    let scenarios: Vec<_> = [300.0, 1020.0].into_iter()
        .flat_map(|cap| (1..=MAX_BOSSES).map(move |count| (cap, count))).collect();
    let rows: Vec<_> = scenarios.into_par_iter().map(|(cap, count)| {
        let seed = 50905;
        let mut observation = Observation::default();
        let result = run_headless_simulation_with_frame_recorder(
            &boss, &director, seed, MatchRules::with_cap_seconds(cap), count,
            |world| observation.update(world),
        );
        json!({
            "cap": cap, "bosses": count, "seed": seed,
            "end_seconds": result.survival_time, "survived_cap": result.boss_won,
            "living_bosses": result.living_bosses, "souls_spent": result.director_points_spent,
            "souls_left": result.director_points_unspent,
            "time_to_first_boss_down_ticks": observation.first_down,
            "downs": observation.downs, "revives": observation.revives,
            "altars_built": result.altars_built, "altars_destroyed": result.altars_destroyed,
            "altar_seconds": result.total_altar_uptime_seconds,
            "obelisks_destroyed": result.obelisks_deactivated,
            "players": observation.players,
        })
    }).collect();
    serde_json::to_writer_pretty(output, &rows).map_err(std::io::Error::other)
}

#[derive(Default)]
struct Observation {
    previous: [Option<(f32, f32, bool)>; MAX_BOSSES],
    recovered: [f32; MAX_BOSSES],
    first_down: Option<u32>,
    downs: usize,
    revives: usize,
    players: Vec<PlayerReading>,
}

#[derive(Serialize)]
struct PlayerReading {
    id: u8,
    level: u32,
    remaining_xp: f32,
    health: f32,
    max_hp: f32,
    hp_restored_including_revives_and_bonuses: f32,
    damage_melee: f32,
    damage_ranged: f32,
    damage_hazard: f32,
    damage_by_type: DamageTypeBreakdown,
    hits: usize,
    full_health_lethal_hits: usize,
}

impl Observation {
    fn update(&mut self, world: &World) {
        self.players.clear();
        for (slot, player) in world.bosses.iter().enumerate() {
            let health = &player.boss_health;
            let inventory = &player.boss_inventory;
            let stats = &inventory.damage_stats;
            let damage = stats.melee_total + stats.ranged_total + stats.hazard_total;
            if let Some((hp, total_damage, alive)) = self.previous[slot] {
                self.recovered[slot] += (health.current - hp + damage - total_damage).max(0.0);
                if alive && !health.is_alive() {
                    self.downs += 1;
                    self.first_down.get_or_insert(world.simulation_tick);
                }
                if !alive && health.is_alive() {
                    self.revives += 1;
                }
            }
            self.previous[slot] = Some((health.current, damage, health.is_alive()));
            self.players.push(PlayerReading {
                id: player.id, level: inventory.level, remaining_xp: inventory.current_xp,
                health: health.current, max_hp: health.max,
                hp_restored_including_revives_and_bonuses: self.recovered[slot],
                damage_melee: stats.melee_total, damage_ranged: stats.ranged_total,
                damage_hazard: stats.hazard_total, damage_by_type: stats.type_total.clone(),
                hits: stats.melee_hits_count + stats.ranged_hits_count + stats.hazard_hits_count,
                full_health_lethal_hits: stats.full_health_lethal_hits,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::prelude::*;
    use crate::content::structures::{OBELISK_BASE_HP_PER_BOSS, spawn_corner_obelisks};
    use crate::ecs::components::combat::DamageType;
    use crate::ecs::components::inventory::{DamageSourceKind, PassiveSlot, PassiveType};
    use crate::ecs::systems::coop::{REVIVE_SECONDS, update_revives};

    #[test]
    fn income_counts_only_living_altars_and_tracks_spending_at_every_party_size() {
        use crate::content::structures::spawn_tier_altar;
        use crate::ecs::systems::director::update_director;
        for count in 1..=MAX_BOSSES {
            let mut world = World::seeded(93, true);
            let pos = world.bosses.boss_pos[0];
            for id in 2..=count as u8 {
                assert!(world.add_coop_boss(id, pos, "ally", 0));
            }
            spawn_tier_altar(&mut world, pos + vec2(300.0, 0.0), 1);
            spawn_tier_altar(&mut world, pos + vec2(600.0, 0.0), 12);
            world.structures.last_mut().unwrap().health.current = 0.0;
            assert!(world.directors.row_mut(0).spend_points(25.0));
            assert!(!world.directors.row_mut(0).spend_points(6.0));
            update_director(&mut world, 1.95);
            assert_eq!(world.directors.points[0], 5.0);
            update_director(&mut world, 0.05);
            assert_eq!(world.directors.points[0], 16.5);
            assert_eq!(world.directors.total_points_spent[0], 25.0);
        }
    }

    #[test]
    fn late_join_preserves_obelisk_fraction_and_shared_xp_across_repeated_revives() {
        let mut world = World::seeded(50, true);
        let center = world.bosses.boss_pos[0];
        spawn_corner_obelisks(&mut world);
        world.structures.health[0].current *= 0.375;
        world.simulation_tick = 1200;
        for id in 1..=MAX_BOSSES as u8 {
            if id > 1 {
                assert!(world.add_coop_boss(id, center, format!("boss-{id}"), 0));
            }
            let obelisk = &world.structures.health[0];
            assert!((obelisk.max - OBELISK_BASE_HP_PER_BOSS * f32::from(id)).abs() < 0.01);
            assert!((obelisk.current / obelisk.max - 0.375).abs() < 1e-6);
        }

        for _ in 0..3 {
            let before: Vec<_> = world.bosses.iter().map(|p| p.boss_inventory.current_xp).collect();
            world.bosses.boss_health[1].current = 0.0;
            world.grant_shared_boss_xp(7.0);
            world.grant_boss_player_xp(2, 4.0);
            world.grant_boss_player_xp(3, 2.0);
            for (slot, player) in world.bosses.iter().enumerate() {
                let expected = if slot == 1 { 0.0 } else if slot == 2 { 3.0 } else { 1.0 };
                assert_eq!(player.boss_inventory.current_xp, before[slot] + expected);
            }
            update_revives(&mut world, REVIVE_SECONDS - 1.0);
            assert!(!world.bosses.boss_health[1].is_alive());
            update_revives(&mut world, 1.0);
            let revived = world.bosses.row(1);
            assert_eq!(revived.boss_health.current, revived.boss_health.max * 0.35);
            assert_eq!(revived.boss_inventory.current_xp, before[1]);
        }

        let mut player = world.bosses.row_mut(1);
        player.boss_health.current = player.boss_health.max;
        let max = player.boss_health.max;
        assert_eq!(player.apply_damage(max * 2.0, DamageType::Physical, DamageSourceKind::Melee), max);
        assert_eq!(player.boss_inventory.damage_stats.full_health_lethal_hits, 1);
        assert_eq!(player.boss_inventory.damage_stats.melee_total, max);
    }

    #[test]
    fn passive_pairs_are_finite_at_level_boundaries_and_targeted_builds_keep_their_rules() {
        use crate::content::passives::ALL_PASSIVES;
        use crate::ecs::components::inventory::{BossInventory, MAX_PASSIVE_LEVEL};
        for (i, &first) in ALL_PASSIVES.iter().enumerate() {
            for &second in &ALL_PASSIVES[i + 1..] {
                for level in [1, MAX_PASSIVE_LEVEL] {
                    let mut inventory = BossInventory::new();
                    inventory.passives = vec![PassiveSlot { kind: first, level }, PassiveSlot { kind: second, level }];
                    for hp in [0.0, 0.5, 1.0] {
                        assert!(inventory.get_effective_damage(100.0, hp).is_finite());
                        assert!(inventory.get_hp_regen_with_health(hp).is_finite());
                        assert!(inventory.get_attack_speed_multiplier(hp) >= 1.0);
                    }
                    assert!((0.25..=2.0).contains(&inventory.get_cooldown_multiplier()));
                    assert!((0.0..=0.50).contains(&inventory.get_armor_penetration()));
                }
            }
        }
        let mut inventory = BossInventory::new();
        inventory.passives = [PassiveType::CrimsonHeartstone, PassiveType::FrenzyIchor, PassiveType::BlessedHeart]
            .map(|kind| PassiveSlot { kind, level: MAX_PASSIVE_LEVEL }).into();
        assert!((inventory.get_effective_damage(100.0, 0.5) - 270.0).abs() < 0.001);
        assert_eq!(inventory.get_hp_regen_with_health(0.5), 31.25);
    }
}
