use anti_vs_sim::core::spatial_grid::{SpatialGrid, SpatialGridBackend};
use anti_vs_sim::ecs::{mobs::MobTable, world::MobEntity};
use glam::{Vec2, vec2};

fn mob(id: usize, p: Vec2, owner: u8) -> MobEntity {
    let mut m = MobEntity::new_test(id, p, 1);
    m.vel = vec2(id as f32, -1.0);
    m.last_hit_boss_id = Some(owner);
    m.status.apply_poison_from(3.0, 2.0, Some(owner));
    m
}

fn nearby_ids(grid: &SpatialGrid, mobs: &MobTable, pos: Vec2) -> Vec<usize> {
    grid.query_nearby(pos, 32.0)
        .into_iter()
        .map(|idx| mobs.visible().ids()[idx])
        .collect()
}

#[test]
fn cached_slots_are_checked_after_remove_move_and_append() {
    let a = vec2(64.0, 64.0);
    let b = vec2(550.0, 64.0);
    let c = vec2(64.0, 550.0);
    let mut mobs: MobTable = [
        mob(37, a, 1),
        mob(91, b, 2),
        mob(12, a, 3),
        mob(84, c, 4),
    ]
    .into_iter()
    .collect();

    let mut backends = [
        SpatialGridBackend::HashedLinked,
        SpatialGridBackend::DenseLinked,
        SpatialGridBackend::DenseCsr,
    ]
    .map(|backend| SpatialGrid::new_with_backend(1024.0, 1024.0, backend));

    for (index, grid) in backends.iter_mut().enumerate() {
        grid.rebuild_from_positions(mobs.visible().positions());
        // The historical hashed linked list visits head first. Exact dense
        // backends deliberately agree on ascending slots within a cell.
        let expected = if index == 0 { [12, 37] } else { [37, 12] };
        assert_eq!(nearby_ids(grid, &mobs, a), expected);
        assert_eq!(nearby_ids(grid, &mobs, b), [91]);
    }
    assert!(backends[2].covers_slice(mobs.visible().positions(), |&p| p));

    let old_source_slot = 2;
    mobs.retain(|m| m.id != 37);
    assert!(!backends[2].covers_slice(mobs.visible().positions(), |&p| p));
    assert_eq!(mobs.visible().ids(), &[91, 12, 84]);
    assert_eq!(mobs.resolve(0, 37), None);
    let recovered = mobs.resolve(old_source_slot, 12).unwrap();
    assert_eq!(recovered, 1);
    assert_eq!(mobs.row(recovered).last_hit_boss_id, Some(3));
    assert_eq!(mobs.row(recovered).vel, vec2(12.0, -1.0));
    // The reserve, append and move return len to its original value but not its old cells.
    mobs.reserve(16);
    let reserve_bytes = mobs.capacity_bytes();
    mobs.positions_mut()[recovered] = b;
    mobs.push(mob(202, a, 5));
    assert!(!backends[2].covers_slice(mobs.visible().positions(), |&p| p));

    for (index, grid) in backends.iter_mut().enumerate() {
        grid.rebuild_from_positions(mobs.visible().positions());
        assert_eq!(nearby_ids(grid, &mobs, a), [202]);
        let expected = if index == 0 { [12, 91] } else { [91, 12] };
        assert_eq!(nearby_ids(grid, &mobs, b), expected);
        assert_eq!(nearby_ids(grid, &mobs, c), [84]);
    }
    assert!(backends[2].covers_slice(mobs.visible().positions(), |&p| p));
    assert_eq!(mobs.resolve(old_source_slot, 12), Some(recovered));

    mobs.truncate(2);
    assert_eq!(mobs.visible().ids(), &[91, 12]);
    assert_eq!(mobs.resolve(2, 84), None);
    mobs.clear();
    assert_eq!(mobs.capacity_bytes(), reserve_bytes);
    assert!(mobs.get(0).is_none());
    assert!(mobs.visible().ids().is_empty());
    assert!(mobs.visible().positions().is_empty());
    assert!(mobs.resistances().is_empty());
    assert!(mobs.speeds().is_empty());
    mobs.push(mob(9, c, 6));
    for grid in &mut backends {
        grid.rebuild_from_positions(mobs.visible().positions());
        assert_eq!(nearby_ids(grid, &mobs, c), [9]);
        assert!(nearby_ids(grid, &mobs, a).is_empty());
    }
}
