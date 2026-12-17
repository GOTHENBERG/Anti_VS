use std::cell::Cell;

use super::sensors::{BOSS_GRID, BOSS_OBS_SIZE, DIRECTOR_INPUT_SIZE, visit_boss_mob_cells};
use crate::core::{MAP_HEIGHT, MAP_WIDTH};
use crate::ecs::world::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ablation {
    Baseline,
    BossDensity,
    BossTier,
    BossTitanSlotsZero,
    BossTitans,
    BossFarAllies,
    BossNoSpatialSummary,
    DirectorTitanSlotsZero,
    DirectorTitans,
    DirectorNoSpatialSummary,
}

impl Ablation {
    pub(super) const ALL: [Self; 10] = [
        Self::Baseline,
        Self::BossDensity,
        Self::BossTier,
        Self::BossTitanSlotsZero,
        Self::BossTitans,
        Self::BossFarAllies,
        Self::BossNoSpatialSummary,
        Self::DirectorTitanSlotsZero,
        Self::DirectorTitans,
        Self::DirectorNoSpatialSummary,
    ];

    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::BossDensity => "boss-density",
            Self::BossTier => "boss-tier",
            Self::BossTitanSlotsZero => "boss-titan-slots-zero",
            Self::BossTitans => "boss-titans",
            Self::BossFarAllies => "boss-far-allies",
            Self::BossNoSpatialSummary => "boss-no-spatial-summary",
            Self::DirectorTitanSlotsZero => "director-titan-slots-zero",
            Self::DirectorTitans => "director-titans",
            Self::DirectorNoSpatialSummary => "director-no-spatial-summary",
        }
    }

    pub(super) fn is_boss(self) -> bool {
        matches!(
            self,
            Self::BossDensity
                | Self::BossTier
                | Self::BossTitanSlotsZero
                | Self::BossTitans
                | Self::BossFarAllies
                | Self::BossNoSpatialSummary
        )
    }
}

thread_local! {
    static ACTIVE_ABLATION: Cell<Ablation> = const { Cell::new(Ablation::Baseline) };
}

/// Install a variant on the worker that runs the match. Normal extraction uses
/// the v12 vectors, even in an audit build.
pub(super) fn with_ablation<T>(variant: Ablation, run: impl FnOnce() -> T) -> T {
    struct Restore(Ablation);
    impl Drop for Restore {
        fn drop(&mut self) {
            ACTIVE_ABLATION.set(self.0);
        }
    }
    let _restore = Restore(ACTIVE_ABLATION.replace(variant));
    run()
}

const BOSS_CELL_COUNT: usize = BOSS_GRID * BOSS_GRID;
// The center wall cell is the Boss position itself. It is clear in the arena.
const BOSS_TITAN_CODE: usize = 87;

fn titan_presence(world: &World) -> [bool; 2] {
    let mut present = [false; 2];
    let mobs = world.mobs.visible();
    for (slot, &is_hero) in mobs.hero_flags().iter().enumerate() {
        if is_hero && mobs.health()[slot].is_alive() {
            match mobs.tiers()[slot] {
                17 => present[0] = true,
                18 => present[1] = true,
                _ => {}
            }
            if present == [true, true] {
                break;
            }
        }
    }
    present
}

