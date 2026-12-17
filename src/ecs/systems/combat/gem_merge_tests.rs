use super::*;
use crate::ecs::{gems::GemTable, world::MobEntity};

type GemBits = (usize, [u32; 2], u32, bool);

fn gem(id: usize, x: f32, y: f32, xp_value: f32, is_magnet: bool) -> SoulGemEntity {
    SoulGemEntity { id, pos: Vec2::new(x, y), xp_value, is_magnet }
}

fn snapshot(gems: &GemTable) -> Vec<GemBits> {
    gems.iter().map(|g| (g.id, g.pos.to_array().map(f32::to_bits),
                         g.xp_value.to_bits(), g.is_magnet)).collect()
}

// The pre-refactor grouping and compaction. Do not share selection or
// reduction with the production path: its slot order and f32 bits are the oracle.
fn legacy_compress(gems: &mut GemTable, cell: f32, boss: Vec2, keys: &mut Vec<(u64, usize)>) -> usize {
    let row_reads = 2 * gems.len();
    let min_dist_sq = 150.0 * 150.0;
    let inv_cell = 1.0 / cell.max(1.0);
    keys.clear();
    keys.reserve(gems.len());
    for (i, g) in gems.iter().enumerate() {
        if g.is_magnet || g.xp_value <= 0.0 || g.pos.distance_squared(boss) < min_dist_sq {
            continue;
        }
        let x = (g.pos.x.max(0.0) * inv_cell).floor() as u32;
        let y = (g.pos.y.max(0.0) * inv_cell).floor() as u32;
        keys.push((((x as u64) << 32) | (y as u64), i));
    }
    keys.sort_unstable_by_key(|&(key, _)| key);
    let mut idx = 0;
    while idx < keys.len() {
        let (key, rep) = keys[idx];
        let mut m0 = gems.xp_value[rep];
        let mut m1 = gems.pos[rep] * m0;
        idx += 1;
        while idx < keys.len() && keys[idx].0 == key {
            let member = keys[idx].1;
            let xp = gems.xp_value[member];
            m0 += xp;
            m1 += gems.pos[member] * xp;
            gems.xp_value[member] = 0.0;
            idx += 1;
        }
        if m0 > 0.0 {
            gems.pos[rep] = m1 / m0;
            gems.xp_value[rep] = m0;
        }
    }
    gems.retain(|g| g.is_magnet || g.xp_value > 0.0);
    row_reads
}

fn legacy_merge(gems: &mut GemTable, max: usize, boss: Vec2, keys: &mut Vec<(u64, usize)>) {
    if gems.len() <= max { return; }
    legacy_compress(gems, 70.0, boss, keys);
    if gems.len() > max { legacy_compress(gems, 140.0, boss, keys); }
}

#[test]
fn exact_boundary_magnet_and_stable_representative_keep_f32_bits() {
    let mut actual: GemTable = [
        gem(31, 1149.9375, 1050., 20., false), // protected by the primary Boss radius
        gem(90, 1160., 1050., 1., false),     // tied cell, first input
        gem(60, 1175., 1050., -0., true),     // magnet survives even with zero XP
        gem(15, 1150., 1050., 3., false),     // exactly 150 away: eligible
        gem(71, 1150., 1050., -0., false),    // zero ordinary XP is removed
        gem(12, 1700., 1050., 4., false),
    ].into_iter().collect();
    let mut expected = actual.clone();
    let boss = Vec2::new(1000., 1050.);
    let mut reference_keys = vec![(0, usize::MAX)];
    let mut keys = reference_keys.clone();
    legacy_compress(&mut expected, 70.0, boss, &mut reference_keys);
    compress_gems_grid(&mut actual, 70.0, boss, &mut keys);
    assert_eq!(keys, reference_keys);
    assert_eq!(snapshot(&actual), snapshot(&expected));
    assert_eq!(&actual.id[..], &[31, 90, 60, 12]);
    assert_eq!(actual.pos[0], Vec2::new(1149.9375, 1050.));
    assert_eq!(actual.pos[1].to_array().map(f32::to_bits), [1152.5_f32.to_bits(), 1050.0_f32.to_bits()]);
    assert_eq!(actual.xp_value[1].to_bits(), 4.0_f32.to_bits());
    assert_eq!((actual.pos[2], actual.is_magnet[2], actual.xp_value[2].to_bits()), (Vec2::new(1175., 1050.), true, (-0.0_f32).to_bits()));
}

