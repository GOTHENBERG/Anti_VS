use anti_vs_sim::core::time::FIXED_SIM_DT as DT;
use anti_vs_sim::ecs::systems::{combat, movement, skills};
use anti_vs_sim::ecs::world::{AcidPoolEntity, MobEntity, SoulGemEntity, World};
use glam::Vec2;

#[test]
fn pool_ids_survive_compaction_without_consuming_world_entity_ids() {
    let mut world = World::seeded(202, true);
    let next = world.next_entity_id;
    for dps in [10.0, 20.0, 30.0] {
        world.acid_pools.push(AcidPoolEntity {
            id: 0,
            pos: Vec2::splat(dps),
            radius: dps + 1.0,
            lifetime: 2.0,
            dps,
            corrosive: dps == 30.0,
            is_director_source: false,
            owner_boss_id: Some(7),
        });
    }
    world.acid_pools.retain(|pool| pool.dps != 20.0);
    assert_eq!(&world.acid_pools.id[..], &[1, 3]);
    assert_eq!(&world.acid_pools.radius[..], &[11.0, 31.0]);
    assert!(world.acid_pools.corrosive[1]);
    world.acid_pools.clear();
    world.acid_pools.push(AcidPoolEntity {
        id: 0,
        pos: Vec2::ZERO,
        radius: 3.0,
        lifetime: 2.0,
        dps: 4.0,
        corrosive: false,
        is_director_source: true,
        owner_boss_id: None,
    });
    assert_eq!(world.acid_pools.id[0], 4);
    assert_eq!(world.next_entity_id, next);
}

#[test]
fn repeated_obelisk_magnets_keep_distinct_ids_in_valid_snapshots() {
    use anti_vs_sim::content::structures::spawn_corner_obelisks;
    use anti_vs_sim::protocol::snapshot::WorldSnapshot;

    let mut world = World::seeded(202, true);
    world.bosses.human_controlled[0] = true;
    spawn_corner_obelisks(&mut world);
    world.structures.truncate(1);
    for cycle in 1..=3 {
        world.obelisk_cycle_timer = 0.0;
        world.run_authoritative(|w| skills::update_world_structures(w, DT));
        world.structures.health[0].current = 0.0;
        world.run_authoritative(|w| combat::update_combat(w, DT));
        let frame = WorldSnapshot::from_frame(&world.replication_frame(), cycle);
        assert_eq!(frame.gems.len(), cycle as usize);
        assert_eq!(frame.gems[0].id, 3);
        assert!(
            frame
                .gems
                .iter()
                .all(|gem| gem.is_magnet && gem.xp_value == 0.0)
        );
        assert!(frame.is_valid());
    }
    let next = world.next_entity_id;
    world.insert_dropped_gem(SoulGemEntity {
        id: usize::MAX,
        pos: Vec2::ZERO,
        xp_value: 10.0,
        is_magnet: false,
    });
    assert!(WorldSnapshot::from_frame(&world.replication_frame(), 4).is_valid());
    assert_eq!(world.next_entity_id, next);
}

#[test]
fn obelisk_breach_spawns_the_wave_and_clears_contributions_without_a_reward() {
    use anti_vs_sim::content::structures::spawn_corner_obelisks;

    let mut world = World::seeded(202, true);
    spawn_corner_obelisks(&mut world);
    let id = world.structures.id[0];
    world.structures.is_active[0] = true;
    world.structures.state_timer[0] = DT;
    world.record_obelisk_contribution_for(1, id);
    let next = world.next_entity_id;
    world.run_authoritative(|world| skills::update_world_structures(world, DT));

    let obelisk = world.structures.row(0);
    assert_eq!(obelisk.id, id);
    assert!(!obelisk.is_active);
    assert_eq!(obelisk.health.current, obelisk.health.max);
    assert!(!world.structure_contributors.contains_key(&id));
    assert!(!world.obelisk_contributors.contains_key(&id));
    let tier_one_cost = anti_vs_sim::content::mobs::get_squad_config(1).cost;
    let expected = (8.0 * 15.0 / tier_one_cost).floor() as usize;
    assert!(expected > 0);
    assert_eq!(world.mobs.len(), expected);
    for (i, mob) in world.mobs.iter().enumerate() {
        assert_eq!((mob.id, mob.tier), (next + i, 1));
    }
    assert_eq!(world.directors.total_mobs_spawned[0], expected);
    assert_eq!(world.boss_obelisks_deactivated_total, 0);
    assert!(world.gems.is_empty());
}

