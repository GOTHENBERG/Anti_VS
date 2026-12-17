//! Regression checks at the combat boundary, not just on a table in isolation.
use anti_vs_sim::content::weapons::get_weapon_def;
use anti_vs_sim::core::{random::Pcg32, time::FIXED_SIM_DT as DT};
use anti_vs_sim::ecs::components::combat::{DamageType, Faction};
use anti_vs_sim::ecs::components::inventory::WeaponType;
use anti_vs_sim::ecs::systems::combat::{update_combat, update_combat_with_presentation};
use anti_vs_sim::ecs::world::{MobEntity, ProjectileEntity, World};
use anti_vs_sim::presentation::{AudioEvent, Cue, PresentationEvent, PresentationSink, Tint};
use glam::{Vec2, vec2};

fn shot(id: usize, owner: u8) -> ProjectileEntity {
    ProjectileEntity {
        id,
        prev_pos: vec2(960.0, 1000.0),
        pos: vec2(1140.0, 1000.0),
        vel: vec2(3600.0, 0.0),
        damage: 25.0,
        damage_type: DamageType::True,
        armor_penetration: 0.0,
        lifetime: 1.0,
        radius: 1.0,
        pierce: 1,
        faction: Faction::Boss,
        owner_boss_id: Some(owner),
        source_weapon: None,
        homing_strength: 0.0,
    }
}

#[derive(Debug, PartialEq)]
enum Contact {
    Hit(Vec2, DamageType),
    Defeated(usize),
    ChainJump,
}

#[derive(Default)]
struct Record(Vec<Contact>);

impl PresentationSink for Record {
    fn enabled(&self) -> bool {
        true
    }

    fn emit(&mut self, event: PresentationEvent<'_>) {
        if let PresentationEvent::Audio(AudioEvent::ChainJump) = event {
            self.0.push(Contact::ChainJump);
        }
        if let PresentationEvent::Cue(Cue::HitSpark { pos, tint }) = event {
            let damage_type = match tint {
                Tint::White => DamageType::True,
                Tint::SkyBlue => DamageType::Ice,
                _ => panic!("unexpected spark: {tint:?}"),
            };
            self.0.push(Contact::Hit(pos, damage_type));
        }
    }

    fn mob_defeated(&mut self, _: Vec2, _: f32, id: usize) {
        self.0.push(Contact::Defeated(id));
    }
}

#[test]
fn mixed_shot_contact_pass_only_changes_selected_projectile_lanes() {
    let mut world = World::seeded(612, false);
    world.bosses.boss_pos[0] = vec2(3500.0, 3500.0);
    assert!(world.add_coop_boss(7, vec2(400.0, 400.0), "guest", 0));
    let near = vec2(1000.0, 1000.0);
    let mut weak = MobEntity::new_test(24, near, 1);
    weak.health.current = 3.0;
    world.mobs.push(weak);

    let mut expired = shot(900, 7);
    expired.lifetime = 0.0;
    let mut spent = shot(100, 1);
    spent.pierce = 0;
    let mut miss = shot(53, 1);
    miss.prev_pos.y += 400.0;
    miss.pos.y += 400.0;
    miss.pierce = 2;
    miss.homing_strength = 2.25;
    let mut director_miss = miss.clone();
    director_miss.id = 11;
    director_miss.faction = Faction::Director;
    director_miss.owner_boss_id = None;
    let mut impact = shot(70, 7);
    impact.pierce = 2;
    impact.homing_strength = 5.0;
    world.projectiles.extend([expired, miss.clone(), spent, impact.clone(), director_miss.clone()]);
    let mut log = Record::default();
    world.run_authoritative(|w| update_combat_with_presentation(&mut log, w, DT));

    assert_eq!(log.0, [Contact::Hit(near, DamageType::True), Contact::Defeated(24)]);
    assert!(world.mobs.is_empty());
    assert_eq!(&*world.projectiles.id, &[53, 70, 11]);
    for (slot, old) in [miss, impact, director_miss].into_iter().enumerate() {
        let row = world.projectiles.row(slot);
        assert_eq!((row.pos, row.prev_pos, row.vel, row.radius), (old.pos, old.prev_pos, old.vel, old.radius));
        assert_eq!((row.faction, row.owner_boss_id, row.damage, row.damage_type,
            row.armor_penetration, row.source_weapon), (old.faction, old.owner_boss_id, old.damage,
            old.damage_type, old.armor_penetration, old.source_weapon));
        assert_eq!(row.lifetime, old.lifetime - DT);
        assert_eq!((row.pierce, row.homing_strength), if slot == 1 { (1, 0.0) }
            else { (old.pierce, old.homing_strength) });
    }
    let reward = world.gems.row(0);
    assert_eq!((reward.id, reward.pos, reward.xp_value), (72, near, 3.6));
    let mut rng = Pcg32::new(612);
    assert_eq!(reward.is_magnet, rng.next_f64() < 0.015);
    assert_eq!(world.simulation_rng_preview(), rng.next_u32());
}

