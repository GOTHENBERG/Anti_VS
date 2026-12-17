use super::*;
use crate::content::structures::{altar_spawn_interval, spawn_blood_altar};
use crate::ecs::{components::combat::Health, world::MobEntity};

const DT: f32 = 0.05;

#[derive(Debug, PartialEq)]
enum Event {
    Audio(AudioEvent),
    AltarBurst([u32; 2]),
    Spark { hit: [u32; 2], toward: [u32; 2] },
}

fn bits(pos: Vec2) -> [u32; 2] {
    pos.to_array().map(f32::to_bits)
}

#[derive(Default)]
struct Trace(Vec<Event>);

impl PresentationSink for Trace {
    fn enabled(&self) -> bool { true }

    fn emit(&mut self, event: PresentationEvent<'_>) {
        match event {
            PresentationEvent::Audio(audio) => self.0.push(Event::Audio(audio)),
            PresentationEvent::Cue(Cue::SoulLinkSpark { pos, toward }) => {
                self.0.push(Event::Spark { hit: bits(pos), toward: bits(toward) });
            }
            PresentationEvent::Burst { pos, tint: Tint::AltarSpawn, .. } => {
                self.0.push(Event::AltarBurst(bits(pos)));
            }
            _ => {}
        }
    }
}

// Meant for slack rings: XPBD does not move these Bosses. This reference
// intentionally retains the pre-refactor full-row accesses and traversal order.
fn legacy_contacts(trace: &mut dyn PresentationSink, world: &mut World, dt: f32) -> usize {
    let ring = SoulLinkRing::from_bosses(&world.bosses);
    let use_grid = !world.spatial_grid.is_empty() && world.spatial_grid.len() == world.mobs.len();
    let damage = 260.0 * dt;
    let mut rows = 0;
    let mut touched = false;
    for (ia, ib) in ring.edges() {
        let a = world.bosses.boss_pos[ia];
        let b = world.bosses.boss_pos[ib];
        assert!(a.distance(b) < MAX_SOUL_LINK_LENGTH);
        let bounds = (
            a.x.min(b.x) - 180.0, a.x.max(b.x) + 180.0,
            a.y.min(b.y) - 180.0, a.y.max(b.y) + 180.0,
        );
        let mobs = &mut world.mobs;
        let len = mobs.len();
        let mut visit = |slot| {
            let Some(mob) = mobs.get_mut(slot) else { return; };
            rows += 1;
            if !use_grid && (mob.pos.x < bounds.0 || mob.pos.x > bounds.1
                || mob.pos.y < bounds.2 || mob.pos.y > bounds.3)
            {
                return;
            }
            if !mob.health.is_alive() { return; }
            let (distance, hit) = dist_to_segment(mob.pos, a, b);
            if distance <= *mob.radius + 14.0 {
                mob.health.take_damage(damage);
                trace.cue(Cue::SoulLinkSpark { pos: hit, toward: mob.pos });
                touched |= damage > 0.0;
            }
        };
        if use_grid {
            world.spatial_grid.query_segment_thick(a, b, 176.0, &mut visit);
        } else {
            for slot in 0..len {
                visit(slot);
            }
        }
    }
    if touched { trace.push_audio(AudioEvent::LinkContact); }
    rows
}

fn make_world(bosses: usize) -> World {
    let mut world = World::seeded(202, true);
    world.bosses.boss_pos[0] = Vec2::new(1000., 1050.);
    for i in 1..bosses {
        assert!(world.add_coop_boss(1 + i as u8, Vec2::new(1000. + 90. * i as f32, 1050.), "ally", 0));
    }
    for slot in 0..bosses {
        world.bosses.boss_inventory[slot].weapons.clear();
    }
    world
}

fn add_mob(world: &mut World, pos: Vec2, hp: f32, radius: f32, owner: Option<u8>) {
    let id = world.alloc_id();
    let mut mob = MobEntity::new_test(id, pos, 1);
    mob.health = Health::new(hp);
    mob.radius = radius;
    mob.last_hit_boss_id = owner;
    mob.resistances.flat_armor = 1000.0;
    world.mobs.push(mob);
}