#[test]
fn actual_350_gate_is_strict_and_repeat_does_not_spend_rng_or_move_ids() {
    for count in [350, 351] {
        let mut world = World::seeded(492, true);
        let boss = Vec2::new(1000., 1000.);
        world.bosses.boss_pos[0] = boss;
        world.gems.extend((0..count).map(|i| gem(1000 + i, 4000., 4100., 1., false)));
        let mut expected = world.gems.clone();
        if count > 350 {
            legacy_merge(&mut expected, 300, boss, &mut Vec::new());
        }
        let rng = world.simulation_rng_preview();
        let next_id = world.next_entity_id;
        let mut scratch = CombatScratch::default();
        collect_live_boss_profiles(&world, &mut scratch.profiles);
        world.run_authoritative(|w| distribute_gem_xp_and_level_ups(&mut NoPresentation, w, &mut scratch));
        assert_eq!(world.gems.len(), if count == 350 { 350 } else { 1 });
        let after = snapshot(&world.gems);
        assert_eq!(after, snapshot(&expected));
        let capacity = scratch.gem_cell_keys.capacity();
        world.run_authoritative(|w| distribute_gem_xp_and_level_ups(&mut NoPresentation, w, &mut scratch));
        assert_eq!(snapshot(&world.gems), after);
        assert_eq!(scratch.gem_cell_keys.capacity(), capacity);
        assert_eq!(world.simulation_rng_preview(), rng);
        assert_eq!(world.next_entity_id, next_id);
    }
}

#[test]
fn overloaded_two_passes_match_ids_survivor_order_and_weighted_f32_bits() {
    let boss = Vec2::new(1000., 1000.);
    let mut actual = GemTable::new();
    for i in (0..208usize).rev() {
        let x = 2800. + 140. * (i % 13) as f32;
        let y = 4200. + 140. * (i / 13) as f32 + 30.;
        let id = 1000 + i * 8;
        actual.push(gem(id + 3, x + 25., y, 1.125 + (i % 16) as f32 / 8., false));
        if i % 9 == 0 {
            actual.push(gem(id + 1, x + 38., y, 0.375, false)); // unequal XP but equal fine key
        }
        actual.push(gem(id + 6, x + 95., y, 2.75, false));
        if i % 13 == 4 {
            actual.push(gem(id + 2, x + 31., y, 0., true));
        }
        if i % 29 == 0 {
            actual.push(gem(id + 4, x + 26., y, 0., false));
        }
    }
    let initial = snapshot(&actual);
    let sum_xp = |rows: &GemTable| rows.xp_value.iter().map(|&x| f64::from(x)).sum::<f64>();
    let initial_xp = sum_xp(&actual);
    let mut oracle = actual.clone();
    let mut oracle_keys = Vec::new();
    let start_count = actual.len();
    let reads_fine = legacy_compress(&mut oracle, 70.0, boss, &mut oracle_keys);
    let count_fine = oracle.len();
    assert!(count_fine > 300 && count_fine < start_count);
    let reads_coarse = legacy_compress(&mut oracle, 140.0, boss, &mut oracle_keys);
    assert!(oracle.len() < 300);
    let mut keys = vec![(42, usize::MAX)];
    merge_excess_gems(&mut actual, 300, boss, &mut keys);
    assert_eq!(keys, oracle_keys, "same equal-key order and indices through both passes");
    let result = snapshot(&actual);
    assert_eq!(result, snapshot(&oracle), "each ID, position/XP bit, flag and slot order");
    assert_eq!(sum_xp(&actual), initial_xp);
    let surviving: std::collections::HashSet<_> = result.iter().map(|row| row.0).collect();
    let stable_ids: Vec<_> = initial.iter().filter(|row| surviving.contains(&row.0)).map(|row| row.0).collect();
    assert_eq!(&actual.id[..], &stable_ids);
    assert_eq!(result.iter().filter(|row| row.3).collect::<Vec<_>>(),
               initial.iter().filter(|row| row.3).collect::<Vec<_>>());
    println!("gem_merge_matrix legacy_full_rows={} initial={} after_fine={} survivors={}",
             reads_fine + reads_coarse, start_count, count_fine, actual.len());
}

#[derive(Default)]
struct Defeats(Vec<usize>);

