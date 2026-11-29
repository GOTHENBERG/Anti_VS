use macroquad::prelude::Vec2;
use serde::{Deserialize, Serialize};

use crate::ecs::components::combat::{DamageType, Faction, Health, Resistances, StatusEffects};
use crate::ecs::components::inventory::{BossInventory, WeaponType};
use crate::ecs::world::{
    AcidPoolEntity, BossPlayerState, BossRoster, MAX_BOSSES, MobEntity, PlayerId,
    MatchView, ProjectileEntity, ReplicationFrame, SoulGemEntity, StructureEntity, World, valid_boss_id,
};
use crate::protocol::commands::NetVec2;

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
    items: &[T],
    count: usize,
    score: impl Fn(&T) -> f32,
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

    scores.extend(items.iter().enumerate().map(|(idx, item)| (score(item), idx)));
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
            scores.push((min_dist_sq_to_focus(world.mobs[idx].pos, focus), idx));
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

    select_nearest_indices(world.mobs, count, |mob| min_dist_sq_to_focus(mob.pos, focus), scores);
}

#[derive(Clone, Serialize, Deserialize)]
pub struct BossSnapshot {
    pub id: PlayerId,
    pub pos: NetVec2,
    pub vel: NetVec2,
    pub facing: NetVec2,
    pub name: String,
    pub skin: u8,
    pub health: Health,
    pub resistances: Resistances,
    pub inventory: BossInventory,
    pub invulnerable_timer: f32,
    pub poison_timer: f32,
    pub poison_dps: f32,
    pub still_time: f32,
    pub mushroom_still_time: f32,
    pub revive_progress: f32,
    pub dash_cooldown: f32,
    #[serde(alias = "blade_storm_angle")]
    pub blade_squall_angle: f32,
    #[serde(alias = "divine_shield_angle")]
    pub light_bastion_angle: f32,
    #[serde(default)]
    pub level_up_options: Option<Vec<crate::ecs::components::inventory::PerkChoice>>,
    pub perk_offer_id: u64,
    pub death_ray: Option<(NetVec2, NetVec2, f32)>,
}

impl BossSnapshot {
    fn from_player(player: &BossPlayerState) -> Self {
        Self {
            id: player.id,
            pos: player.boss_pos.into(),
            vel: player.boss_vel.into(),
            facing: player.boss_facing.into(),
            name: player.boss_name.clone(),
            skin: player.boss_skin,
            health: player.boss_health.clone(),
            resistances: player.boss_resistances.clone(),
            inventory: player.boss_inventory.clone(),
            invulnerable_timer: player.boss_invulnerable_timer,
            poison_timer: player.boss_poison_timer,
            poison_dps: player.boss_poison_dps,
            still_time: player.boss_still_time,
            mushroom_still_time: player.boss_mushroom_still_time,
            revive_progress: player.revive_progress,
            dash_cooldown: player.boss_dash_cooldown,
            blade_squall_angle: player.blade_squall_angle,
            light_bastion_angle: player.light_bastion_angle,
            level_up_options: player.level_up_options.clone(),
            perk_offer_id: player.perk_offer_id,
            death_ray: player.death_ray_active.map(|(a, b, t)| (a.into(), b.into(), t)),
        }
    }

