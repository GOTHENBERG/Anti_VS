use super::*;
use crate::ecs::{
    components::combat::Health,
    world::{MobEntity, PRIMARY_BOSS_ID},
};

const DT: f32 = 0.05;

#[derive(Default)]
struct AudioTrace(Vec<AudioEvent>);

impl PresentationSink for AudioTrace {
    fn enabled(&self) -> bool { true }

    fn emit(&mut self, event: PresentationEvent<'_>) {
        if let PresentationEvent::Audio(audio) = event {
            self.0.push(audio);
        }
    }
}

fn fire(world: &mut World) -> Vec<AudioEvent> {
    let before_rng = world.simulation_rng_preview();
    let mut trace = AudioTrace::default();
    world.run_authoritative(|w| update_enemy_mob_attacks_with_presentation(&mut trace, w, DT));
    assert_eq!(world.simulation_rng_preview(), before_rng);
    trace.0
}

fn add_mob(world: &mut World, pos: Vec2, tier: u8, timer: f32, hp: f32, target: Option<u8>) {
    let id = world.alloc_id();
    let mut mob = MobEntity::new_test(id, pos, tier);
    mob.attack_timer = timer;
    mob.health = Health::new(hp);
    mob.target_boss_id = target;
    mob.attack_count = 11;
    world.mobs.push(mob);
}

// Literal contract from the original branches, in deliberately non-tier order.
const CASTS: [(u8, f32, f32, f32, DamageType, f32, Option<WeaponType>); 6] = [
    (16, 2.4, 160., 320., DamageType::True, 20., Some(WeaponType::ExecutionerAxe)),
    (3, 2.0, 18., 230., DamageType::Physical, 9., None),
    (15, 1.8, 110., 300., DamageType::Fire, 14., None),
    (7, 2.2, 35., 260., DamageType::Fire, 14., None),
    (11, 1.6, 48., 260., DamageType::True, 9., None),
    (8, 2.8, 70., 280., DamageType::True, 20., Some(WeaponType::ExecutionerAxe)),
];

#[test]
fn all_six_cast_in_slot_order_but_audio_stays_in_tier_order() {
    let mut world = World::seeded(492, true);
    let target = Vec2::new(1000., 1000.);
    let velocity = Vec2::new(140., -20.);
    world.bosses.boss_pos[0] = target;
    world.bosses.boss_vel[0] = velocity;
    for (slot, &(tier, _, _, _, _, _, _)) in CASTS.iter().enumerate() {
        add_mob(&mut world, target + Vec2::new(-48. + slot as f32 * 13., 120.),
                tier, [0., -0., -1.][slot % 3], 100.,
                (slot % 2 == 0).then_some(PRIMARY_BOSS_ID));
    }
    let first_projectile = world.next_entity_id;
    use AudioEvent::*;
    assert_eq!(fire(&mut world), [Volley03, Volley07, Volley08, Volley11, Volley15, Volley16]);
    assert_eq!(world.projectiles.len(), CASTS.len());
    for (slot, &(_, timer, damage, speed, damage_kind, radius, weapon)) in CASTS.iter().enumerate() {
        let mob = world.mobs.row(slot);
        let shot = world.projectiles.row(slot);
        let direction = crate::core::math::calculate_lead_direction(mob.pos, target, velocity, speed).unwrap();
        assert_eq!((shot.id, shot.pos, shot.prev_pos), (first_projectile + slot, mob.pos, mob.pos));
        assert_eq!(shot.vel.to_array().map(f32::to_bits), (direction * speed).to_array().map(f32::to_bits));
        assert_eq!((shot.damage, shot.damage_type, shot.radius, shot.source_weapon), (damage, damage_kind, radius, weapon));
        assert_eq!(shot.faction, Faction::Director);
        assert_eq!((shot.owner_boss_id, shot.pierce, shot.homing_strength), (None, 1, 0.));
        assert_eq!((shot.armor_penetration, shot.lifetime), (0.20, super::super::arena::CAST_LIFETIME));
        assert_eq!((mob.attack_timer.to_bits(), mob.attack_count, mob.health.current), (timer.to_bits(), 11, 100.));
    }
    let next = world.next_entity_id;
    assert_eq!(next, first_projectile + CASTS.len());
    assert!(fire(&mut world).is_empty(), "this phase does not decrement timers");
    assert_eq!(world.next_entity_id, next);
    assert_eq!(world.projectiles.len(), CASTS.len());
    for (slot, &(_, timer, _, _, _, _, _)) in CASTS.iter().enumerate() {
        assert_eq!(world.mobs.row(slot).attack_timer.to_bits(), timer.to_bits());
    }
}