pub(super) fn apply_boss_variant(
    world: &World,
    actor: usize,
    mut obs: [f32; BOSS_OBS_SIZE],
) -> [f32; BOSS_OBS_SIZE] {
    match ACTIVE_ABLATION.get() {
        Ablation::BossDensity => {
            let mut counts = [0usize; BOSS_CELL_COUNT];
            visit_boss_mob_cells(world, world.bosses.boss_pos[actor], |row, col, _| {
                counts[row * BOSS_GRID + col] += 1;
            });
            for (slot, count) in obs.iter_mut().zip(counts) {
                let count = count as f32;
                *slot = count / (count + 4.0);
            }
        }
        Ablation::BossTier => {
            let mut tiers = [0u8; BOSS_CELL_COUNT];
            let mob_tiers = world.mobs.visible().tiers();
            visit_boss_mob_cells(world, world.bosses.boss_pos[actor], |row, col, slot| {
                let tier = &mut tiers[row * BOSS_GRID + col];
                *tier = (*tier).max(mob_tiers[slot].min(18));
            });
            for (slot, tier) in obs.iter_mut().zip(tiers) {
                *slot = f32::from(tier) / 18.0;
            }
        }
        Ablation::BossTitanSlotsZero => obs[BOSS_TITAN_CODE] = 0.0,
        Ablation::BossTitans => {
            let [void, inferno] = titan_presence(world).map(u8::from);
            obs[BOSS_TITAN_CODE] = f32::from(void + 2 * inferno) / 3.0;
        }
        Ablation::BossFarAllies => {
            let origin = world.bosses.boss_pos[actor];
            let farthest = world.bosses.others_in_context(actor)
                .skip(4)
                .filter(|ally| ally.boss_health.is_alive())
                .max_by(|left, right| {
                    left.boss_pos.distance_squared(origin)
                        .total_cmp(&right.boss_pos.distance_squared(origin))
                        .then_with(|| right.id.cmp(&left.id))
                });
            if let Some(ally) = farthest {
                let delta = ally.boss_pos - origin;
                obs[251..255].copy_from_slice(&[
                    (delta.x / MAP_WIDTH).clamp(-1.0, 1.0),
                    (delta.y / MAP_HEIGHT).clamp(-1.0, 1.0),
                    (ally.boss_health.current / ally.boss_health.max.max(1.0)).clamp(0.0, 1.0),
                    1.0,
                ]);
            }
        }
        Ablation::BossNoSpatialSummary => {
            // All graph distances and the mean distance use one as missing.
            obs[199..239].fill(1.0);
            obs[259] = 1.0;
        }
        _ => {}
    }
    obs
}

