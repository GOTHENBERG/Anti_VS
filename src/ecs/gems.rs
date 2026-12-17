use super::world::SoulGemEntity;
use glam::Vec2;

super::table::packed_table! {
    GemTable, SoulGemEntity, GemRef, GemMut, GemIterMut {
        copy {
            id: usize,
            pos: Vec2,
            xp_value: f32,
            is_magnet: bool, // Спец-предмет "Магнит",
        }
        borrow {
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::world::World;

    #[test]
    fn batch_keeps_drop_order_and_reserves_only_issued_ids() {
        for (live, count) in [(4, 8), (64, 128), (350, 512)] {
            let mut world = World::seeded(202, true);
            let rng = world.simulation_rng_preview();
            let next = world.next_entity_id;
            let gem = |id, i| SoulGemEntity {
                id,
                pos: Vec2::new(i as f32, 0.0),
                xp_value: i as f32 + 0.5,
                is_magnet: i % 3 == 0,
            };
            world.insert_dropped_gem(gem(7, 1));
            world.gems.clear(); // already issued, even though the gem is gone
            world.gems.push(gem(usize::MAX, 2));
            world.gems.push(gem(3, 3));
            for i in 2..live {
                world.gems.push(gem(10_000 + i, i));
            }

            // Live ID, retired ID, fresh ID, and two collisions within this batch.
            let ids = [3, 7, 9, 9, usize::MAX - 1];
            let mut drops: Vec<_> = (0..count)
                .map(|i| gem(ids.get(i).copied().unwrap_or(100 + i), i))
                .collect();
            world.append_dropped_gems(&mut drops, &mut Vec::new());
            assert!(drops.is_empty());
            assert_eq!(world.gems.len(), live + count);
            let max = usize::MAX;
            let expected = [max - 1, max - 2, 9, max - 3, max - 4];
            for i in 0..count {
                let row = world.gems.row(live + i);
                assert_eq!(row.id, expected.get(i).copied().unwrap_or(100 + i));
                assert_eq!(row.pos, Vec2::new(i as f32, 0.0));
                assert_eq!(row.xp_value, i as f32 + 0.5);
                assert_eq!(row.is_magnet, i % 3 == 0);
            }

            world.gems.clear();
            world.insert_dropped_gem(gem(3, 0)); // a raw row was never issued
            world.insert_dropped_gem(gem(9, 1)); // a batch ID stays reserved
            assert_eq!(&world.gems.id[..], &[3, max - 5]);
            assert_eq!(world.next_entity_id, next);
            assert_eq!(world.simulation_rng_preview(), rng);
        }
    }

    #[test]
    fn reused_index_remembers_capacity_not_old_live_ids() {
        let mut world = World::seeded(410, true);
        let rng = world.simulation_rng_preview();
        let next = world.next_entity_id;
        let gem = |id| SoulGemEntity { id, pos: Vec2::ZERO, xp_value: 1.0, is_magnet: false };
        let mut index = vec![42, 55, usize::MAX]; // leftover spatial slots are discarded

        for id in 300..363 { world.gems.push(gem(id)); }
        world.gems.push(gem(42));
        let mut first: Vec<_> = (1000..1128).map(gem).collect();
        world.append_dropped_gems(&mut first, &mut index);
        assert!(index.is_empty());
        let capacity = index.capacity();
        assert!(capacity >= 64);

        world.gems.clear();
        for id in 400..463 { world.gems.push(gem(id)); }
        world.gems.push(gem(55));
        let mut second: Vec<_> = [42, 55].into_iter().chain(2000..2126).map(gem).collect();
        world.append_dropped_gems(&mut second, &mut index);
        assert_eq!(world.gems.id[64], 42); // old raw row was cleared and never issued
        assert_eq!(world.gems.id[65], usize::MAX); // current raw row still owns 55
        assert!(index.is_empty());
        assert_eq!(index.capacity(), capacity);
        assert_eq!(world.next_entity_id, next);
        assert_eq!(world.simulation_rng_preview(), rng);
    }
}