#[test]
fn rejected_slots_keep_bits_and_strict_range_for_every_tier() {
    let mut world = World::seeded(202, true);
    let target = Vec2::new(4096., 4096.);
    world.bosses.boss_pos[0] = target;
    let nan = f32::from_bits(0x7fc0_1234);
    let mut expected_after = Vec::new();
    let mut selected_origins = Vec::new();
    for &(tier, fired_timer, _, _, _, _, _) in &CASTS {
        let range = crate::content::mobs::cast_range(tier).unwrap();
        for (distance, timer, hp, does_fire) in [
            (range, -0.0, 100., false),
            (range + 0.0625, -1.0, 100., false),
            (range - 0.0625, 0.25, 100., false),
            (range - 0.0625, -0.25, 0., false),
            (range - 0.0625, nan, 100., false),
            (range - 0.0625, f32::INFINITY, 100., false),
            (range - 0.0625, f32::NEG_INFINITY, 100., true),
        ] {
            let origin = target + Vec2::new(distance, 0.);
            add_mob(&mut world, origin, tier, timer, hp, Some(PRIMARY_BOSS_ID));
            expected_after.push(if does_fire { fired_timer } else { timer }.to_bits());
            if does_fire {
                selected_origins.push(origin);
            }
        }
    }
    add_mob(&mut world, target + Vec2::X, 1, -1.0, 100., None);
    expected_after.push((-1.0_f32).to_bits());
    // Dense mixed population: distant live cast-capable mobs and those on
    // cooldown should leave timers/IDs intact; dead and melee variants reject earlier.
    for i in 0..4096 {
        let tier = CASTS[i % CASTS.len()].0;
        let (pos, tier, timer, hp) = match i % 4 {
            0 => (target + Vec2::new(5., 0.), tier, 0.5, 100.),
            1 => (target + Vec2::new(1200., (i % 256) as f32), tier, -0.5, 100.),
            2 => (target + Vec2::new(5., 0.), tier, 0., 0.),
            _ => (target + Vec2::new(5., 0.), 1, 0., 100.),
        };
        add_mob(&mut world, pos, tier, timer, hp, None);
        expected_after.push(timer.to_bits());
    }
    let would_build_legacy_row = world.mobs.iter()
        .filter(|m| crate::content::mobs::cast_range(m.tier).is_some() && m.health.is_alive())
        .count();
    assert_eq!(would_build_legacy_row, 2084);
    let first_projectile = world.next_entity_id;
    assert_eq!(fire(&mut world).len(), CASTS.len());
    assert_eq!(world.mobs.iter().map(|m| m.attack_timer.to_bits()).collect::<Vec<_>>(), expected_after);
    assert!(world.mobs.iter().all(|m| m.attack_count == 11));
    assert_eq!(world.projectiles.len(), selected_origins.len());
    for (slot, (shot, pos)) in world.projectiles.iter().zip(selected_origins).enumerate() {
        assert_eq!((shot.id, shot.pos), (first_projectile + slot, pos));
    }
    assert_eq!(world.next_entity_id, first_projectile + CASTS.len());
    println!("ranged_matrix legacy_full_rows={would_build_legacy_row} shots={}", CASTS.len());
}

#[test]
fn assigned_target_wins_then_dead_target_falls_back_in_roster_order() {
    let mut world = World::seeded(202, true);
    world.bosses.boss_pos[0] = Vec2::new(1000., 1200.);
    assert!(world.add_coop_boss(2, Vec2::new(1150., 950.), "assigned", 0));
    assert!(world.add_coop_boss(7, Vec2::new(1300., 1200.), "tied", 0));
    add_mob(&mut world, Vec2::new(1150., 1200.), 3, 0., 100., Some(2));
    let first_projectile = world.next_entity_id;
    // The assigned living target is farther away; after death the two
    // survivors are equidistant. The earlier authoritative slot wins ties.
    for (i, (downed, expected)) in [
        (None, -Vec2::Y * 230.),
        (Some(1), -Vec2::X * 230.),
        (Some(0), Vec2::X * 230.),
    ].into_iter().enumerate() {
        if let Some(slot) = downed {
            world.bosses.boss_health[slot].current = 0.;
            *world.mobs.row_mut(0).attack_timer = 0.;
        }
        assert_eq!(fire(&mut world), [AudioEvent::Volley03]);
        assert_eq!(world.projectiles.len(), i + 1);
        let shot = world.projectiles.row(i);
        assert_eq!((shot.id, shot.vel), (first_projectile + i, expected));
        assert_eq!(world.mobs.row(0).attack_timer, 2.0);
        assert_eq!(world.mobs.row(0).target_boss_id, Some(2), "retargeting does not rewrite the assignment");
    }
    world.bosses.boss_health[2].current = 0.;
    *world.mobs.row_mut(0).attack_timer = -0.5;
    assert!(fire(&mut world).is_empty());
    assert_eq!(world.projectiles.len(), 3);
    assert_eq!(world.next_entity_id, first_projectile + 3);
    assert_eq!(world.mobs.row(0).attack_timer, -0.5);
}