pub(super) fn apply_director_variant(
    world: &World,
    mut obs: [f32; DIRECTOR_INPUT_SIZE],
) -> [f32; DIRECTOR_INPUT_SIZE] {
    match ACTIVE_ABLATION.get() {
        Ablation::DirectorTitanSlotsZero => obs[10..12].fill(0.0),
        Ablation::DirectorTitans => {
            // D10/D11 duplicate D7/D8 in the native v12 extractor.
            obs[10..12].copy_from_slice(&titan_presence(world).map(|present| f32::from(u8::from(present))));
        }
        Ablation::DirectorNoSpatialSummary => {
            // Army cell grid, centroid offsets, spread, nearest and local share.
            // Nearest uses the existing no-target code 1.5.
            obs[64..80].fill(0.0);
            obs[81..86].copy_from_slice(&[0.0, 0.0, 0.0, 1.5, 0.0]);
        }
        _ => {}
    }
    obs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::sensors::{extract_boss_observations, extract_director_observations};
    use crate::content::structures::spawn_tier_altar;
    use crate::ecs::world::MobEntity;
    use glam::vec2;

    fn base_world() -> World {
        let mut world = World::seeded(4, true);
        world.bosses.boss_pos[0] = vec2(1000.0, 1000.0);
        world
    }

    fn push_mob_with(world: &mut World, x: f32, y: f32, tier: u8, init: impl FnOnce(&mut MobEntity)) {
        let id = world.alloc_id();
        let mut mob = MobEntity::new_test(id, vec2(1000.0 + x, 1000.0 + y), tier);
        init(&mut mob);
        world.mobs.push(mob);
    }

    fn push_mob(world: &mut World, x: f32, y: f32, tier: u8) {
        push_mob_with(world, x, y, tier, |_| {});
    }

    fn boss(world: &World, arm: Ablation) -> [f32; BOSS_OBS_SIZE] {
        with_ablation(arm, || extract_boss_observations(world, 0))
    }

    fn director(world: &World, arm: Ablation) -> [f32; DIRECTOR_INPUT_SIZE] {
        with_ablation(arm, || extract_director_observations(world, world.game_time))
    }

    fn assert_other_slots_equal(left: &[f32], right: &[f32], changed: impl Fn(usize) -> bool) {
        assert_eq!(left.len(), right.len());
        for (index, (left, right)) in left.iter().zip(right).enumerate() {
            if !changed(index) {
                assert_eq!(left.to_bits(), right.to_bits(), "slot {index}");
            }
        }
    }

    #[test]
    fn sensor_ablation_density_and_tier_keep_the_v12_grid_stencil() {
        let mut world = base_world();
        push_mob(&mut world, 0.0, 0.0, 1);
        push_mob(&mut world, 0.0, 0.0, 1);
        push_mob(&mut world, 100.0, 0.0, 16);
        push_mob_with(&mut world, 100.0, 0.0, 18, |mob| mob.health.current = 0.0);
        push_mob(&mut world, 250.0, 0.0, 18);
        world.rebuild_spatial_grid();

        let baseline = boss(&world, Ablation::Baseline);
        let density = boss(&world, Ablation::BossDensity);
        let tier = boss(&world, Ablation::BossTier);
        assert_eq!(&baseline[12..15], &[1.0, 1.0, 0.0]);
        assert_eq!(&density[12..15], &[2.0 / 6.0, 1.0 / 5.0, 0.0]);
        assert_eq!(&tier[12..15], &[1.0 / 18.0, 16.0 / 18.0, 0.0]);
        assert_other_slots_equal(&baseline, &density, |index| index < BOSS_CELL_COUNT);
        assert_other_slots_equal(&baseline, &tier, |index| index < BOSS_CELL_COUNT);

        // Count changes leave tier fixed. Tier changes leave count fixed.
        let first_id = world.mobs.row(0).id;
        world.mobs.retain(|mob| mob.id != first_id);
        world.rebuild_spatial_grid();
        assert_eq!(boss(&world, Ablation::BossDensity)[12], 1.0 / 5.0);
        assert_eq!(boss(&world, Ablation::BossTier)[12], tier[12]);
        world.mobs.tiers_mut()[0] = 8;
        assert_eq!(boss(&world, Ablation::BossDensity)[12], 1.0 / 5.0);
        assert_eq!(boss(&world, Ablation::BossTier)[12], 8.0 / 18.0);
    }

    #[test]
    fn sensor_ablation_titan_signals_exclude_clones_and_downed_titans() {
        let mut world = base_world();
        push_mob_with(&mut world, 10.0, 0.0, 17, |mob| mob.owner_hero_id = Some(42));
        push_mob_with(&mut world, 20.0, 0.0, 18, |mob| {
            mob.is_hero = true;
            mob.health.current = 0.0;
        });
        assert_eq!(boss(&world, Ablation::BossTitans)[BOSS_TITAN_CODE], 0.0);
        assert_eq!(&director(&world, Ablation::DirectorTitans)[10..12], &[0.0, 0.0]);

        push_mob_with(&mut world, 30.0, 0.0, 17, |mob| mob.is_hero = true);
        world.rebuild_spatial_grid();
        let boss_zero = boss(&world, Ablation::BossTitanSlotsZero);
        let boss_live = boss(&world, Ablation::BossTitans);
        let director_zero = director(&world, Ablation::DirectorTitanSlotsZero);
        let director_live = director(&world, Ablation::DirectorTitans);
        assert_eq!(boss_live[BOSS_TITAN_CODE], 1.0 / 3.0);
        assert_eq!(&director_live[10..12], &[1.0, 0.0]);
        assert_other_slots_equal(&boss_zero, &boss_live, |index| index == BOSS_TITAN_CODE);
        assert_other_slots_equal(&director_zero, &director_live, |index| (10..12).contains(&index));
        assert_eq!(
            boss(&world, Ablation::Baseline),
            boss_zero,
            "reserving the center wall slot leaves a legal arena position unchanged",
        );
        let director_baseline = director(&world, Ablation::Baseline);
        assert_eq!(&director_baseline[10..12], &director_baseline[7..9]);
        assert_other_slots_equal(&director_baseline, &director_zero, |index| (10..12).contains(&index));

        world.mobs.tiers_mut()[2] = 18;
        assert_eq!(boss(&world, Ablation::BossTitans)[BOSS_TITAN_CODE], 2.0 / 3.0);
        assert_eq!(&director(&world, Ablation::DirectorTitans)[10..12], &[0.0, 1.0]);
        push_mob_with(&mut world, 40.0, 0.0, 17, |mob| mob.is_hero = true);
        assert_eq!(boss(&world, Ablation::BossTitans)[BOSS_TITAN_CODE], 1.0);
        assert_eq!(&director(&world, Ablation::DirectorTitans)[10..12], &[1.0, 1.0]);
        for x in [0.0, MAP_WIDTH] {
            for y in [0.0, MAP_HEIGHT] {
                world.bosses.boss_pos[0] = vec2(x, y);
                assert_eq!(boss(&world, Ablation::Baseline)[BOSS_TITAN_CODE], 0.0);
            }
        }
    }

    #[test]
    fn sensor_ablation_far_ally_uses_farthest_living_omitted_slot() {
        let mut world = base_world();
        for id in 2..=5 {
            assert!(world.add_coop_boss(id, vec2(1000.0 + 25.0 * f32::from(id), 1000.0), "near", 0));
        }
        assert_eq!(boss(&world, Ablation::Baseline), boss(&world, Ablation::BossFarAllies));
        assert!(world.add_coop_boss(6, vec2(2000.0, 3000.0), "omitted", 0));
        assert!(world.add_coop_boss(7, vec2(4000.0, 5000.0), "far", 0));
        assert!(world.add_coop_boss(8, vec2(9000.0, 9000.0), "downed", 0));
        let far = world.boss_by_id_mut(7).unwrap();
        far.boss_health.current = 0.5 * far.boss_health.max;
        world.boss_by_id_mut(8).unwrap().boss_health.current = 0.0;

        let baseline = boss(&world, Ablation::Baseline);
        let variant = boss(&world, Ablation::BossFarAllies);
        assert_eq!(&variant[251..255], &[3000.0 / MAP_WIDTH, 4000.0 / MAP_HEIGHT, 0.5, 1.0]);
        assert_other_slots_equal(&baseline, &variant, |index| (251..255).contains(&index));
        *world.boss_by_id_mut(6).unwrap().boss_pos = vec2(5000.0, 4000.0);
        let tied = boss(&world, Ablation::BossFarAllies);
        assert_eq!(&tied[251..255], &[4000.0 / MAP_WIDTH, 3000.0 / MAP_HEIGHT, 1.0, 1.0]);
    }

    #[test]
    fn sensor_ablation_replaces_only_selected_spatial_summaries() {
        let mut world = base_world();
        spawn_tier_altar(&mut world, vec2(600.0, 600.0), 1);
        spawn_tier_altar(&mut world, vec2(1300.0, 1500.0), 1);
        push_mob(&mut world, 60.0, 80.0, 1);
        world.rebuild_spatial_grid();
        let boss_base = boss(&world, Ablation::Baseline);
        let boss_mask = boss(&world, Ablation::BossNoSpatialSummary);
        assert!(boss_base[199] < 1.0 && boss_base[259] < 1.0);
        assert_eq!(&boss_mask[199..239], &[1.0; 40]);
        assert_eq!(boss_mask[259], 1.0);
        assert_other_slots_equal(&boss_base, &boss_mask, |i| (199..239).contains(&i) || i == 259);
        let director_base = director(&world, Ablation::Baseline);
        let director_mask = director(&world, Ablation::DirectorNoSpatialSummary);
        assert!(director_base[84] < 1.5);
        assert_eq!(&director_mask[64..80], &[0.0; 16]);
        assert_eq!(&director_mask[81..86], &[0.0, 0.0, 0.0, 1.5, 0.0]);
        assert_other_slots_equal(&director_base, &director_mask, |i| (64..80).contains(&i) || (81..86).contains(&i));
    }

    #[test]
    fn sensor_ablation_scope_restores_baseline_and_keeps_opposing_role() {
        let mut world = base_world();
        push_mob(&mut world, 0.0, 0.0, 1);
        world.rebuild_spatial_grid();
        let baseline = extract_boss_observations(&world, 0);
        let opposing = extract_director_observations(&world, world.game_time);
        with_ablation(Ablation::BossDensity, || {
            assert_eq!(extract_boss_observations(&world, 0)[12], 1.0 / 5.0);
            assert_eq!(extract_director_observations(&world, world.game_time), opposing);
            assert_eq!(boss(&world, Ablation::Baseline), baseline);
            assert_eq!(extract_boss_observations(&world, 0)[12], 1.0 / 5.0);
        });
        assert_eq!(extract_boss_observations(&world, 0), baseline);
        assert!(std::panic::catch_unwind(|| {
            with_ablation(Ablation::BossDensity, || panic!("test restoration"));
        }).is_err());
        assert_eq!(extract_boss_observations(&world, 0), baseline);
        with_ablation(Ablation::DirectorNoSpatialSummary, || {
            assert_eq!(extract_boss_observations(&world, 0), baseline);
            assert_eq!(extract_director_observations(&world, world.game_time)[84], 1.5);
        });
        assert_eq!(extract_director_observations(&world, world.game_time), opposing);
    }
}