#[test]
fn second_projectile_skips_the_dead_target_and_cannot_steal_the_first_kill() {
    let near = vec2(1000.0, 1000.0);
    let far = vec2(1080.0, 1000.0);
    for [first, second] in [[7, 1], [1, 7]] {
        let mut world = World::seeded(17, false);
        assert!(world.add_coop_boss(7, vec2(400.0, 400.0), "guest", 0));
        for player in world.bosses.iter_mut() {
            player.boss_health.current = 100.0;
            player
                .boss_inventory
                .weapons
                .push(get_weapon_def(WeaponType::SoulFeast).initial_slot());
        }
        let mut weak = MobEntity::new_test(10, near, 1);
        weak.health.current = 3.0;
        world.mobs.extend([weak, MobEntity::new_test(11, far, 1)]);
        // Process in spawn order, not by owner, projectile ID, or a frozen contact set.
        let mut later = shot(701, second);
        later.damage_type = DamageType::Ice;
        later.damage = 17.0;
        world.projectiles.extend([shot(900, first), later]);
        let mut log = Record::default();
        world.run_authoritative(|w| update_combat_with_presentation(&mut log, w, DT));

        assert_eq!(
            log.0,
            [
                Contact::Hit(near, DamageType::True),
                Contact::Hit(far, DamageType::Ice),
                Contact::Defeated(10),
            ]
        );
        assert!(world.projectiles.is_empty());
        assert_eq!(world.mobs.len(), 1);
        let survivor = world.mobs.row(0);
        assert_eq!(
            (
                survivor.id,
                survivor.health.current,
                survivor.last_hit_boss_id
            ),
            (11, 83.0, Some(second))
        );
        assert_eq!(world.boss_by_id(first).unwrap().boss_health.current, 103.5);
        assert_eq!(world.boss_by_id(second).unwrap().boss_health.current, 100.0);
        assert_eq!(world.gems.len(), 1);
        let reward = world.gems.row(0);
        assert_eq!((reward.id, reward.pos, reward.xp_value), (30, near, 4.5));
        // Exactly one magnet draw, independent of particle presentation and owner order.
        let mut rng = Pcg32::new(17);
        assert_eq!(reward.is_magnet, rng.next_f64() < 0.015);
        assert_eq!(world.simulation_rng_preview(), rng.next_u32());
    }
}