impl PresentationSink for Defeats {
    fn enabled(&self) -> bool { true }
    fn emit(&mut self, _: PresentationEvent<'_>) {}
    fn mob_defeated(&mut self, _: Vec2, _: f32, id: usize) { self.0.push(id); }
}

#[test]
fn real_death_drops_precede_merge_and_living_coop_pickup_keeps_rng_and_xp() {
    fn fixture(seed: u64) -> World {
        let mut w = World::seeded(seed, true);
        w.bosses.boss_pos[0] = Vec2::new(1000., 1000.);
        assert!(w.add_coop_boss(2, Vec2::new(1500., 1000.), "picker", 0));
        assert!(w.add_coop_boss(7, Vec2::new(2200., 1000.), "down", 0));
        w.bosses.boss_health[2].current = 0.;
        w.gems.extend((0..347).map(|i| gem(9000 + i, 4125., 4125., 1., false)));
        w.gems.push(gem(4000, 2200., 1000., 9., false));
        for (pos, tier, hp) in [(Vec2::new(4200., 4180.), 8, 0.),
                                (Vec2::new(1505., 1000.), 1, 0.),
                                (Vec2::new(3900., 3900.), 1, 99.)] {
            let id = w.alloc_id();
            let mut m = MobEntity::new_test(id, pos, tier);
            m.health.current = hp;
            w.mobs.push(m);
        }
        w.rebuild_spatial_grid();
        w
    }

    let mut plain_cases = 0;
    for seed in [7, 202, 492] {
        let mut actual = fixture(seed);
        let mut reference = fixture(seed);
        let ids: Vec<_> = actual.mobs.visible().ids().to_vec();
        let rng = actual.simulation_rng_preview();
        let mut a = CombatScratch::default();
        let mut b = CombatScratch::default();
        let mut pa = Defeats::default();
        let mut pb = Defeats::default();
        let mut picked_magnet = false;
        reference.run_authoritative(|w| {
            collect_live_boss_profiles(w, &mut b.profiles);
            collect_mob_deaths_and_drops(&mut pb, w, &mut b);
            assert_eq!(b.dropped_gems.iter().map(|g| g.id).collect::<Vec<_>>(),
                       vec![ids[0] * 3, ids[0] * 3 + 1, ids[0] * 3 + 2, ids[1] * 3]);
            picked_magnet = b.dropped_gems[3].is_magnet;
            w.append_dropped_gems(&mut b.dropped_gems, &mut b.nearby);
            assert_eq!(w.gems.len(), 352);
            legacy_merge(&mut w.gems, 300, w.bosses.boss_pos[0], &mut b.gem_cell_keys);
            assert!(w.gems.len() < 350, "production pickup must not merge the oracle twice");
            distribute_gem_xp_and_level_ups(&mut pb, w, &mut b);
        });
        actual.run_authoritative(|w| {
            collect_live_boss_profiles(w, &mut a.profiles);
            collect_mob_deaths_and_drops(&mut pa, w, &mut a);
            distribute_gem_xp_and_level_ups(&mut pa, w, &mut a);
        });
        assert_eq!(pa.0, ids[..2]);
        assert_eq!(pa.0, pb.0);
        assert_eq!(actual.mobs.visible().ids(), &ids[2..]);
        assert_eq!(snapshot(&actual.gems), snapshot(&reference.gems));
        assert_eq!(a.gem_cell_keys, b.gem_cell_keys);
        assert!(a.dropped_gems.is_empty() && a.nearby.is_empty());
        assert!(a.gem_cell_keys.capacity() >= 352);
        assert_ne!(actual.simulation_rng_preview(), rng, "death drops use the seeded stream");
        assert_eq!(actual.simulation_rng_preview(), reference.simulation_rng_preview());
        assert_eq!(actual.next_entity_id, reference.next_entity_id);
        let xp = |w: &World| w.bosses.boss_inventory.iter().map(|i| i.current_xp.to_bits()).collect::<Vec<_>>();
        assert_eq!(xp(&actual), xp(&reference));
        if picked_magnet {
            assert!(actual.gems.is_empty(), "ordinary live-player magnet behavior stays unchanged");
        } else {
            plain_cases += 1;
            assert_eq!(xp(&actual), [1.8_f32.to_bits(), 1.8_f32.to_bits(), 0.0_f32.to_bits()]);
            assert!(actual.gems.id.contains(&4000), "a downed Boss does not collect nearby XP");
            assert!(!actual.gems.id.contains(&(ids[1] * 3)), "the living ally collected this drop");
        }
    }
    assert!(plain_cases > 0);
}
