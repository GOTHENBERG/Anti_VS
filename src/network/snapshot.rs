use std::collections::HashSet;

use glam::Vec2;

pub use super::snapshot_v1::World as WorldSnapshot;
use super::snapshot_v1::{
    Acid as AcidSnapshot, BlackHole as BlackHoleSnapshot, Boss as BossSnapshot,
    Gem as GemSnapshot, Mob as MobSnapshot, Projectile as ProjectileSnapshot,
    Structure as StructureSnapshot,
};
use crate::ecs::world::{
    BossPlayerState, MAX_BOSSES, PlayerId,
    MatchView, ReplicationFrame, World, valid_boss_id,
};
use crate::ecs::components::combat::Faction;
use crate::ecs::systems::combat::director_projectile_boss_contact_time;
use super::SNAPSHOT_INTERVAL;

const PROJECTILE_RETENTION_MARGIN: f32 = 16.0;

#[inline]
fn min_dist_sq_to_focus(pos: Vec2, focus: &[Vec2]) -> f32 {
    let mut best = f32::MAX;
    for &pt in focus {
        let d = pt.distance_squared(pos);
        if d < best {
            best = d;
        }
    }
    best
}

type ScoredIndex = (f32, usize);

fn compare_scored(a: &ScoredIndex, b: &ScoredIndex) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1))
}

fn retain_top_scores(scores: &mut Vec<ScoredIndex>, count: usize) {
    if count != 0 && scores.len() > count {
        scores.select_nth_unstable_by(count - 1, compare_scored);
    }
    scores.truncate(count);
}

/// Scores each entity once and selects Top-K without sorting the full collection.
fn select_nearest_indices<T>(
    items: impl ExactSizeIterator<Item = T>,
    count: usize,
    score: impl Fn(T) -> f32,
    scores: &mut Vec<ScoredIndex>,
) {
    scores.clear();
    if count == 0 {
        return;
    }
    if items.len() <= count {
        scores.extend((0..items.len()).map(|idx| (0.0, idx)));
        return;
    }

    scores.extend(items.enumerate().map(|(idx, item)| (score(item), idx)));
    retain_top_scores(scores, count);
}

fn fill_ring_mob_scores(
    world: &MatchView<'_>,
    count: usize,
    focus: &[Vec2],
    scores: &mut Vec<ScoredIndex>,
) -> bool {
    let grid = world.spatial_grid;
    let mut focus_cells = [(0, 0); MAX_BOSSES];
    if focus.is_empty() || focus.len() > focus_cells.len() {
        return false;
    }
    for (&pt, cell) in focus.iter().zip(&mut focus_cells) {
        let Some(coords) = grid.get_cell_coords(pt) else {
            return false;
        };
        *cell = coords;
    }
    let focus_cells = &focus_cells[..focus.len()];
    let cols = grid.cols();
    let rows = grid.rows();
    let mut visited = grid.new_visited_mask();
    scores.clear();
    for ring in 0..=22 {
        let mut append_score = |idx: usize| {
            scores.push((min_dist_sq_to_focus(world.mobs.positions()[idx], focus), idx));
        };
        for &(cx, cy) in focus_cells {
            if ring == 0 {
                grid.visit_cell_with_mask(cx, cy, &mut visited, &mut append_score);
                continue;
            }
            let x0 = cx.saturating_sub(ring);
            let x1 = (cx + ring).min(cols - 1);
            let y0 = cy.saturating_sub(ring);
            let y1 = (cy + ring).min(rows - 1);

            if cx >= ring {
                for y in y0..=y1 {
                    grid.visit_cell_with_mask(cx - ring, y, &mut visited, &mut append_score);
                }
            }
            if cx + ring < cols {
                for y in y0..=y1 {
                    grid.visit_cell_with_mask(cx + ring, y, &mut visited, &mut append_score);
                }
            }
            if cy >= ring {
                for x in x0..=x1 {
                    grid.visit_cell_with_mask(x, cy - ring, &mut visited, &mut append_score);
                }
            }
            if cy + ring < rows {
                for x in x0..=x1 {
                    grid.visit_cell_with_mask(x, cy + ring, &mut visited, &mut append_score);
                }
            }
        }

        if ring >= 2 && scores.len() >= count {
            let safe_radius = ((ring - 1) as f32) * grid.cell_size();
            let safe_sq = safe_radius * safe_radius;
            // Ties at a stopping bound may be won by a lower source index.
            let confirmed = scores.iter().filter(|&&(dist_sq, _)| dist_sq < safe_sq).count();
            if confirmed >= count {
                retain_top_scores(scores, count);
                return true;
            }
        }
    }
    false
}