#[test]
fn expiry_keeps_every_column_aligned_in_spawn_order_and_reuses_storage() {
    let mut world = World::seeded(202, true);
    let rng = world.simulation_rng_preview();
    let source = (0..8)
        .map(|n| {
            let mut p = shot(90 - n, (n + 1) as u8);
            let f = n as f32;
            p.pos = vec2(20.0 + f, 120.0);
            p.prev_pos = p.pos - Vec2::X;
            p.vel = vec2(11.0, f);
            p.damage = 30.0 + f;
            p.damage_type = if n % 2 == 0 {
                DamageType::Holy
            } else {
                DamageType::Fire
            };
            p.armor_penetration = f * 0.1;
            p.lifetime = match n {
                1 | 7 => DT,
                4 => DT + 0.00005, // Expiry epsilon applies after the time debit.
                6 => DT + 0.0002,
                _ => f + 1.0,
            };
            p.radius = 1.0 + f;
            p.pierce = if n == 2 { 0 } else { 8 - n as u8 };
            if n % 2 == 0 {
                p.source_weapon = Some(WeaponType::ArcaneScepter);
            } else {
                p.faction = Faction::Director;
                p.owner_boss_id = None;
            }
            p.homing_strength = f + 0.5;
            p
        })
        .collect::<Vec<_>>();
    world.projectiles.extend(source.iter().cloned());
    let capacity = world.projectiles.capacity_bytes();
    world.run_authoritative(|w| update_combat(w, DT));
    let table = &world.projectiles;
    assert_eq!(table.len(), 4);
    for (i, original) in [0, 3, 5, 6].into_iter().enumerate() {
        let p = &source[original];
        let row = table.row(i);
        assert_eq!(row.id, p.id);
        assert_eq!(row.pos, p.pos);
        assert_eq!(row.prev_pos, p.prev_pos);
        assert_eq!(row.vel, p.vel);
        assert_eq!(row.damage, p.damage);
        assert_eq!(row.damage_type, p.damage_type);
        assert_eq!(row.armor_penetration, p.armor_penetration);
        assert_eq!(row.lifetime, p.lifetime - DT);
        assert_eq!(row.radius, p.radius);
        assert_eq!(row.pierce, p.pierce);
        assert_eq!(row.faction, p.faction);
        assert_eq!(row.owner_boss_id, p.owner_boss_id);
        assert_eq!(row.source_weapon, p.source_weapon);
        assert_eq!(row.homing_strength, p.homing_strength);
    }
    world.projectiles.pierce.fill(0);
    world.run_authoritative(|w| update_combat(w, DT));
    assert!(world.projectiles.is_empty());
    assert_eq!(world.projectiles.capacity_bytes(), capacity);
    world.projectiles.push(shot(123, 1));
    world.run_authoritative(|w| update_combat(w, DT));
    let row = world.projectiles.row(0);
    assert_eq!((row.id, row.lifetime, row.pierce), (123, 1.0 - DT, 1));
    assert_eq!(world.simulation_rng_preview(), rng);
}

#[test]
fn chain_jumps_use_grid_order_live_health_and_an_exclusive_radius() {
    use anti_vs_sim::core::{
        MAP_HEIGHT, MAP_WIDTH,
        spatial_grid::{SpatialGrid, SpatialGridBackend},
    };
    use anti_vs_sim::ecs::world::LIGHTNING_ARC_LIFETIME as TTL;

    let origin = vec2(1000.0, 1000.0);
    let north = origin - 60.0 * Vec2::Y;
    let south = origin + 60.0 * Vec2::Y;
    // Exactly on the jump boundary from south; out of range from origin and north.
    let edge = south + 200.0 * Vec2::X;
    for backend in [
        SpatialGridBackend::DenseLinked,
        SpatialGridBackend::DenseCsr,
    ] {
        let mut world = World::seeded(17, false);
        world.spatial_grid = SpatialGrid::new_with_backend(MAP_WIDTH, MAP_HEIGHT, backend);
        assert!(world.add_coop_boss(7, vec2(400.0, 400.0), "guest", 0));
        let mut weak = MobEntity::new_test(19, north, 1);
        weak.health.current = 10.0;
        // North comes first in grid order despite its larger slot and ID.
        world.mobs.extend([
            MobEntity::new_test(10, origin, 1),
            MobEntity::new_test(11, south, 1),
            weak,
            MobEntity::new_test(12, edge, 1),
        ]);
        for mut p in [shot(901, 1), shot(701, 7)] {
            p.source_weapon = Some(WeaponType::ChainLightning);
            world.projectiles.push(p);
        }
        let mut log = Record::default();
        world.run_authoritative(|w| update_combat_with_presentation(&mut log, w, DT));

        assert_eq!(
            log.0,
            [
                Contact::Hit(origin, DamageType::True),
                Contact::Hit(origin, DamageType::True),
                Contact::ChainJump,
                Contact::Defeated(19),
            ]
        );
        assert_eq!(
            world.lightning_arcs(),
            &[
                (origin, north, TTL),
                (north, south, TTL),
                (origin, south, TTL),
            ]
        );
        let survivors = world
            .mobs
            .iter()
            .map(|m| (m.id, m.health.current, m.last_hit_boss_id))
            .collect::<Vec<_>>();
        assert_eq!(
            survivors,
            [(10, 50.0, Some(7)), (11, 62.5, Some(7)), (12, 100.0, None)]
        );
        let mut rng = Pcg32::new(17);
        let _ = rng.next_f64(); // One drop, no random tie-break.
        assert_eq!(world.simulation_rng_preview(), rng.next_u32());
    }
}