    fn into_player(self) -> BossPlayerState {
        let mut player = BossPlayerState::with_inventory(self.id, self.pos.into(), self.name, self.skin, self.inventory);
        player.boss_vel = self.vel.into();
        player.boss_facing = self.facing.into();
        player.boss_health = self.health;
        player.boss_resistances = self.resistances;
        player.boss_invulnerable_timer = self.invulnerable_timer;
        player.boss_poison_timer = self.poison_timer;
        player.boss_poison_dps = self.poison_dps;
        player.boss_still_time = self.still_time;
        player.boss_mushroom_still_time = self.mushroom_still_time;
        player.revive_progress = self.revive_progress;
        player.boss_dash_cooldown = self.dash_cooldown;
        player.blade_squall_angle = self.blade_squall_angle;
        player.light_bastion_angle = self.light_bastion_angle;
        player.level_up_options = self.level_up_options;
        player.perk_offer_id = self.perk_offer_id;
        player.death_ray_active = self.death_ray.map(|(a, b, t)| (a.into(), b.into(), t));
        player
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct MobSnapshot {
    pub id: usize,
    pub target_boss_id: Option<PlayerId>,
    pub pos: NetVec2,
    pub vel: NetVec2,
    pub health: Health,
    pub status: StatusEffects,
    pub tier: u8,
    pub radius: f32,
    pub is_undead: bool,
    pub is_elite: bool,
    #[serde(default)]
    pub is_hero: bool,
    #[serde(default)]
    pub hero_enrage_timer: f32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ProjectileSnapshot {
    pub id: usize,
    pub pos: NetVec2,
    pub vel: NetVec2,
    pub damage: f32,
    pub damage_type: DamageType,
    pub radius: f32,
    pub faction: Faction,
    pub source_weapon: Option<WeaponType>,
    pub lifetime: f32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct GemSnapshot {
    pub id: usize,
    pub pos: NetVec2,
    pub xp_value: f32,
    pub is_magnet: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct StructureSnapshot {
    pub id: usize,
    pub pos: NetVec2,
    pub health: Health,
    pub resistances: Resistances,
    pub faction: Faction,
    pub radius: f32,
    pub structure_type: u8,
    pub pulse_timer: f32,
    pub spawn_timer: f32,
    pub lifetime: f32,
    pub max_lifetime: f32,
    pub is_active: bool,
    pub state_timer: f32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct AcidSnapshot {
    pub pos: NetVec2,
    pub radius: f32,
    pub lifetime: f32,
    pub dps: f32,
    pub corrosive: bool,
    pub is_director_source: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct BlackHoleSnapshot {
    pub id: usize,
    pub owner_id: usize,
    pub center_pos: NetVec2,
    pub radius: f32,
    pub orbit_angle: f32,
    pub orbit_dist: f32,
    pub orbit_speed: f32,
    pub duration: f32,
    pub is_active: bool,
    pub spin_angle: f32,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct WorldSnapshot {
    pub sequence: u32,
    pub simulation_tick: u32,
    pub game_time: f32,
    #[serde(default = "default_match_duration_secs")]
    pub match_duration_secs: f32,
    #[serde(default)]
    pub is_paused: bool,
    #[serde(default)]
    pub pause_initiator: Option<String>,
    pub bosses: Vec<BossSnapshot>,
    pub director: Option<crate::ecs::world::DirectorState>,
    pub mobs: Vec<MobSnapshot>,
    pub projectiles: Vec<ProjectileSnapshot>,
    pub gems: Vec<GemSnapshot>,
    pub structures: Vec<StructureSnapshot>,
    pub acid_pools: Vec<AcidSnapshot>,
    #[serde(default)]
    pub black_holes: Vec<BlackHoleSnapshot>,
    pub lightning_arcs: Vec<(NetVec2, NetVec2, f32)>,
    pub soul_link_tension: f32,
}

fn default_match_duration_secs() -> f32 {
    crate::core::time::GAME_DURATION_SECS
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SnapshotDetail {
    Full,
    Reduced,
    Low,
}

impl SnapshotDetail {
    pub(crate) fn reduce(self) -> Self {
        match self {
            Self::Full => Self::Reduced,
            Self::Reduced | Self::Low => Self::Low,
        }
    }

    pub(crate) fn increase(self) -> Self {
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
pub(crate) struct SnapshotBuilder {
    scores: Vec<ScoredIndex>,
    snapshot: WorldSnapshot,
}

impl SnapshotBuilder {
    pub(crate) fn build(
        &mut self,
        frame: &ReplicationFrame<'_>,
        sequence: u32,
        recipient: Option<PlayerId>,
        detail: SnapshotDetail,
        recipient_count: usize,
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
                focus[0] = world.bosses[0].boss_pos;
                count = 1;
            }
            count
        };
        let focus = &focus[..focus_count];

        let (mob_cap, projectile_cap, gem_cap, acid_cap) = detail.caps();
        nearest_mob_indices(frame, mob_cap, focus, &mut self.scores, recipient_count);
        snapshot.mobs.clear();
        snapshot.mobs.extend(self.scores.iter().map(|&(_, index)| {
            let mob = &world.mobs[index];
            MobSnapshot {
                id: mob.id, target_boss_id: mob.target_boss_id, pos: mob.pos.into(), vel: mob.vel.into(), health: mob.health.clone(),
                status: mob.status.clone(), tier: mob.tier, radius: mob.radius,
                is_undead: mob.is_undead, is_elite: mob.is_elite,
                is_hero: mob.is_hero, hero_enrage_timer: mob.hero_enrage_timer,
            }
        }));

        select_nearest_indices(world.projectiles, projectile_cap, |p| min_dist_sq_to_focus(p.pos, focus), &mut self.scores);
        snapshot.projectiles.clear();
        snapshot.projectiles.extend(self.scores.iter().map(|&(_, index)| {
            let projectile = &world.projectiles[index];
            ProjectileSnapshot {
                id: projectile.id, pos: projectile.pos.into(), vel: projectile.vel.into(),
                damage: projectile.damage, damage_type: projectile.damage_type,
                radius: projectile.radius, faction: projectile.faction,
                source_weapon: projectile.source_weapon, lifetime: projectile.lifetime,
            }
        }));

        // Keep special XP magnets in range when the ordinary gem budget drops.
        select_nearest_indices(world.gems, gem_cap, |gem| {
            const LOCAL_MAGNET_DISTANCE_SQ: f32 = 700.0 * 700.0;
            let distance = min_dist_sq_to_focus(gem.pos, focus);
            if gem.is_magnet && distance <= LOCAL_MAGNET_DISTANCE_SQ {
                distance - LOCAL_MAGNET_DISTANCE_SQ
            } else {
                distance
            }
        }, &mut self.scores);
        snapshot.gems.clear();
        snapshot.gems.extend(self.scores.iter().map(|&(_, index)| {
            let gem = &world.gems[index];
            GemSnapshot {
                id: gem.id, pos: gem.pos.into(), xp_value: gem.xp_value, is_magnet: gem.is_magnet,
            }
        }));

        select_nearest_indices(world.acid_pools, acid_cap, |pool| min_dist_sq_to_focus(pool.pos, focus), &mut self.scores);
        snapshot.acid_pools.clear();
        snapshot.acid_pools.extend(self.scores.iter().map(|&(_, index)| {
            let pool = &world.acid_pools[index];
            AcidSnapshot {
                pos: pool.pos.into(), radius: pool.radius, lifetime: pool.lifetime,
                dps: pool.dps, corrosive: pool.corrosive, is_director_source: pool.is_director_source,
            }
        }));

        snapshot.bosses.clear();
        snapshot.bosses.extend(world.bosses.iter().map(BossSnapshot::from_player));
        snapshot.structures.clear();
        snapshot.structures.extend(world.structures.iter().map(|structure| StructureSnapshot {
            id: structure.id, pos: structure.pos.into(), health: structure.health.clone(),
            resistances: structure.resistances.clone(), faction: structure.faction,
            radius: structure.radius, structure_type: structure.structure_type,
            pulse_timer: structure.pulse_timer, spawn_timer: structure.spawn_timer,
            lifetime: structure.lifetime, max_lifetime: structure.max_lifetime,
            is_active: structure.is_active, state_timer: structure.state_timer,
        }));
        snapshot.black_holes.clear();
        snapshot.black_holes.extend(world.black_holes.iter().map(|bh| BlackHoleSnapshot {
            id: bh.id, owner_id: bh.owner_id, center_pos: bh.center_pos.into(),
            radius: bh.radius, orbit_angle: bh.orbit_angle, orbit_dist: bh.orbit_dist,
            orbit_speed: bh.orbit_speed, duration: bh.duration, is_active: bh.is_active,
            spin_angle: bh.spin_angle,
        }));
        snapshot.lightning_arcs.clear();
        snapshot.lightning_arcs.extend(frame.lightning_arcs.iter().take(256).map(|&(a, b, t)| (a.into(), b.into(), t)));

        snapshot.sequence = sequence;
        snapshot.simulation_tick = frame.simulation_tick;
        snapshot.game_time = frame.game_time;
        snapshot.match_duration_secs = frame.match_rules.cap_seconds();
        snapshot.director = world.directors.first().cloned();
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

    pub(crate) fn from_frame_with_detail(
        frame: &ReplicationFrame<'_>,
        sequence: u32,
        recipient: Option<PlayerId>,
        detail: SnapshotDetail,
    ) -> Self {
        let mut builder = SnapshotBuilder::default();
        builder.build(frame, sequence, recipient, detail, 1);
        builder.snapshot
    }

    /// Match the budgets enforced by the outgoing encoder, before touching the presentation world.
    pub(crate) fn has_valid_replication_bounds(&self) -> bool {
        !self.bosses.is_empty()
            && self.bosses.len() <= MAX_BOSSES
            && self.mobs.len() <= 600
            && self.projectiles.len() <= 320
            && self.gems.len() <= 350
            && self.acid_pools.len() <= 128
            && self.structures.len() <= 2_048
            && self.black_holes.len() <= 64
            && self.lightning_arcs.len() <= 256
            && self.match_duration_secs.is_finite()
            && self.match_duration_secs > 0.0
            && self.game_time.is_finite()
            && self.game_time >= 0.0
            && self.valid_bosses()
            && self.mobs.iter().all(|mob| mob.pos.is_finite() && mob.vel.is_finite() && mob.radius.is_finite())
            && self.projectiles.iter().all(|projectile| projectile.pos.is_finite() && projectile.vel.is_finite()
                && projectile.radius.is_finite())
            && self.structures.iter().all(|structure| structure.pos.is_finite() && structure.radius.is_finite())
            && self.gems.iter().all(|gem| gem.pos.is_finite())
    }

    fn valid_bosses(&self) -> bool {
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

/// Drives only the presentation projection. Network snapshots remain the authority.
#[derive(Default)]
pub(crate) struct SnapshotInterpolation {
    bosses: Tracks<PlayerId>,
    mobs: Tracks<usize>,
    projectiles: Tracks<usize>,
    received: Option<std::time::Instant>,
    interval: f32,
    tick: Option<u32>,
}

struct Tracks<K> {
    from: std::collections::HashMap<K, Vec2>,
    segments: Vec<(K, Vec2, Vec2)>,
}

impl<K> Default for Tracks<K> {
    fn default() -> Self {
        Self { from: Default::default(), segments: Vec::new() }
    }
}

impl<K: Copy + Eq + std::hash::Hash> Tracks<K> {
    fn replace(&mut self, entries: impl Iterator<Item = (K, Vec2)>, max_distance: f32) {
        self.from.clear();
        self.from.extend(self.segments.iter().map(|&(id, _, target)| (id, target)));
        self.segments.clear();
        self.segments.extend(entries.map(|(id, target)| {
            let previous = self.from.get(&id).copied()
                .filter(|pos| pos.distance_squared(target) <= max_distance * max_distance)
                .unwrap_or(target);
            (id, previous, target)
        }));
    }
}

impl SnapshotInterpolation {
    pub(crate) fn push(&mut self, snapshot: &WorldSnapshot, now: std::time::Instant) {
        let previous_tick = self.tick.replace(snapshot.simulation_tick);
        if previous_tick == Some(snapshot.simulation_tick) {
            // Repeated snapshots while paused carry the same positions.
            return;
        }
        let interval = previous_tick.map_or(0.0, |tick| {
            snapshot.simulation_tick.saturating_sub(tick) as f32 * crate::core::time::FIXED_SIM_DT
        });
        self.interval = interval.clamp(0.0, 0.2);
        self.received = Some(now);
        self.bosses.replace(snapshot.bosses.iter().map(|boss| (boss.id, boss.pos.into())), 140.0);
        self.mobs.replace(snapshot.mobs.iter().map(|mob| (mob.id, mob.pos.into())), 160.0);
        self.projectiles.replace(snapshot.projectiles.iter().map(|proj| (proj.id, proj.pos.into())), 260.0);
    }

    pub(crate) fn apply(&self, world: &mut World, now: std::time::Instant) {
        let Some(received) = self.received else { return; };
        let alpha = if self.interval > 0.0 {
            (now.duration_since(received).as_secs_f32() / self.interval).min(1.0)
        } else {
            1.0
        };
        for &(id, start, end) in &self.bosses.segments {
            if let Some(boss) = world.boss_by_id_mut(id) {
                boss.boss_pos = start.lerp(end, alpha);
            }
        }
        let mut changed = false;
        for (mob, &(id, start, end)) in world.mobs.iter_mut().zip(&self.mobs.segments) {
            if mob.id == id {
                let pos = start.lerp(end, alpha);
                changed |= mob.pos != pos;
                mob.pos = pos;
            }
        }
        for (projectile, &(id, start, end)) in world.projectiles.iter_mut().zip(&self.projectiles.segments) {
            if projectile.id == id {
                projectile.pos = start.lerp(end, alpha);
            }
        }
        if changed {
            world.rebuild_spatial_grid();
        }
    }
}

/// Replaces the projected roster and focuses the local player's actor for the HUD.
pub fn apply_to_world(mut snapshot: WorldSnapshot, world: &mut World, local_player_id: PlayerId) {
    let Some(local_index) = snapshot.bosses.iter().position(|boss| boss.id == local_player_id) else {
        return;
    };
    if snapshot.bosses.len() > MAX_BOSSES || !snapshot.valid_bosses() {
        return;
    }
    // Rotate the host order so the local focus stays first and the ring stays cyclic.
    snapshot.bosses.rotate_left(local_index);
    let players = snapshot.bosses.into_iter().map(BossSnapshot::into_player).collect();
    let Some(mut roster) = BossRoster::from_players(players) else { return; };
    // Aiming waypoints and control mode belong to the local view, not the wire DTO.
    roster[0].waypoints = std::mem::take(&mut world.bosses[0].waypoints);
    roster[0].human_controlled = world.bosses[0].human_controlled;
    world.bosses = roster;
    world.simulation_tick = snapshot.simulation_tick;
    world.game_time = snapshot.game_time;
    world.match_rules = crate::core::time::MatchRules::with_cap_seconds(snapshot.match_duration_secs);
    world.is_network_paused = snapshot.is_paused;
    world.pause_initiator = snapshot.pause_initiator;
    world.directors.clear();
    if let Some(director) = snapshot.director { world.directors.push(director); }

    world.mobs = snapshot.mobs.into_iter().map(|mob| MobEntity {
        id: mob.id, target_boss_id: mob.target_boss_id, pos: mob.pos.into(), vel: mob.vel.into(), speed: 0.0,
        health: mob.health, resistances: Resistances::default(), status: mob.status,
        damage: 0.0, tier: mob.tier, radius: mob.radius, is_undead: mob.is_undead,
        is_elite: mob.is_elite, knockback_immune: false, knockback_vel: Vec2::ZERO,
        attack_timer: 0.0,
        is_hero: mob.is_hero,
        hero_enrage_timer: mob.hero_enrage_timer,
        hero_skill_timers: [0.0; 4],
        attack_count: 0,
        has_duplicated: false,
        owner_hero_id: None,
        last_hit_boss_id: None,
    }).collect();
    world.projectiles = snapshot.projectiles.into_iter().map(|projectile| ProjectileEntity {
        id: projectile.id, pos: projectile.pos.into(), prev_pos: projectile.pos.into(), vel: projectile.vel.into(),
        damage: projectile.damage, damage_type: projectile.damage_type, armor_penetration: 0.0,
        lifetime: projectile.lifetime, radius: projectile.radius, pierce: 0,
        faction: projectile.faction, owner_boss_id: None, source_weapon: projectile.source_weapon, homing_strength: 0.0,
    }).collect();
    world.gems = snapshot.gems.into_iter().map(|gem| SoulGemEntity {
        id: gem.id, pos: gem.pos.into(), xp_value: gem.xp_value, is_magnet: gem.is_magnet,
    }).collect();
    world.structures = snapshot.structures.into_iter().map(|structure| StructureEntity {
        id: structure.id, pos: structure.pos.into(), health: structure.health,
        resistances: structure.resistances, faction: structure.faction, radius: structure.radius,
        structure_type: structure.structure_type, pulse_timer: structure.pulse_timer,
        spawn_timer: structure.spawn_timer, lifetime: structure.lifetime,
        max_lifetime: structure.max_lifetime, is_active: structure.is_active,
        state_timer: structure.state_timer,
    }).collect();
    world.acid_pools = snapshot.acid_pools.into_iter().map(|pool| AcidPoolEntity {
        pos: pool.pos.into(), radius: pool.radius, lifetime: pool.lifetime, dps: pool.dps,
        corrosive: pool.corrosive, is_director_source: pool.is_director_source, owner_boss_id: None,
    }).collect();
    world.black_holes = snapshot.black_holes.into_iter().map(|bh| crate::ecs::world::BlackHoleEntity {
        id: bh.id,
        owner_id: bh.owner_id,
        center_pos: bh.center_pos.into(),
        radius: bh.radius,
        orbit_angle: bh.orbit_angle,
        orbit_dist: bh.orbit_dist,
        orbit_speed: bh.orbit_speed,
        duration: bh.duration,
        is_active: bh.is_active,
        spin_angle: bh.spin_angle,
    }).collect();
    world.replace_replicated_arcs(snapshot.lightning_arcs.into_iter().map(|(a, b, t)| (a.into(), b.into(), t)));
    world.soul_link_tension = snapshot.soul_link_tension;
    world.rebuild_spatial_grid();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_world_snapshot_pause_synchronization() {
        let mut world = World::new();
        world.is_network_paused = true;
        world.pause_initiator = Some("Босс (Игрок)".to_string());

        let snapshot = WorldSnapshot::from_frame(&world.replication_frame(), 42);
        assert!(snapshot.is_paused);
        assert_eq!(snapshot.pause_initiator.as_deref(), Some("Босс (Игрок)"));

        let json = serde_json::to_string(&snapshot).expect("Serialize snapshot");
        let decoded: WorldSnapshot = serde_json::from_str(&json).expect("Deserialize snapshot");
        assert!(decoded.is_paused);
        assert_eq!(decoded.pause_initiator.as_deref(), Some("Босс (Игрок)"));

        let mut client_world = World::new();
        assert!(!client_world.is_network_paused);
        apply_to_world(decoded, &mut client_world, 1);
        assert!(client_world.is_network_paused);
        assert_eq!(client_world.pause_initiator.as_deref(), Some("Босс (Игрок)"));
    }

    #[test]
    fn test_apply_to_world_rebuilds_spatial_grid() {
        let mut host_world = World::new();
        host_world.match_rules = crate::core::time::MatchRules::with_cap_seconds(30.026);
        let mob_pos = Vec2::new(1200.0, 900.0);
        host_world.mobs.push(MobEntity::new_test(501, mob_pos, 1));
        host_world.rebuild_spatial_grid();

        let snapshot = WorldSnapshot::from_frame(&host_world.replication_frame(), 7);
        assert_eq!(snapshot.match_duration_secs, 30.05);
        let mut client_world = World::new();
        apply_to_world(snapshot, &mut client_world, 1);

        assert_eq!(client_world.mobs.len(), 1);
        assert_eq!(client_world.match_rules.cap_ticks(), 601);
        assert_eq!(client_world.spatial_grid.len(), 1);
        let nearby = client_world.spatial_grid.query_nearby(mob_pos, 100.0);
        assert_eq!(nearby, vec![0]);
    }

    #[test]
    fn snapshot_preserves_stable_ids_and_focuses_the_guest_without_losing_its_waypoint() {
        let mut host = World::new();
        assert!(host.add_coop_boss(4, Vec2::new(400.0, 800.0), "focus", 2));
        assert!(host.add_coop_boss(2, Vec2::new(500.0, 900.0), "ally", 1));
        let focus = host.boss_by_id_mut(4).unwrap();
        focus.boss_health.current = 314.0;
        focus.boss_inventory.current_xp = 27.0;
        focus.revive_progress = 1.25;
        host.simulation_tick = 40;
        let snapshot = WorldSnapshot::from_frame(&host.replication_frame(), 8);
        assert!(snapshot.has_valid_replication_bounds());
        assert_eq!(snapshot.bosses.iter().map(|boss| boss.id).collect::<Vec<_>>(), [1, 4, 2]);

        let mut view = World::new();
        let waypoint = Vec2::new(420.0, 830.0);
        view.bosses[0].waypoints.push_back(waypoint);
        view.bosses[0].human_controlled = true;
        apply_to_world(snapshot.clone(), &mut view, 4);
        assert_eq!(view.bosses.iter().map(|boss| boss.id).collect::<Vec<_>>(), [4, 2, 1]);
        assert!(view.bosses[0].human_controlled);
        assert_eq!(view.bosses[0].waypoints.front().copied(), Some(waypoint));
        assert_eq!(view.bosses[0].boss_health.current, 314.0);
        assert_eq!(view.bosses[0].boss_inventory.current_xp, 27.0);
        assert_eq!(view.bosses[0].revive_progress, 1.25);

        let mut malformed = snapshot;
        malformed.simulation_tick = 200;
        malformed.bosses[0].id = 4;
        assert!(!malformed.has_valid_replication_bounds());
        apply_to_world(malformed, &mut view, 4);
        assert_eq!(view.simulation_tick, 40, "reject a malformed roster atomically");
        assert_eq!(view.bosses[0].waypoints.front().copied(), Some(waypoint));
    }

    #[test]
    fn guest_focus_keeps_host_soul_link_edges_with_a_downed_boss() {
        use crate::ecs::systems::coop::SoulLinkRing;

        fn edges(world: &World) -> Vec<(PlayerId, PlayerId)> {
            let ring = SoulLinkRing::from_bosses(&world.bosses);
            ring.edges().map(|(a, b)| (world.bosses[a].id, world.bosses[b].id)).collect()
        }

        let mut host = World::new();
        for id in [7, 4, 8, 3] {
            assert!(host.add_coop_boss(id, Vec2::ZERO, "ally", 0));
        }
        host.bosses[0].boss_health.current = 0.0;
        let snapshot = WorldSnapshot::from_frame(&host.replication_frame(), 9);
        let mut guest = World::new();
        apply_to_world(snapshot, &mut guest, 4);
        assert_eq!(guest.bosses[0].id, 4);
        assert_eq!(edges(&host), [(7, 4), (4, 8), (8, 3), (3, 7)]);
        assert_eq!(edges(&guest), edges(&host));
    }

    #[test]
    fn snapshot_carries_replicated_arcs_and_excludes_local_events() {
        use crate::ecs::world::AudioEvent;
        use macroquad::prelude::WHITE;

        let mut host = World::new();
        host.replace_replicated_arcs([(Vec2::X, Vec2::Y, 0.2)]);
        let baseline = WorldSnapshot::from_frame(&host.replication_frame(), 10);

        host.push_audio(AudioEvent::BossDash);
        host.add_floating_text(Vec2::ZERO, "local".into(), WHITE, 1.0);
        host.spawn_particles(Vec2::ZERO, 2, WHITE, 40.0);
        let frame = host.render_frame();
        assert_eq!(frame.effects.lightning_arcs, [(Vec2::X, Vec2::Y, 0.2)]);
        assert_eq!(frame.effects.floating_texts.len(), 1);
        assert_eq!(frame.effects.particles.len(), 2);

        let outgoing = WorldSnapshot::from_frame(&host.replication_frame(), 10);
        assert_eq!(serde_json::to_value(&outgoing).unwrap(), serde_json::to_value(&baseline).unwrap());
        let mut guest = World::new();
        apply_to_world(outgoing, &mut guest, 1);
        assert_eq!(guest.visual_effects().lightning_arcs, [(Vec2::X, Vec2::Y, 0.2)]);
        assert!(guest.visual_effects().particles.is_empty());
        assert_eq!(host.drain_audio_events().collect::<Vec<_>>(), [AudioEvent::BossDash]);
        assert!(host.pending_audio_events().is_empty());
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
        assert!(world.mobs[moved].pos.distance_squared(focus[0]) > 3000.0 * 3000.0);
        world.mobs[moved].pos = focus[0];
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
        world.bosses[0].boss_pos = primary;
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
                scores.push((min_dist_sq_to_focus(world.mobs[index].pos, focus), index));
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
                        0 => select_nearest_indices(&world.mobs, k, |mob| min_dist_sq_to_focus(mob.pos, focus), scores),
                        1 => {
                            if !fill_ring_mob_scores(frame.state(), k, focus, scores) {
                                select_nearest_indices(&world.mobs, k, |mob| min_dist_sq_to_focus(mob.pos, focus), scores);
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