fn nearest_mob_indices(
    frame: &ReplicationFrame<'_>,
    count: usize,
    focus: &[Vec2],
    scores: &mut Vec<ScoredIndex>,
    recipient_count: usize,
) {
    let world = frame.state();
    let n = world.mobs.len();
    // A single proof serves all recipients. At low fanout its scan costs
    // more than linear selection on the measured dense and sparse scenes.
    if recipient_count >= 3 && count > 0 && n > count && n > 1500 && !focus.is_empty() {
        let (min, max) = focus.iter().copied().fold(
            (focus[0], focus[0]),
            |(min, max), pt| (min.min(pt), max.max(pt)),
        );
        let span = max - min;
        if span.x.max(span.y) <= 2400.0
            && frame.spatial_grid_current()
            && fill_ring_mob_scores(world, count, focus, scores)
        {
            return;
        }
    }

    select_nearest_indices(world.mobs.positions().iter(), count, |&pos| min_dist_sq_to_focus(pos, focus), scores);
}

impl BossSnapshot {
    fn from_player(player: crate::ecs::bosses::BossRef<'_>) -> Self {
        Self {
            id: player.id,
            pos: player.boss_pos.into(),
            vel: player.boss_vel.into(),
            facing: player.boss_facing.into(),
            name: player.boss_name.clone(),
            skin: player.boss_skin,
            health: (&*player.boss_health).into(),
            resistances: (&*player.boss_resistances).into(),
            inventory: (&*player.boss_inventory).into(),
            invulnerable_timer: player.boss_invulnerable_timer,
            poison_timer: player.boss_poison_timer,
            poison_dps: player.boss_poison_dps,
            still_time: player.boss_still_time,
            mushroom_still_time: player.boss_mushroom_still_time,
            revive_progress: player.revive_progress,
            dash_cooldown: player.boss_dash_cooldown,
            blade_squall_angle: player.blade_squall_angle,
            light_bastion_angle: player.light_bastion_angle,
            pending_level_ups: u32::try_from(player.pending_level_ups).unwrap_or(u32::MAX),
            pending_relic_choices: u32::try_from(player.pending_relic_choices).unwrap_or(u32::MAX),
            level_up_options: player.level_up_options.as_ref()
                .map(|choices| choices.iter().map(Into::into).collect()),
            perk_offer_id: player.perk_offer_id,
            death_ray: player.death_ray_active.map(|(a, b, t)| (a.into(), b.into(), t)),
        }
    }

