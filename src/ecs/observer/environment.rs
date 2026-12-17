//! Child of observer.rs; logical environmental state and separate derived witnesses.
use super::{Atom, Fields, World, faction_tag};
use crate::core::spatial_grid::SpatialGridBackend;

pub(super) fn capture(out: &mut Fields, world: &World) {
    out.u32("rules.boss_decision_ticks", world.match_rules.boss_decision().ticks());
    out.index("acid_pools.next_id", world.acid_pools.observer_next_id());
    out.index("directors.count", world.directors.len());
    for (slot, row) in world.directors.iter().enumerate() {
        let crate::ecs::directors::DirectorRef { id: _, points: _, income_rate: _, total_points_spent: _, income_timer: _, squad_cooldowns: _, altar_cooldown: _, altar_max_cooldown: _, altar_tier_cooldowns: _, wall_cooldown: _, wall_max_cooldown: _, time_since_last_spawn: _, total_mobs_spawned: _, mob_page: _, grade_fury: _, grade_carapace: _, grade_pestilence: _, hero_cooldown: _, hero_max_cooldown: _, row_lifetime: _ } = row;
        let p = format!("directors[{slot}]");
        out.u8(format!("{p}.id"), row.id);
        out.bits(format!("{p}.points"), row.points);
        out.bits(format!("{p}.income_rate"), row.income_rate);
        out.bits(format!("{p}.total_points_spent"), row.total_points_spent);
        out.bits(format!("{p}.income_timer"), row.income_timer);
        out.index(format!("{p}.squad_cooldowns.count"), row.squad_cooldowns.len());
        for (i, value) in row.squad_cooldowns.iter().copied().enumerate() {
            out.bits(format!("{p}.squad_cooldowns[{i}]"), value);
        }
        out.bits(format!("{p}.altar_cooldown"), row.altar_cooldown);
        out.bits(format!("{p}.altar_max_cooldown"), row.altar_max_cooldown);
        out.index(format!("{p}.altar_tier_cooldowns.count"), row.altar_tier_cooldowns.len());
        for (i, value) in row.altar_tier_cooldowns.iter().copied().enumerate() {
            out.bits(format!("{p}.altar_tier_cooldowns[{i}]"), value);
        }
        out.bits(format!("{p}.wall_cooldown"), row.wall_cooldown);
        out.bits(format!("{p}.wall_max_cooldown"), row.wall_max_cooldown);
        out.bits(format!("{p}.time_since_last_spawn"), row.time_since_last_spawn);
        out.index(format!("{p}.total_mobs_spawned"), row.total_mobs_spawned);
        out.u8(format!("{p}.mob_page"), row.mob_page);
        out.u32(format!("{p}.grade_fury"), row.grade_fury);
        out.u32(format!("{p}.grade_carapace"), row.grade_carapace);
        out.u32(format!("{p}.grade_pestilence"), row.grade_pestilence);
        out.bits(format!("{p}.hero_cooldown"), row.hero_cooldown);
        out.bits(format!("{p}.hero_max_cooldown"), row.hero_max_cooldown);
    }
    out.index("structures.count", world.structures.len());
    for (slot, row) in world.structures.iter().enumerate() {
        let crate::ecs::structures::StructureRef { id: _, pos: _, faction: _, radius: _, structure_type: _, pulse_timer: _, spawn_timer: _, lifetime: _, max_lifetime: _, is_active: _, state_timer: _, health: _, resistances: _, row_lifetime: _ } = row;
        let crate::ecs::components::combat::Health { current: _, max: _ } = row.health;
        let crate::ecs::components::combat::Resistances { flat_armor: _, physical_res: _, fire_res: _, ice_res: _, poison_res: _, holy_res: _ } = row.resistances;
        let p = format!("structures[{slot}]");
        out.index(format!("{p}.id"), row.id);
        out.vec2(&format!("{p}.pos"), row.pos);
        out.u8(format!("{p}.faction"), faction_tag(row.faction));
        out.bits(format!("{p}.radius"), row.radius);
        out.u8(format!("{p}.structure_type"), row.structure_type);
        out.bits(format!("{p}.pulse_timer"), row.pulse_timer);
        out.bits(format!("{p}.spawn_timer"), row.spawn_timer);
        out.bits(format!("{p}.lifetime"), row.lifetime);
        out.bits(format!("{p}.max_lifetime"), row.max_lifetime);
        out.flag(format!("{p}.is_active"), row.is_active);
        out.bits(format!("{p}.state_timer"), row.state_timer);
        out.bits(format!("{p}.health.current"), row.health.current);
        out.bits(format!("{p}.health.max"), row.health.max);
        out.bits(format!("{p}.resistances.flat_armor"), row.resistances.flat_armor);
        out.bits(format!("{p}.resistances.physical_res"), row.resistances.physical_res);
        out.bits(format!("{p}.resistances.fire_res"), row.resistances.fire_res);
        out.bits(format!("{p}.resistances.ice_res"), row.resistances.ice_res);
        out.bits(format!("{p}.resistances.poison_res"), row.resistances.poison_res);
        out.bits(format!("{p}.resistances.holy_res"), row.resistances.holy_res);
    }
    out.index("gems.count", world.gems.len());
    for (slot, row) in world.gems.iter().enumerate() {
        let crate::ecs::gems::GemRef { id: _, pos: _, xp_value: _, is_magnet: _, row_lifetime: _ } = row;
        let p = format!("gems[{slot}]");
        out.index(format!("{p}.id"), row.id);
        out.vec2(&format!("{p}.pos"), row.pos);
        out.bits(format!("{p}.xp_value"), row.xp_value);
        out.flag(format!("{p}.is_magnet"), row.is_magnet);
    }
    out.index("acid_pools.count", world.acid_pools.len());
    for (slot, row) in world.acid_pools.iter().enumerate() {
        let crate::ecs::acid_pools::AcidPoolRef { id: _, pos: _, radius: _, lifetime: _, dps: _, corrosive: _, is_director_source: _, owner_boss_id: _, row_lifetime: _ } = row;
        let p = format!("acid_pools[{slot}]");
        out.index(format!("{p}.id"), row.id);
        out.vec2(&format!("{p}.pos"), row.pos);
        out.bits(format!("{p}.radius"), row.radius);
        out.bits(format!("{p}.lifetime"), row.lifetime);
        out.bits(format!("{p}.dps"), row.dps);
        out.flag(format!("{p}.corrosive"), row.corrosive);
        out.flag(format!("{p}.is_director_source"), row.is_director_source);
        out.maybe_u8(&format!("{p}.owner_boss_id"), row.owner_boss_id);
    }
    out.index("black_holes.count", world.black_holes.len());
    for (slot, row) in world.black_holes.iter().enumerate() {
        let crate::ecs::black_holes::BlackHoleRef { id: _, owner_id: _, center_pos: _, radius: _, orbit_angle: _, orbit_dist: _, orbit_speed: _, duration: _, is_active: _, spin_angle: _, row_lifetime: _ } = row;
        let p = format!("black_holes[{slot}]");
        out.index(format!("{p}.id"), row.id);
        out.index(format!("{p}.owner_id"), row.owner_id);
        out.vec2(&format!("{p}.center_pos"), row.center_pos);
        out.bits(format!("{p}.radius"), row.radius);
        out.bits(format!("{p}.orbit_angle"), row.orbit_angle);
        out.bits(format!("{p}.orbit_dist"), row.orbit_dist);
        out.bits(format!("{p}.orbit_speed"), row.orbit_speed);
        out.bits(format!("{p}.duration"), row.duration);
        out.flag(format!("{p}.is_active"), row.is_active);
    }
}