type MobContract = (usize, [u32; 2], u32, u32, Option<u8>, u32);

fn mob_contract(world: &World) -> Vec<MobContract> {
    world.mobs.iter().map(|m| (
        m.id, bits(m.pos), m.health.current.to_bits(), m.health.max.to_bits(),
        m.last_hit_boss_id, m.resistances.flat_armor.to_bits(),
    )).collect()
}

fn contact_count(trace: &Trace) -> usize {
    trace.0.iter().filter(|event| matches!(event, Event::Spark { .. })).count()
}

#[test]
fn soul_link_narrow_order_matches_legacy_in_grid_and_dense_fallback() {
    fn fixture(bosses: usize, grid: bool) -> World {
        let mut world = make_world(bosses);
        // Insert near slots out of spatial order. The middle target dies on
        // the first covering edge; later edges must read its new HP.
        add_mob(&mut world, Vec2::new(1080., 1049.), 100., 12., Some(2));
        add_mob(&mut world, Vec2::new(1040., 1050.), 8., 12., Some(1));
        add_mob(&mut world, Vec2::new(1020., 1051.), 100., 12., None);
        add_mob(&mut world, Vec2::new(1030., 1051.), 0., 12., Some(2));
        for i in 0..2048 {
            let near_miss = i % 4 == 0;
            let x = if near_miss { 1001. + (i % 120) as f32 } else { 3200. + (i % 80) as f32 };
            let y = if near_miss { 1090. + (i % 100) as f32 } else { 3700. + (i / 80) as f32 };
            add_mob(&mut world, Vec2::new(x, y), 100., 12., None);
        }
        if grid { world.rebuild_spatial_grid(); }
        world
    }

    for bosses in [1, 2, 4, 8] {
        for grid in [true, false] {
            let mut actual = fixture(bosses, grid);
            let mut reference = fixture(bosses, grid);
            let mut actual_trace = Trace::default();
            let mut reference_trace = Trace::default();
            let prior_rng = actual.simulation_rng_preview();
            let prior_bosses = actual.bosses.boss_pos.to_vec();
            let wide_rows = reference.run_authoritative(|world| legacy_contacts(&mut reference_trace, world, DT));
            actual.run_authoritative(|world| update_soul_link_with_presentation(&mut actual_trace, world, DT));
            assert_eq!(actual_trace.0, reference_trace.0, "bosses={bosses}, grid={grid}");
            assert_eq!(mob_contract(&actual), mob_contract(&reference));
            assert_eq!(actual.bosses.boss_pos.to_vec(), prior_bosses);
            assert_eq!(actual.simulation_rng_preview(), prior_rng);
            assert_eq!(actual.simulation_rng_preview(), reference.simulation_rng_preview());
            let contacts = contact_count(&actual_trace);
            if bosses == 1 {
                assert_eq!((wide_rows, contacts), (0, 0));
            } else {
                assert!(wide_rows > 100 && contacts >= 3 && contacts < wide_rows);
                assert_eq!(actual.mobs.row(1).health.current, 0.0);
                assert_eq!(actual.mobs.row(1).last_hit_boss_id, Some(1));
            }
            println!("soul_link_matrix bosses={bosses} grid={grid} legacy_full_rows={wide_rows} contacts={contacts}");
        }
    }
}