#[test]
fn director_commands_address_the_id_while_spawn_accounting_and_v1_use_the_first_row() {
    use anti_vs_sim::authority::execute_command;
    use anti_vs_sim::ecs::world::DirectorState;
    use anti_vs_sim::protocol::{commands::Command, snapshot::WorldSnapshot};

    let mut world = World::seeded(202, true);
    world.directors.push(DirectorState::new(4));
    let cmd = |director_id| Command::SpawnSquad {
        director_id,
        tier: 1,
    };
    let rng = world.simulation_rng_preview();
    execute_command(&mut world, cmd(3));
    assert!(world.mobs.is_empty());
    assert_eq!(world.simulation_rng_preview(), rng);
    execute_command(&mut world, cmd(4));
    let squad = anti_vs_sim::content::mobs::get_squad_config(1);
    assert_eq!(world.mobs.len(), squad.count);
    assert_eq!(world.directors.total_points_spent[0], 0.0);
    assert_eq!(world.directors.total_points_spent[1], squad.cost);
    assert_eq!(world.directors.total_mobs_spawned[0], squad.count);
    assert_eq!(world.directors.total_mobs_spawned[1], 0);
    let snapshot = WorldSnapshot::from_frame(&world.replication_frame(), 1);
    assert_eq!(snapshot.director.unwrap().id, 1);
    world.directors.clear();
    assert!(
        WorldSnapshot::from_frame(&world.replication_frame(), 2)
            .director
            .is_none()
    );
}

#[test]
fn expiring_pool_applies_corrosion_and_owned_poison_before_removal() {
    let mut world = World::seeded(202, true);
    let pos = Vec2::splat(400.0);
    let primary_pos = world.bosses.boss_pos[0];
    assert!(world.add_coop_boss(7, primary_pos + Vec2::X * 100.0, "coop", 0));
    let mut mob = MobEntity::new_test(20, pos, 1);
    mob.speed = 0.0;
    mob.resistances.flat_armor = 1.0;
    world.mobs.push(mob);
    let pool = AcidPoolEntity {
        id: 0,
        pos,
        radius: 60.0,
        lifetime: DT,
        dps: 20.0,
        corrosive: true,
        is_director_source: false,
        owner_boss_id: Some(7),
    };
    world.acid_pools.push(AcidPoolEntity {
        id: 0,
        pos: primary_pos,
        lifetime: DT * 4.0,
        is_director_source: true,
        owner_boss_id: None,
        ..pool.clone()
    });
    world.acid_pools.push(pool);
    let boss_hp = world.bosses.boss_health[0].current;
    movement::update_movement(&mut world, DT);
    assert_eq!(world.acid_pools.len(), 1);
    assert!(world.acid_pools.is_director_source[0]);
    assert_eq!(world.bosses.boss_health[0].current, boss_hp);
    assert_eq!(world.pending_damage_count(), 1);
    let mob = world.mobs.row(0);
    assert_eq!(mob.resistances.flat_armor, 1.0 - 2.0 * DT);
    assert_eq!(
        (mob.status.poison_timer, mob.status.poison_dps),
        (2.5, 10.0)
    );
    world.run_authoritative(|world| combat::update_combat(world, DT));
    let hp = world.mobs.row(0).health.current;
    assert!(hp < 100.0);
    assert_eq!(world.mobs.row(0).last_hit_boss_id, Some(7));
    *world.mobs.row_mut(0).last_hit_boss_id = None;
    movement::update_movement(&mut world, DT);
    assert_eq!(world.mobs.row(0).health.current, hp - 10.0 * DT);
    assert_eq!(world.mobs.row(0).last_hit_boss_id, Some(7));
    assert_eq!(world.pending_damage_count(), 0);
}