/// Replicated but presentation-only phase, not authoritative gameplay.
pub(super) fn capture_presentation(out: &mut Fields, world: &World) {
    out.index("presentation.black_holes.count", world.black_holes.len());
    for (slot, row) in world.black_holes.iter().enumerate() {
        let p = format!("presentation.black_holes[{slot}]");
        out.index(format!("{p}.id"), row.id);
        out.bits(format!("{p}.spin_angle"), row.spin_angle);
    }
}

/// Keep this stream separate from authoritative field/digest equality.
pub(super) fn capture_derived(out: &mut Fields, world: &World) {
    let grid = &world.spatial_grid;
    let backend = match grid.backend() {
        SpatialGridBackend::HashedLinked => 0,
        SpatialGridBackend::DenseLinked => 1,
        SpatialGridBackend::DenseCsr => 2,
    };
    out.u8("derived.grid.backend", backend);
    out.index("derived.grid.cols", grid.cols());
    out.index("derived.grid.rows", grid.rows());
    out.bits("derived.grid.cell_size", grid.cell_size());
    out.index("derived.grid.indexed_count", grid.len());
    let positions = world.mobs.visible().positions();
    out.flag("derived.grid.csr_coverage_supported", backend == 2);
    if backend == 2 {
        out.flag("derived.grid.covers_current_positions", grid.covers_slice(positions, |&position| position));
    }
    let cells = grid.active_coords();
    out.index("derived.grid.active.count", cells.len());
    for (i, (x, y)) in cells.into_iter().enumerate() {
        let p = format!("derived.grid.active[{i}]");
        out.index(format!("{p}.x"), x);
        out.index(format!("{p}.y"), y);
        let mut count = 0;
        grid.for_each_in_cell(x, y, |slot| {
            let item = format!("{p}.candidates[{count}]");
            out.index(format!("{item}.slot"), slot);
            let id = world.mobs.visible().ids().get(slot).copied();
            out.maybe_index(&format!("{item}.current_id"), id);
            let same_cell = positions.get(slot).and_then(|&pos| grid.get_cell_coords(pos)) == Some((x, y));
            out.flag(format!("{item}.current_position_matches_cell"), same_cell);
            count += 1;
            true
        });
        out.index(format!("{p}.candidates.count"), count);
    }
    let crowd = &world.crowd_grid;
    out.index("derived.crowd.cols", crowd.cols);
    out.index("derived.crowd.rows", crowd.rows);
    out.bits("derived.crowd.cell_size", crowd.cell_size);
    out.flag("derived.crowd.active", crowd.is_active());
    let (indices, min_x, max_x, min_y, max_y, lanes) = crowd.observer_logical_parts();
    out.maybe_index("derived.crowd.bounds.min_x", (min_x != usize::MAX).then_some(min_x));
    out.index("derived.crowd.bounds.max_x", max_x);
    out.maybe_index("derived.crowd.bounds.min_y", (min_y != usize::MAX).then_some(min_y));
    out.index("derived.crowd.bounds.max_y", max_y);
    out.index("derived.crowd.active_indices.count", indices.len());
    for (i, &index) in indices.iter().enumerate() {
        out.index(format!("derived.crowd.active_indices[{i}]"), index);
    }
    for (name, lane) in ["density", "blurred", "grad_x", "grad_y", "sat"].into_iter().zip(lanes) {
        let p = format!("derived.crowd.{name}");
        record_derived_lane(out, &p, lane);
    }
}