#[test]
fn soul_link_narrow_boundary_hp_and_cues_preserve_legacy_semantics() {
    for grid in [true, false] {
        for dt in [DT, 0.0] {
            let mut world = make_world(2);
            world.bosses.boss_inventory[0].astral_cloak_charges = 2;
            // Inclusive radius + 14, next test point outside, already dead,
            // and a large-radius Hero geometry at the edge of query padding.
            for (x, y, hp, radius) in [
                (1020., 1076., 100., 12.),
                (1030., 1076.03125, 100., 12.),
                (1040., 1051., 0., 12.),
                (1050., 1224., 100., 160.),
            ] {
                add_mob(&mut world, Vec2::new(x, y), hp, radius, Some(2));
            }
            if grid { world.rebuild_spatial_grid(); }
            let rng = world.simulation_rng_preview();
            let mut trace = Trace::default();
            world.run_authoritative(|world| update_soul_link_with_presentation(&mut trace, world, dt));
            assert_eq!(contact_count(&trace), 2);
            assert_eq!(trace.0.last().is_some_and(|v| *v == Event::Audio(AudioEvent::LinkContact)), dt > 0.0);
            assert_eq!(world.mobs.row(0).health.current, 100. - 260. * dt);
            assert_eq!(world.mobs.row(1).health.current, 100.);
            assert_eq!(world.mobs.row(2).health.current, 0.);
            assert_eq!(world.mobs.row(3).health.current, 100. - 260. * dt);
            assert!(world.mobs.iter().all(|m| m.last_hit_boss_id == Some(2) && m.resistances.flat_armor == 1000.0));
            assert_eq!(world.bosses.boss_inventory[0].astral_cloak_charges, 2);
            assert_eq!(world.simulation_rng_preview(), rng);
        }
    }
}

#[test]
fn soul_link_narrow_real_altar_wave_precedes_stale_grid_fallback() {
    fn fixture() -> World {
        let mut world = make_world(2);
        world.bosses.boss_pos[1] = Vec2::new(1700., 1050.);
        add_mob(&mut world, Vec2::new(1100., 1050.), 100., 12., Some(2));
        add_mob(&mut world, Vec2::new(4400., 4400.), 100., 12., None);
        world.rebuild_spatial_grid();
        spawn_blood_altar(&mut world, Vec2::new(1350., 1050.));
        world.structures.spawn_timer[0] = altar_spawn_interval(1);
        assert_eq!(world.mobs.len(), world.spatial_grid.len());
        world
    }

    let mut actual = fixture();
    let mut reference = fixture();
    let mut actual_trace = Trace::default();
    let mut reference_trace = Trace::default();
    let original_rng = actual.simulation_rng_preview();
    let prior_grid_count = actual.spatial_grid.len();
    let mut spawned = Vec::new();
    let old_rows = reference.run_authoritative(|world| {
        super::super::skills::update_world_structures_with_presentation(&mut reference_trace, world, DT);
        assert_eq!(world.spatial_grid.len(), prior_grid_count);
        assert_eq!(world.mobs.len(), prior_grid_count + 2);
        spawned.extend(mob_contract(world).into_iter().skip(prior_grid_count));
        legacy_contacts(&mut reference_trace, world, DT)
    });
    actual.run_authoritative(|world| update_all_boss_effects_with_presentation(&mut actual_trace, world, DT));
    assert_eq!(old_rows, 4);
    assert_eq!(actual.spatial_grid.len(), prior_grid_count, "no early grid rebuild");
    assert_eq!(actual.mobs.len(), prior_grid_count + 2);
    assert_eq!(actual_trace.0, reference_trace.0);
    assert_eq!(actual_trace.0[0], Event::Audio(AudioEvent::AltarWave));
    assert!(matches!(actual_trace.0[1], Event::AltarBurst(_)));
    assert_eq!(actual_trace.0.last(), Some(&Event::Audio(AudioEvent::LinkContact)));
    assert_eq!(contact_count(&actual_trace), 3, "both freshly spawned mobs must be sliced");
    let actual_mobs = mob_contract(&actual);
    assert_eq!(actual_mobs, mob_contract(&reference));
    for (now, old) in actual_mobs[prior_grid_count..].iter().zip(spawned) {
        assert_eq!((now.0, now.1, now.4), (old.0, old.1, None));
        assert_eq!(now.2, (f32::from_bits(old.2) - 260. * DT).to_bits());
    }
    assert_eq!(actual.mobs.row(0).last_hit_boss_id, Some(2));
    assert_ne!(actual.simulation_rng_preview(), original_rng, "the real altar wave consumes RNG");
    assert_eq!(actual.simulation_rng_preview(), reference.simulation_rng_preview(), "the link consumes no RNG");
}