    pub fn into_player(self) -> BossPlayerState {
        let mut player = BossPlayerState::with_inventory(self.id, self.pos.into(), self.name, self.skin, self.inventory.into());
        player.boss_vel = self.vel.into();
        player.boss_facing = self.facing.into();
        player.boss_health = self.health.into();
        player.boss_resistances = self.resistances.into();
        player.boss_invulnerable_timer = self.invulnerable_timer;
        player.boss_poison_timer = self.poison_timer;
        player.boss_poison_dps = self.poison_dps;
        player.boss_still_time = self.still_time;
        player.boss_mushroom_still_time = self.mushroom_still_time;
        player.revive_progress = self.revive_progress;
        player.boss_dash_cooldown = self.dash_cooldown;
        player.blade_squall_angle = self.blade_squall_angle;
        player.light_bastion_angle = self.light_bastion_angle;
        player.pending_level_ups = self.pending_level_ups as usize;
        player.pending_relic_choices = self.pending_relic_choices as usize;
        player.level_up_options = self.level_up_options
            .map(|choices| choices.into_iter().map(Into::into).collect());
        player.perk_offer_id = self.perk_offer_id;
        player.death_ray_active = self.death_ray.map(|(a, b, t)| (a.into(), b.into(), t));
        player
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotDetail {
    Full,
    Reduced,
    Low,
}

impl SnapshotDetail {
    pub fn reduce(self) -> Self {
        match self {
            Self::Full => Self::Reduced,
            Self::Reduced | Self::Low => Self::Low,
        }
    }

    pub fn increase(self) -> Self {
        match self {
            Self::Full | Self::Reduced => Self::Full,
            Self::Low => Self::Reduced,
        }
    }

    fn caps(self) -> (usize, usize, usize, usize) {
        match self {
            Self::Full => (600, 320, 350, 128),
            Self::Reduced => (500, 200, 125, 96),
            Self::Low => (400, 128, 64, 64),
        }
    }
}

/// Keeps the working distances and outgoing collections across recipients.
#[derive(Default)]
pub struct SnapshotBuilder {
    scores: Vec<ScoredIndex>,
    snapshot: WorldSnapshot,
}

impl SnapshotBuilder {
    /// Retain each recipient's buffers while sharing the spatial selection scratch.
    pub fn build_into(&mut self, target: &mut WorldSnapshot, frame: &ReplicationFrame<'_>,
        recipient: PlayerId, detail: SnapshotDetail, count: usize, previously_sent: &HashSet<u64>) {
        std::mem::swap(target, &mut self.snapshot);
        self.build_snapshot(frame, 0, Some(recipient), detail, count, Some(previously_sent));
        std::mem::swap(target, &mut self.snapshot);
    }

    pub fn build(
        &mut self,
        frame: &ReplicationFrame<'_>,
        sequence: u32,
        recipient: Option<PlayerId>,
        detail: SnapshotDetail,
        recipient_count: usize,
    ) -> &WorldSnapshot {
        self.build_snapshot(frame, sequence, recipient, detail, recipient_count, None)
    }

    fn build_snapshot(
        &mut self,
        frame: &ReplicationFrame<'_>,
        sequence: u32,
        recipient: Option<PlayerId>,
        detail: SnapshotDetail,
        recipient_count: usize,
        previously_sent: Option<&HashSet<u64>>,
    ) -> &WorldSnapshot {
        let world = frame.state();
        let snapshot = &mut self.snapshot;

        let mut focus = [Vec2::ZERO; MAX_BOSSES];
        let focus_count = if let Some(target) = recipient.and_then(|id| world.bosses.iter().find(|boss| boss.id == id)) {
            focus[0] = target.boss_pos;
            1
        } else {
            let mut count = 0;
            for boss in world.bosses.iter().filter(|boss| boss.boss_health.is_alive()) {
                focus[count] = boss.boss_pos;
                count += 1;
            }
            if count == 0 {
                focus[0] = world.bosses.boss_pos[0];
                count = 1;
            }
            count
        };
        let focus = &focus[..focus_count];

        let (mob_cap, projectile_cap, gem_cap, acid_cap) = detail.caps();
        nearest_mob_indices(frame, mob_cap, focus, &mut self.scores, recipient_count);
        snapshot.mobs.clear();
        snapshot.mobs.extend(self.scores.iter().map(|&(_, index)| {
            let mob = world.mobs.row(index);
            MobSnapshot {
                id: mob.id as u64, target_boss_id: mob.target_boss_id, pos: mob.pos.into(), vel: mob.vel.into(), health: mob.health.into(),
                status: mob.status.into(), tier: mob.tier, radius: mob.radius,
                is_undead: mob.is_undead, is_elite: mob.is_elite,
                is_hero: mob.is_hero, hero_enrage_timer: mob.hero_enrage_timer,
            }
        }));

        let projectiles = world.projectiles;
        let horizon = SNAPSHOT_INTERVAL.as_secs_f32();
        // Read only ranking columns here. Full rows are needed for the selected DTOs below.
        select_nearest_indices(0..projectiles.len(), projectile_cap, |index| {
            let position = projectiles.pos[index];
            // Imminent body contacts always beat ordinary distance and retention.
            if projectiles.faction[index] == Faction::Director
                && let Some(contact_time) = director_projectile_boss_contact_time(
                    position,
                    projectiles.vel[index],
                    projectiles.lifetime[index],
                    projectiles.radius[index],
                    focus,
                    horizon,
                )
            {
                return contact_time - horizon - 1.0;
            }
            let distance = min_dist_sq_to_focus(position, focus);
            if previously_sent.is_some_and(|ids| ids.contains(&(projectiles.id[index] as u64))) {
                (distance.sqrt() - PROJECTILE_RETENTION_MARGIN).max(0.0).powi(2)
            } else {
                distance
            }
        }, &mut self.scores);
        snapshot.projectiles.clear();
        snapshot.projectiles.extend(self.scores.iter().map(|&(_, index)| {
            let projectile = world.projectiles.row(index);
            ProjectileSnapshot {
                id: projectile.id as u64, pos: projectile.pos.into(), vel: projectile.vel.into(),
                damage: projectile.damage, damage_type: projectile.damage_type.into(),
                radius: projectile.radius, faction: projectile.faction.into(),
                source_weapon: projectile.source_weapon.map(Into::into), lifetime: projectile.lifetime,
            }
        }));

        // Keep special XP magnets in range when the ordinary gem budget drops.
        let gems = world.gems;
        select_nearest_indices(gems.pos.iter().zip(gems.is_magnet.iter()), gem_cap, |(&position, &is_magnet)| {
            const LOCAL_MAGNET_DISTANCE_SQ: f32 = 700.0 * 700.0;
            let distance = min_dist_sq_to_focus(position, focus);
            if is_magnet && distance <= LOCAL_MAGNET_DISTANCE_SQ {
                distance - LOCAL_MAGNET_DISTANCE_SQ
            } else {
                distance
            }
        }, &mut self.scores);
        snapshot.gems.clear();
        snapshot.gems.extend(self.scores.iter().map(|&(_, index)| {
            let gem = world.gems.row(index);
            GemSnapshot {
                id: gem.id as u64, pos: gem.pos.into(), xp_value: gem.xp_value, is_magnet: gem.is_magnet,
            }
        }));

        select_nearest_indices(world.acid_pools.pos.iter(), acid_cap, |&position| min_dist_sq_to_focus(position, focus), &mut self.scores);
        snapshot.acid_pools.clear();
        snapshot.acid_pools.extend(self.scores.iter().map(|&(_, index)| {
            let pool = world.acid_pools.row(index);
            AcidSnapshot {
                pos: pool.pos.into(), radius: pool.radius, lifetime: pool.lifetime,
                dps: pool.dps, corrosive: pool.corrosive, is_director_source: pool.is_director_source,
            }
        }));

        snapshot.bosses.clear();
        snapshot.bosses.extend(world.bosses.iter().map(BossSnapshot::from_player));
        snapshot.structures.clear();
        snapshot.structures.extend(world.structures.iter().map(|structure| StructureSnapshot {
            id: structure.id as u64, pos: structure.pos.into(), health: structure.health.into(),
            resistances: structure.resistances.into(), faction: structure.faction.into(),
            radius: structure.radius, structure_type: structure.structure_type,
            pulse_timer: structure.pulse_timer, spawn_timer: structure.spawn_timer,
            lifetime: structure.lifetime, max_lifetime: structure.max_lifetime,
            is_active: structure.is_active, state_timer: structure.state_timer,
        }));
        snapshot.black_holes.clear();
        snapshot.black_holes.extend(world.black_holes.iter().map(|bh| BlackHoleSnapshot {
            id: bh.id as u64, owner_id: bh.owner_id as u64, center_pos: bh.center_pos.into(),
            radius: bh.radius, orbit_angle: bh.orbit_angle, orbit_dist: bh.orbit_dist,
            orbit_speed: bh.orbit_speed, duration: bh.duration, is_active: bh.is_active,
            spin_angle: bh.spin_angle,
        }));
        snapshot.lightning_arcs.clear();
        let first_arc = frame.lightning_arcs.len().saturating_sub(super::snapshot_v1::MAX_LIGHTNING_ARCS);
        snapshot.lightning_arcs.extend(frame.lightning_arcs[first_arc..].iter().map(|&(a, b, t)| (a.into(), b.into(), t)));

        snapshot.sequence = sequence;
        snapshot.simulation_tick = frame.simulation_tick;
        snapshot.game_time = frame.game_time;
        snapshot.match_duration_secs = frame.match_rules.cap_seconds();
        snapshot.director = world.directors.first().map(Into::into);
        snapshot.is_paused = frame.is_paused;
        snapshot.pause_initiator = frame.pause_initiator.map(str::to_owned);
        snapshot.soul_link_tension = world.soul_link_tension;
        snapshot
    }
}

impl WorldSnapshot {
    pub fn from_frame(frame: &ReplicationFrame<'_>, sequence: u32) -> Self {
        Self::from_frame_for(frame, sequence, None)
    }

    /// Uses one recipient's position when reserving the bounded replication budget.
    pub fn from_frame_for(frame: &ReplicationFrame<'_>, sequence: u32, recipient: Option<PlayerId>) -> Self {
        Self::from_frame_with_detail(frame, sequence, recipient, SnapshotDetail::Full)
    }

    pub fn from_frame_with_detail(
        frame: &ReplicationFrame<'_>,
        sequence: u32,
        recipient: Option<PlayerId>,
        detail: SnapshotDetail,
    ) -> Self {
        let mut builder = SnapshotBuilder::default();
        builder.build(frame, sequence, recipient, detail, 1);
        builder.snapshot
    }

    pub fn ids_fit_projection(&self) -> bool {
        if usize::BITS >= u64::BITS { return true; }
        self.mobs.iter().map(|mob| mob.id)
            .chain(self.projectiles.iter().map(|p| p.id))
            .chain(self.gems.iter().map(|gem| gem.id))
            .chain(self.structures.iter().map(|s| s.id))
            .chain(self.black_holes.iter().flat_map(|bh| [bh.id, bh.owner_id]))
            .all(|id| usize::try_from(id).is_ok())
    }

    pub fn valid_bosses(&self) -> bool {
        let mut seen = 0u16;
        self.bosses.iter().all(|boss| {
            if !valid_boss_id(boss.id) {
                return false;
            }
            let mask = 1u16 << (boss.id - 1);
            if seen & mask != 0 {
                return false;
            }
            seen |= mask;
            boss.pos.is_finite() && boss.vel.is_finite() && boss.facing.is_finite()
                && boss.health.current.is_finite() && boss.health.max.is_finite()
        })
    }
}

/// Returns the identity of the still-outstanding offer on the authority.
pub fn perk_offer_stamp(world: &World, player_id: PlayerId) -> Option<u64> {
    let player = world.boss_by_id(player_id)?;
    player.level_up_options.as_ref().map(|_| player.perk_offer_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::world::MobEntity;

    #[test]
    fn snapshot_prioritizes_new_lightning_arcs_when_the_budget_is_full() {
        let mut host = World::new();
        let cap = crate::protocol::snapshot_v1::MAX_LIGHTNING_ARCS;
        host.replace_replicated_arcs((0..=cap).map(|i| (Vec2::X * i as f32, Vec2::Y, 0.2)));
        let snapshot = WorldSnapshot::from_frame(&host.replication_frame(), 1);
        assert_eq!(snapshot.lightning_arcs.len(), cap);
        assert_eq!(snapshot.lightning_arcs[0].0.x, 1.0);
        assert_eq!(snapshot.lightning_arcs[cap - 1].0.x, cap as f32);
    }

    fn exact_mob_indices(world: &World, count: usize, focus: &[Vec2]) -> Vec<usize> {
        let mut all: Vec<_> = world.mobs.iter().enumerate().map(|(index, mob)| {
            let distance = focus.iter().map(|point| point.distance_squared(mob.pos)).fold(f32::MAX, f32::min);
            (distance, index)
        }).collect();
        all.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut exact: Vec<_> = all.into_iter().take(count).map(|(_, index)| index).collect();
        exact.sort_unstable();
        exact
    }

    fn selected_indices(scores: &[ScoredIndex]) -> Vec<usize> {
        let mut actual: Vec<_> = scores.iter().map(|&(_, index)| index).collect();
        actual.sort_unstable();
        actual
    }

    fn spatial_test_world(mobs: usize, centers: &[Vec2], dense: bool) -> World {
        use crate::core::{MAP_HEIGHT, MAP_WIDTH};

        let mut world = World::seeded(1, true);
        for index in 0..mobs {
            let pos = if dense && index % 5 != 0 {
                let angle = index as f32 * 0.618_034 * std::f32::consts::TAU;
                let radius = 75.0 + ((index * 37) % 1100) as f32;
                (centers[index % centers.len()] + Vec2::from_angle(angle) * radius)
                    .clamp(Vec2::splat(40.0), Vec2::new(MAP_WIDTH - 40.0, MAP_HEIGHT - 40.0))
            } else {
                Vec2::new(100.0 + ((2137 * index) % 25_690) as f32, 100.0 + ((1999 * index) % 17_070) as f32)
            };
            world.mobs.push(MobEntity::new_test(index + 1, pos, 1));
        }
        world.rebuild_spatial_grid();
        world
    }

    #[test]
    fn test_snapshot_nearest_topk_matches_exact_ground_truth() {
        let center = Vec2::new(5000.0, 5000.0);
        let clustered = [center, center + Vec2::new(400.0, 100.0)];
        let spread = [center, Vec2::new(15000.0, 12000.0)];
        let world = spatial_test_world(2500, &clustered, true);
        let frame = world.replication_frame();
        let mut scores = Vec::new();
        for focus in [&clustered[..], &spread, &[], &[Vec2::splat(-1000.0)]] {
            for count in [0, 1, 600, 2500, 2501] {
                nearest_mob_indices(&frame, count, focus, &mut scores, 3);
                assert_eq!(selected_indices(&scores), exact_mob_indices(&world, count, focus));
            }
        }
    }

    #[test]
    fn snapshot_topk_breaks_ties_by_source_index_with_overlapping_foci() {
        let left = Vec2::new(4992.0, 4992.0);
        let right = Vec2::new(5376.0, 4992.0);
        let mut world = World::seeded(1, true);
        // More than K equidistant candidates in different cells, in reverse ID order.
        for index in 0..1800 {
            let center = if index % 2 == 0 { right } else { left };
            let direction = if index % 4 < 2 { Vec2::X } else { Vec2::NEG_X };
            world.mobs.push(MobEntity::new_test(1800 - index, center + direction * 128.0, 1));
        }
        world.rebuild_spatial_grid();
        let frame = world.replication_frame();
        let mut scores = Vec::new();
        let expected: Vec<_> = (0..600).collect();
        for focus in [[left, right, left], [right, left, right]] {
            assert_eq!(exact_mob_indices(&world, 600, &focus), expected);
            assert!(frame.spatial_grid_current());
            assert!(fill_ring_mob_scores(frame.state(), 600, &focus, &mut scores));
            assert_eq!(selected_indices(&scores), expected);
            nearest_mob_indices(&frame, 600, &focus, &mut scores, 3);
            assert_eq!(selected_indices(&scores), expected);
        }
    }

    #[test]
    fn snapshot_topk_uses_live_positions_after_same_length_index_staleness() {
        let focus = [Vec2::new(5000.0, 5000.0)];
        let mut world = spatial_test_world(3000, &focus, true);
        let moved = 0;
        assert!(world.mobs.row(moved).pos.distance_squared(focus[0]) > 3000.0 * 3000.0);
        world.mobs.positions_mut()[moved] = focus[0];
        assert_eq!(world.spatial_grid.len(), world.mobs.len());

        let mut scores = Vec::new();
        {
            let frame = world.replication_frame();
            assert!(!frame.spatial_grid_current());
            nearest_mob_indices(&frame, 600, &focus, &mut scores, 3);
            assert_eq!(selected_indices(&scores), exact_mob_indices(&world, 600, &focus));
            assert!(scores.iter().any(|&(_, index)| index == moved));
        }

        world.rebuild_spatial_grid();
        assert!(world.replication_frame().spatial_grid_current());
        world.mobs.swap(0, 5);
        let frame = world.replication_frame();
        assert!(!frame.spatial_grid_current());
        nearest_mob_indices(&frame, 600, &focus, &mut scores, 3);
        assert_eq!(selected_indices(&scores), exact_mob_indices(&world, 600, &focus));
    }

    #[test]
    fn snapshot_builder_reuses_collections_without_leaking_prior_recipient_state() {
        let primary = Vec2::new(6000.0, 6000.0);
        let ally = Vec2::new(15000.0, 11000.0);
        let mut world = spatial_test_world(2500, &[primary, ally], true);
        world.bosses.boss_pos[0] = primary;
        assert!(world.add_coop_boss(2, ally, "ally", 1));
        world.replace_replicated_arcs([(Vec2::X, Vec2::Y, 0.2)]);

        let mut builder = SnapshotBuilder::default();
        let bytes = |snapshot: &WorldSnapshot| postcard::to_stdvec(snapshot).unwrap();
        {
            let frame = world.replication_frame();
            for (recipient, detail, expected_mobs) in [
                (Some(1), SnapshotDetail::Full, 600),
                (Some(2), SnapshotDetail::Low, 400),
                (None, SnapshotDetail::Reduced, 500),
            ] {
                let next = builder.build(&frame, 10, recipient, detail, 3);
                assert_eq!(next.mobs.len(), expected_mobs);
                let mut fresh = SnapshotBuilder::default();
                assert_eq!(bytes(next), bytes(fresh.build(&frame, 10, recipient, detail, 3)));
            }
        }

        world.mobs.clear();
        world.replace_replicated_arcs([]);
        world.rebuild_spatial_grid();
        let scores_capacity = builder.scores.capacity();
        let mob_capacity = builder.snapshot.mobs.capacity();
        let empty = builder.build(&world.replication_frame(), 11, Some(1), SnapshotDetail::Full, 1);
        assert!(empty.mobs.is_empty() && empty.lightning_arcs.is_empty());
        assert_eq!(empty.mobs.capacity(), mob_capacity);
        assert_eq!(builder.scores.capacity(), scores_capacity);
    }

    type CellQueue = std::collections::BinaryHeap<std::cmp::Reverse<(u32, usize, usize)>>;

    /// Test-only alternative: best-first flood from focus cells with rectangle lower bounds.
    fn fill_best_bound_scores(
        world: &MatchView<'_>,
        count: usize,
        focus: &[Vec2],
        scores: &mut Vec<ScoredIndex>,
        heap: &mut CellQueue,
    ) {
        let grid = world.spatial_grid;
        let cols = grid.cols();
        let rows = grid.rows();
        let (origin_x, origin_y) = grid.get_cell_coords(Vec2::ZERO).unwrap();
        let cell_size = grid.cell_size();
        let mut queued = grid.new_visited_mask();
        let mut visited = grid.new_visited_mask();
        let mut push_cell = |heap: &mut std::collections::BinaryHeap<_>, x: usize, y: usize| {
            if queued.test_and_set(y * cols + x) {
                let min = Vec2::new((x as f32 - origin_x as f32) * cell_size, (y as f32 - origin_y as f32) * cell_size);
                let max = min + Vec2::splat(cell_size);
                let lower = focus.iter().map(|pt| pt.distance_squared(pt.clamp(min, max))).fold(f32::MAX, f32::min);
                // Positive finite f32 bit patterns preserve numeric ordering.
                heap.push(std::cmp::Reverse((lower.to_bits(), x, y)));
            }
        };

        heap.clear();
        scores.clear();
        for &point in focus {
            let (x, y) = grid.get_cell_coords(point).unwrap();
            push_cell(heap, x, y);
        }

        let mut popped = 0;
        while let Some(std::cmp::Reverse((_, x, y))) = heap.pop() {
            grid.visit_cell_with_mask(x, y, &mut visited, &mut |index| {
                scores.push((min_dist_sq_to_focus(world.mobs.row(index).pos, focus), index));
            });
            if x > 0 { push_cell(heap, x - 1, y); }
            if x + 1 < cols { push_cell(heap, x + 1, y); }
            if y > 0 { push_cell(heap, x, y - 1); }
            if y + 1 < rows { push_cell(heap, x, y + 1); }

            popped += 1;
            if popped % 16 == 0 && scores.len() >= count {
                // Any unopened cell can be reached along a path of nondecreasing bounds
                // from its nearest focus, so the minimum frontier key is a global bound.
                let safe_sq = heap.peek().map_or(f32::INFINITY, |&std::cmp::Reverse((bits, _, _))| {
                    let next = f32::from_bits(bits);
                    next - 2.0 * f32::EPSILON * next
                });
                if scores.iter().filter(|&&(distance, _)| distance < safe_sq).count() >= count {
                    break;
                }
            }
        }
        retain_top_scores(scores, count);
    }

    #[test]
    #[ignore = "manual release timing for audit step 07"]
    fn profile_snapshot_topk_selectors() {
        use std::hint::black_box;
        use std::time::Instant;
        const WARMUP: usize = 20;
        const SAMPLES: usize = 150;
        const VARIANTS: [&str; 5] = ["linear", "rings", "best_bound", "adaptive_cold", "adaptive_warm"];

        let center = Vec2::new(12960.0, 8640.0);
        let clustered = [center, center + Vec2::new(400.0, 100.0), center - Vec2::new(350.0, 240.0)];
        let spread = [center, Vec2::new(4000.0, 4000.0), Vec2::new(20000.0, 14000.0)];
        let scenes: [(&str, usize, &[Vec2], bool, usize); 7] = [
            ("dense5k_1focus", 5_000, &clustered[..1], true, 600),
            ("dense20k_1focus", 20_000, &clustered[..1], true, 600),
            ("dense20k_1focus_low", 20_000, &clustered[..1], true, 400),
            ("dense20k_cluster", 20_000, &clustered, true, 600),
            ("dense20k_spread", 20_000, &spread, true, 600),
            ("sparse20k_1focus", 20_000, &clustered[..1], false, 600),
            ("sparse20k_cluster", 20_000, &clustered, false, 600),
        ];

        println!("scene,source_mobs,focus_count,k,selector,samples,p50_us,p95_us");
        for (scene, mob_count, focus, dense, k) in scenes {
            let world = spatial_test_world(mob_count, focus, dense);
            let frame = world.replication_frame();
            assert!(frame.spatial_grid_current());
            let exact = exact_mob_indices(&world, k, focus);
            let mut scores = std::array::from_fn::<_, 5, _>(|_| Vec::new());
            let mut heap = std::collections::BinaryHeap::new();
            let mut times = std::array::from_fn::<_, 5, _>(|_| Vec::with_capacity(SAMPLES));
            for sample in 0..WARMUP + SAMPLES {
                for offset in 0..VARIANTS.len() {
                    let variant = (sample + offset) % VARIANTS.len();
                    let scores = &mut scores[variant];
                    let start = Instant::now();
                    match variant {
                        0 => select_nearest_indices(world.mobs.visible().positions().iter(), k, |&pos| min_dist_sq_to_focus(pos, focus), scores),
                        1 => {
                            if !fill_ring_mob_scores(frame.state(), k, focus, scores) {
                                select_nearest_indices(world.mobs.visible().positions().iter(), k, |&pos| min_dist_sq_to_focus(pos, focus), scores);
                            }
                        }
                        2 => fill_best_bound_scores(frame.state(), k, focus, scores, &mut heap),
                        3 => nearest_mob_indices(&world.replication_frame(), k, focus, scores, 3),
                        4 => nearest_mob_indices(&frame, k, focus, scores, 3),
                        _ => unreachable!(),
                    }
                    black_box(&scores);
                    let elapsed = start.elapsed();
                    if sample == 0 {
                        assert_eq!(selected_indices(scores), exact, "{scene}, {}", VARIANTS[variant]);
                    }
                    if sample >= WARMUP {
                        times[variant].push(elapsed);
                    }
                }
            }
            for (name, mut samples) in VARIANTS.iter().zip(times) {
                samples.sort_unstable();
                let p50 = samples[SAMPLES / 2].as_secs_f64() * 1e6;
                let p95 = samples[SAMPLES * 95 / 100].as_secs_f64() * 1e6;
                println!("{scene},{mob_count},{},{k},{name},{SAMPLES},{p50:.3},{p95:.3}", focus.len());
            }
        }
    }

}