/// Exactly reconstructible: implicit +0 outside serialized runs, zero sign remains a bit.
/// Never samples/truncates the previous field; all values needed for a later query survive.
fn record_derived_lane(out: &mut Fields, path: &str, lane: &[f32]) {
    out.index(format!("{path}.full_len"), lane.len());
    let mut first = 0;
    let mut output_run = 0;
    while first < lane.len() {
        let bits = lane[first].to_bits();
        let mut end = first + 1;
        while end < lane.len() && lane[end].to_bits() == bits { end += 1; }
        if bits != 0 {
            out.put(format!("{path}.runs[{output_run}]"), Atom::BitRun {
                start: first as u64, len: (end - first) as u64, bits,
            });
            output_run += 1;
        }
        first = end;
    }
    out.index(format!("{path}.runs.count"), output_run);
}

#[cfg(test)]
#[test]
fn derived_lane_rle_is_lossless_including_signed_zero_and_distinct_nan_payloads() {
    let nan_a = f32::from_bits(0x7fc0_0001);
    let nan_b = f32::from_bits(0x7fc0_5071);
    let original = [0.0, -0.0, -0.0, 0.0, 1.5, 1.5, nan_a, nan_a, nan_b, nan_a, 0.0];
    let mut fields = Fields::default();
    record_derived_lane(&mut fields, "derived.fixture", &original);
    assert_eq!(fields.0[0].value, Atom::U64(original.len() as u64));
    let mut recovered = vec![0u32; original.len()];
    let mut earlier_end = 0;
    for field in &fields.0[1..fields.0.len()-1] {
        let Atom::BitRun { start, len, bits } = field.value else { panic!("expected a run"); };
        let start = start as usize;
        let end = start + len as usize;
        assert!(earlier_end <= start && start < end && bits != 0);
        recovered[start..end].fill(bits);
        earlier_end = end;
    }
    assert_eq!(recovered, original.map(f32::to_bits));
    assert_eq!(fields.0.last().unwrap().value, Atom::U64(5));
}