#[test]
fn void_hole_resolves_owner_after_compaction_and_pulls_on_its_final_tick() {
    let mut world = World::seeded(202, true);
    let player_pos = world.bosses.boss_pos[0];
    let first = world.alloc_id();
    world.mobs.push(MobEntity::new_test(first, Vec2::ZERO, 1));
    let owner = world.alloc_id();
    let owner_pos = player_pos - Vec2::X * 120.0;
    let mut hero = MobEntity::new_test(owner, owner_pos, 17);
    hero.is_hero = true;
    hero.hero_skill_timers = [0.0, 5.0, 5.0, 5.0];
    world.mobs.push(hero);
    skills::update_heroes_and_clones(&mut world, DT);
    assert_eq!(world.black_holes.len(), 1);
    let hole = world.black_holes.row(0);
    assert_eq!(
        (hole.id, hole.owner_id, hole.duration),
        (owner + 1, owner, 11.0)
    );
    skills::update_black_holes(&mut world, DT);
    assert!(!world.black_holes.is_active[0]);
    assert_eq!(world.black_holes.center_pos[0], player_pos);

    world.mobs.retain(|mob| mob.id != first);
    world.black_holes.duration[0] = 10.0 + DT;
    skills::update_black_holes(&mut world, DT);
    let hole = world.black_holes.row(0);
    let offset = |angle: f32, dist: f32| Vec2::new(angle.cos(), angle.sin()) * dist;
    assert!(hole.is_active);
    assert_eq!(
        hole.center_pos,
        owner_pos + offset(hole.orbit_angle, hole.orbit_dist)
    );
    let previous_center = hole.center_pos;
    let speed = hole.orbit_speed;
    let angle = hole.orbit_angle;
    let dist = hole.orbit_dist;

    world.mobs.clear();
    skills::update_black_holes(&mut world, DT);
    let hole = world.black_holes.row(0);
    assert_eq!(
        hole.center_pos,
        previous_center + offset(angle + speed * DT, dist)
    );
    let last_center = hole.center_pos + offset(hole.orbit_angle + speed * DT, dist);
    world.black_holes.duration[0] = DT;
    world.bosses.boss_pos[0] = last_center - Vec2::X * 10.0;
    let hp = world.bosses.boss_health[0].current;
    skills::update_black_holes(&mut world, DT);
    assert!(world.black_holes.is_empty());
    assert_eq!(
        world.bosses.boss_pos[0],
        last_center + Vec2::new(-10.0 + 140.0 * DT, 90.0 * DT)
    );
    assert_eq!(world.bosses.boss_health[0].current, hp - 85.0 * DT);
}

#[test]
fn gem_merge_threshold_preserves_mass_then_magnet_shares_xp_once() {
    let mut world = World::seeded(202, true);
    let pos = world.bosses.boss_pos[0];
    assert!(world.add_coop_boss(7, pos + Vec2::X * 500.0, "coop", 0));
    for boss in world.bosses.iter_mut() {
        boss.boss_inventory.xp_to_next_level = 1000.0;
    }
    for id in 1..=348 {
        let x = if id % 2 == 1 { 280.0 } else { 308.0 };
        world.gems.push(SoulGemEntity {
            id,
            pos: Vec2::new(x, 280.0),
            xp_value: 1.0,
            is_magnet: false,
        });
    }
    world.gems.push(SoulGemEntity {
        id: 349,
        pos: pos + Vec2::Y * 90.0,
        xp_value: 1.0,
        is_magnet: false,
    });
    world.gems.push(SoulGemEntity {
        id: 350,
        pos: Vec2::splat(290.0),
        xp_value: 0.0,
        is_magnet: true,
    });
    world.run_authoritative(|world| combat::update_combat(world, DT));
    assert_eq!(world.gems.len(), 350);
    world.gems.push(SoulGemEntity {
        id: 351,
        pos: Vec2::ZERO,
        xp_value: 0.0,
        is_magnet: false,
    });
    world.run_authoritative(|world| combat::update_combat(world, DT));
    assert_eq!(world.gems.len(), 3);
    let representative = world.gems.row(0);
    assert_eq!(representative.id, 1);
    assert_eq!(
        (representative.pos, representative.xp_value),
        (Vec2::new(294.0, 280.0), 348.0)
    );
    assert_eq!((world.gems.id[1], world.gems.id[2]), (349, 350));
    assert!(world.gems.is_magnet[2]);
    world.gems.pos[2] = world.bosses.boss_pos[1];
    for _ in 0..2 {
        world.run_authoritative(|world| combat::update_combat(world, DT));
        assert!(world.gems.is_empty());
        for boss in world.bosses.iter() {
            assert_eq!(boss.boss_inventory.current_xp, 174.5);
        }
    }
}
