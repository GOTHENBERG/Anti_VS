//! Guest-owned render state and interpolation between accepted host samples.
use std::collections::HashMap;
use std::hash::Hash;
use std::time::Instant;

use macroquad::prelude::Vec2;

use super::{client_effects::ClientEffects, snapshot::WorldSnapshot};
use crate::core::{
    MAP_HEIGHT, MAP_WIDTH,
    spatial_grid::SpatialGrid,
    time::{FIXED_SIM_DT, MatchRules},
};
use crate::ecs::mobs::VisibleMobs;
use crate::ecs::world::{AcidPoolEntity, BlackHoleEntity, BossPlayerState, BossRoster, MatchView, PlayerId, ProjectileEntity, SoulGemEntity, StructureEntity};
#[cfg(test)]
use crate::ecs::world::MobEntity;
use crate::window_presentation::{LocalDrawPose, PresentationState, RenderFrame};
#[path = "client_projection/local_motion.rs"]
mod local_motion;

pub(crate) struct ClientProjection {
    pub bosses: BossRoster,
    pub directors: crate::ecs::directors::DirectorTable,
    pub mobs: VisibleMobs,
    pub projectiles: crate::ecs::projectiles::ProjectileTable,
    pub gems: crate::ecs::gems::GemTable,
    structures: crate::ecs::structures::StructureTable,
    acid_pools: crate::ecs::acid_pools::AcidPoolTable,
    black_holes: crate::ecs::black_holes::BlackHoleTable,
    pub spatial_grid: SpatialGrid,
    soul_link_tension: f32,
    pub effects: PresentationState,
    transient_effects: ClientEffects,
    pub simulation_tick: u32,
    pub match_rules: MatchRules,
    pub is_network_paused: bool,
    pub pause_initiator: Option<String>,
    last_sequence: u32,
    received: Option<Instant>,
    interval: f32,
    boss_tracks: Tracks<PlayerId>,
    local_motion: local_motion::LocalMotion,
    mob_tracks: Tracks<usize>,
    projectile_tracks: Tracks<usize>,
}

impl Default for ClientProjection {
    fn default() -> Self {
        // BossRoster requires a focus. The window waits for a baseline before drawing it.
        let focus = BossPlayerState::new(1, Vec2::new(MAP_WIDTH, MAP_HEIGHT) * 0.5, "", 0);
        Self {
            bosses: BossRoster::from_players(vec![focus]).unwrap(),
            directors: crate::ecs::directors::DirectorTable::new(),
            mobs: VisibleMobs::default(),
            projectiles: crate::ecs::projectiles::ProjectileTable::new(),
            gems: crate::ecs::gems::GemTable::new(),
            structures: crate::ecs::structures::StructureTable::new(),
            acid_pools: crate::ecs::acid_pools::AcidPoolTable::new(),
            black_holes: crate::ecs::black_holes::BlackHoleTable::new(),
            spatial_grid: SpatialGrid::new(MAP_WIDTH, MAP_HEIGHT),
            soul_link_tension: 0.0,
            effects: Default::default(),
            transient_effects: Default::default(),
            simulation_tick: 0,
            match_rules: MatchRules::default(),
            is_network_paused: false,
            pause_initiator: None,
            last_sequence: 0,
            received: None,
            interval: 0.0,
            boss_tracks: Default::default(),
            local_motion: Default::default(),
            mob_tracks: Default::default(),
            projectile_tracks: Default::default(),
        }
    }
}

#[derive(Clone, Copy)]
struct Segment {
    start: Vec2,
    end: Vec2,
}

impl Segment {
    fn sample(self, alpha: f32) -> Vec2 {
        if alpha >= 1.0 {
            self.end
        } else {
            self.start.lerp(self.end, alpha)
        }
    }
}

// Keep endpoints in the current render order, matching the previous sample by stable ID.
#[derive(Default)]
struct Tracks<K> {
    previous: HashMap<K, Segment>,
    current: Vec<(K, Segment)>,
}

impl<K: Copy + Eq + Hash> Tracks<K> {
    fn replace(
        &mut self,
        entries: impl Iterator<Item = (K, Vec2, bool)>,
        max_distance: f32,
        same_tick: bool,
    ) {
        self.previous.clear();
        self.previous.extend(self.current.drain(..));
        self.current.extend(entries.map(|(id, end, continuous)| {
            let start = self
                .previous
                .get(&id)
                .filter(|_| continuous)
                .map_or(end, |old| {
                    if same_tick {
                        if old.end == end { old.start } else { end }
                    } else if old.end.distance_squared(end) <= max_distance * max_distance {
                        old.end
                    } else {
                        end
                    }
                });
            (id, Segment { start, end })
        }));
    }
}

impl ClientProjection {
    pub fn ready(&self) -> bool {
        self.received.is_some()
    }
    pub fn window_ms(&self) -> u32 {
        (self.interval * 1000.0).round() as u32
    }

    pub fn match_view(&self) -> MatchView<'_> {
        MatchView {
            bosses: &self.bosses,
            directors: &self.directors,
            mobs: &self.mobs,
            mob_speeds: &[],
            mob_resistances: &[],
            projectiles: &self.projectiles,
            gems: &self.gems,
            structures: &self.structures,
            acid_pools: &self.acid_pools,
            black_holes: &self.black_holes,
            spatial_grid: &self.spatial_grid,
            soul_link_tension: self.soul_link_tension,
        }
    }

    pub fn render_frame(&self) -> RenderFrame<'_> {
        RenderFrame {
            state: self.match_view(),
            local_draw: LocalDrawPose::default(),
            mob_hits: self.effects.mob_hits(),
            effects: self.effects.visual_effects(),
            boss_model: None,
        }
    }

    pub fn accept(&mut self, snapshot: WorldSnapshot, local_id: PlayerId, now: Instant) -> bool {
        self.accept_at(snapshot, local_id, now, now)
    }

    pub(super) fn accept_at(
        &mut self,
        mut snapshot: WorldSnapshot,
        local_id: PlayerId,
        received: Instant,
        now: Instant,
    ) -> bool {
        let Some(index) = snapshot.bosses.iter().position(|boss| boss.id == local_id) else {
            return false;
        };
        if !snapshot.valid_bosses() || !snapshot.ids_fit_projection() {
            return false;
        }
        snapshot.bosses.rotate_left(index);
        let players = snapshot
            .bosses
            .into_iter()
            .map(|boss| boss.into_player())
            .collect();
        let Some(mut roster) = BossRoster::from_players(players) else {
            return false;
        };

        let ticks = snapshot.simulation_tick.checked_sub(self.simulation_tick);
        let same_focus = self.ready() && self.bosses.id[0] == local_id;
        let continuous = same_focus && matches!(ticks, Some(0..=4));
        // A missed snapshot may have omitted a budgeted entity that is visible again.
        let continuous_interest = continuous && snapshot.sequence == self.last_sequence.wrapping_add(1);
        if !continuous_interest {
            self.effects.reset_mob_hits();
        }
        self.last_sequence = snapshot.sequence;
        let same_tick = continuous && ticks == Some(0);
        if !same_tick {
            self.interval = if continuous {
                ticks.unwrap() as f32 * FIXED_SIM_DT
            } else {
                0.0
            };
            self.received = Some(received);
        }

        // A same-tick or unobserved death/revive can still renew the host's invulnerability.
        // A dash can be shorter than its usual distance when it ends at the arena boundary.
        let old = self.bosses.row(0);
        let fresh = roster.row(0);
        let old_pos = self.boss_tracks.current.first().map(|(_, s)| s.end);
        let stable = same_focus && old.boss_health.is_alive() == fresh.boss_health.is_alive()
            && snapshot.is_paused == self.is_network_paused
            && fresh.boss_dash_cooldown <= old.boss_dash_cooldown
            && fresh.boss_invulnerable_timer <= old.boss_invulnerable_timer;
        // Same-tick keepalives do not renew the prediction budget.
        if !same_tick || !stable || old_pos != Some(fresh.boss_pos) {
            self.local_motion.observe(fresh.boss_pos, fresh.boss_inventory.get_movement_speed(160.0),
                received, now, stable && !same_tick && continuous
                    && old_pos.is_some_and(|p| p.distance_squared(fresh.boss_pos) <= 140.0*140.0),
                fresh.boss_health.is_alive() && !snapshot.is_paused);
        }
        self.boss_tracks.replace(
            roster.iter().map(|boss| {
                let keep = continuous
                    && self.bosses.index_of(boss.id).is_some_and(|i| {
                        let old = self.bosses.row(i);
                        old.boss_health.is_alive() == boss.boss_health.is_alive()
                            && boss.boss_invulnerable_timer <= old.boss_invulnerable_timer
                            && boss.boss_dash_cooldown <= old.boss_dash_cooldown
                    });
                (boss.id, boss.boss_pos, keep)
            }),
            140.0,
            same_tick,
        );
        if same_focus {
            roster.waypoints[0] = std::mem::take(&mut self.bosses.waypoints[0]);
        }
        roster.human_controlled[0] = true;
        self.bosses = roster;
        self.simulation_tick = snapshot.simulation_tick;
        self.match_rules = MatchRules::with_cap_seconds(snapshot.match_duration_secs);
        self.is_network_paused = snapshot.is_paused;
        self.pause_initiator = snapshot.pause_initiator;
        self.directors.clear();
        if let Some(director) = snapshot.director {
            self.directors.push(director.into());
        }
        self.mobs.clear();
        self.mobs.reserve(snapshot.mobs.len());
        for mob in snapshot.mobs {
            self.mobs.push(mob.into());
        }
        self.projectiles.clear();
        self.projectiles
            .extend(snapshot.projectiles.into_iter().map(ProjectileEntity::from));
        self.gems.clear();
        self.gems
            .extend(snapshot.gems.into_iter().map(SoulGemEntity::from));
        self.structures.clear();
        self.structures
            .extend(snapshot.structures.into_iter().map(StructureEntity::from));
        self.acid_pools.clear();
        self.acid_pools
            .extend(snapshot.acid_pools.into_iter().map(AcidPoolEntity::from));
        self.black_holes.clear();
        self.black_holes
            .extend(snapshot.black_holes.into_iter().map(BlackHoleEntity::from));
        self.transient_effects.accept(
            snapshot.simulation_tick,
            received,
            snapshot.lightning_arcs,
            &self.bosses,
        );
        self.soul_link_tension = snapshot.soul_link_tension;
        self.mob_tracks.replace(
            self.mobs.ids().iter().zip(self.mobs.positions())
                .map(|(&id, &pos)| (id, pos, continuous_interest)),
            160.0,
            same_tick,
        );
        self.projectile_tracks.replace(
            self.projectiles.id.iter().zip(self.projectiles.pos.iter())
                .map(|(&id, &pos)| (id, pos, continuous_interest)),
            260.0,
            same_tick,
        );
        self.sample(now, true);
        true
    }

    pub fn advance(&mut self, now: Instant) {
        self.sample(now, false);
    }

    /// Advance the presentation predictor without changing the sampled roster.
    pub(crate) fn local_draw_pose(&mut self, now: Instant, direction: Vec2, active: bool) -> LocalDrawPose {
        LocalDrawPose(self.local_motion.present(now, direction, active).map(|pos| {
            pos.clamp(Vec2::splat(35.0), Vec2::new(MAP_WIDTH - 35.0, MAP_HEIGHT - 35.0))
        }))
    }

    fn sample(&mut self, now: Instant, roster_changed: bool) {
        let Some(received) = self.received else {
            return;
        };
        self.transient_effects
            .sample(now, &mut self.bosses, &mut self.effects);
        let alpha = if self.interval > 0.0 {
            (now.saturating_duration_since(received).as_secs_f32() / self.interval).min(1.0)
        } else {
            1.0
        };
        for (boss, (_, track)) in self.bosses.iter_mut().zip(&self.boss_tracks.current) {
            *boss.boss_pos = track.sample(alpha);
        }
        let mut rebuild = roster_changed;
        for (position, (_, track)) in self.mobs.positions_mut().iter_mut().zip(&self.mob_tracks.current) {
            let pos = track.sample(alpha);
            rebuild |= *position != pos;
            *position = pos;
        }
        for (position, (_, track)) in self.projectiles.pos.iter_mut().zip(&self.projectile_tracks.current) {
            *position = track.sample(alpha);
        }
        if rebuild {
            self.spatial_grid.rebuild_from_positions(self.mobs.positions());
        }
    }
}

#[cfg(test)]
#[path = "client_projection/narrow_track_tests.rs"]
mod narrow_track_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ecs::world::World, network::snapshot_v1 as wire, play_scene::PlayScene};
    use std::time::Duration;

    fn point(x: f32) -> Vec2 {
        Vec2::new(x, 512.0)
    }

    #[test]
    fn v1_lost_traces_stay_absent_and_coincident_arcs_share_one_visual() {
        use crate::network::snapshot_codec::{SnapshotDecoder, SnapshotEncoder};

        let mut host = World::new();
        let start = Instant::now();
        let mut view = ClientProjection::default();
        let mut encoder = SnapshotEncoder::default();
        let mut decoder = SnapshotDecoder::default();
        let mut deliver = |host: &World, sequence, elapsed| {
            let snapshot = WorldSnapshot::from_frame(&host.replication_frame(), sequence);
            let decoded = decoder.decode(encoder.encode(&snapshot).unwrap()).unwrap();
            assert!(view.accept(decoded, 1, start + Duration::from_millis(elapsed)));
            (
                view.render_frame().effects.lightning_arcs.len(),
                view.bosses.death_ray_active[0].is_some(),
            )
        };
        assert_eq!(deliver(&host, 1, 0), (0, false));

        // The host cast exists entirely inside the lost interval. Only the
        // subsequent authoritative state reaches the guest.
        host.simulation_tick = 2;
        let arc = (point(500.0), point(600.0), 0.22);
        host.replace_replicated_arcs([arc]);
        host.bosses.death_ray_active[0] = Some((arc.0, arc.1, 0.28));
        let lost = WorldSnapshot::from_frame(&host.replication_frame(), 2);
        assert_eq!(lost.lightning_arcs.len(), 1);
        assert!(lost.bosses[0].death_ray.is_some());
        host.simulation_tick = 10;
        host.replace_replicated_arcs([]);
        host.bosses.death_ray_active[0] = None;
        assert_eq!(deliver(&host, 3, 500), (0, false));

        // V1 has no arc event ID. Equal geometry and expiry produces one
        // visual, including if that same sample is published again.
        host.simulation_tick = 12;
        host.replace_replicated_arcs([arc, arc]);
        assert_eq!(deliver(&host, 4, 600), (1, false));
        assert_eq!(deliver(&host, 5, 700), (1, false));
        assert_eq!(deliver(&host, 6, 900), (0, false));
    }

    #[test]
    fn traces_survive_snapshot_loss_once_and_expire_across_pause_and_late_frames() {
        let mut host = World::new();
        assert!(host.add_coop_boss(2, point(500.0), "ally", 0));
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut view = ClientProjection::default();
        let mut snapshot = WorldSnapshot::from_frame(&host.replication_frame(), 1);
        snapshot.simulation_tick = 10;
        let line = (point(500.0).into(), point(600.0).into());
        snapshot.lightning_arcs.push((line.0, line.1, 0.22));
        snapshot.bosses[1].death_ray = Some((line.0, line.1, 0.28));
        assert!(view.accept(snapshot.clone(), 1, start));
        assert_eq!(view.render_frame().effects.lightning_arcs.len(), 1);
        assert!(view.bosses.death_ray_active[1].is_some());

        // No update for one interval. A newer snapshot also omits the traces.
        view.advance(at(100));
        assert!((view.render_frame().effects.lightning_arcs[0].2 - 0.12).abs() < 0.001);
        let mut omitted = snapshot.clone();
        omitted.sequence = 3;
        omitted.simulation_tick = 12;
        omitted.lightning_arcs.clear();
        omitted.bosses[1].death_ray = None;
        assert!(view.accept(omitted, 1, at(100)));
        assert_eq!(view.render_frame().effects.lightning_arcs.len(), 1);
        assert!(view.bosses.death_ray_active[1].is_some());

        // A delayed older tick has no visual effect. The same cast from the
        // current tick is still fading, despite that snapshot arriving late.
        assert!(view.accept(snapshot.clone(), 1, at(160)));
        snapshot.simulation_tick = 12;
        snapshot.lightning_arcs[0].2 = 0.22 - 2.0 * FIXED_SIM_DT;
        snapshot.bosses[1].death_ray.as_mut().unwrap().2 = 0.28 - 2.0 * FIXED_SIM_DT;
        assert!(view.accept(snapshot.clone(), 1, at(170)));
        assert!((view.render_frame().effects.lightning_arcs[0].2 - 0.05).abs() < 0.001);
        view.advance(at(221));
        assert!(view.render_frame().effects.lightning_arcs.is_empty());
        assert!(view.bosses.death_ray_active[1].is_some());
        view.advance(at(281));
        snapshot.is_paused = true;
        assert!(view.accept(snapshot.clone(), 1, at(470)));
        assert!(view.render_frame().effects.lightning_arcs.is_empty());
        assert!(view.bosses.death_ray_active[1].is_none());

        // A new cast uses the same coordinates and distinct host expiry.
        snapshot.is_paused = false;
        snapshot.simulation_tick = 18;
        snapshot.lightning_arcs[0].2 = 0.22;
        snapshot.bosses[1].death_ray.as_mut().unwrap().2 = 0.28;
        assert!(view.accept(snapshot.clone(), 1, at(600)));
        assert_eq!(view.render_frame().effects.lightning_arcs.len(), 1);
        assert!(view.bosses.death_ray_active[1].is_some());

        // Receiving a sample on time and only rendering it much later
        // consumes its remaining display time.
        let mut late = ClientProjection::default();
        assert!(late.accept_at(snapshot, 1, at(600), at(900)));
        assert!(late.render_frame().effects.lightning_arcs.is_empty());
        assert!(late.bosses.death_ray_active[1].is_none());
    }

    fn shot(id: u64, x: f32) -> wire::Projectile {
        wire::Projectile {
            id,
            pos: point(x).into(),
            vel: Vec2::X.into(),
            damage: 1.0,
            damage_type: wire::DamageType::Physical,
            radius: 1.0,
            faction: wire::Faction::Boss,
            source_weapon: None,
            lifetime: 2.0,
        }
    }

    #[test]
    fn tracks_match_ids_across_reorder_pause_and_visibility_changes() {
        let mut host = World::new();
        host.mobs.push(MobEntity::new_test(1, point(500.0), 1));
        host.mobs.push(MobEntity::new_test(2, point(1300.0), 1));
        let mut sample = WorldSnapshot::from_frame(&host.replication_frame(), u32::MAX);
        sample.projectiles = vec![shot(1, 600.0), shot(2, 800.0)];
        let mut view = ClientProjection::default();
        let t0 = Instant::now();
        assert!(view.accept(sample.clone(), 1, t0));
        sample.sequence = 0;
        sample.simulation_tick = 2;
        sample.mobs.reverse();
        sample.mobs[0].pos = point(1600.0).into(); // teleport
        sample.mobs[1].pos = point(600.0).into();
        sample.projectiles.reverse();
        sample.projectiles[0].pos = point(1200.0).into(); // teleport
        sample.projectiles[1].pos = point(700.0).into();
        let t1 = t0 + Duration::from_millis(100);
        assert!(view.accept(sample.clone(), 1, t1));
        let halfway = t1 + Duration::from_millis(50);
        view.advance(halfway);
        assert_eq!(
            (view.mobs.row(0).pos, view.mobs.row(1).pos),
            (point(1600.0), point(550.0))
        );
        assert_eq!(
            (view.projectiles.pos[0], view.projectiles.pos[1]),
            (point(1200.0), point(650.0))
        );
        assert!(view.spatial_grid.covers_slice(view.mobs.positions(), |&pos| pos));

        // Unchanged endpoints keep their original clock. Corrections at the same tick snap.
        sample.sequence += 1;
        sample.mobs.reverse();
        sample.projectiles[0].pos = point(1210.0).into();
        assert!(view.accept(sample.clone(), 1, halfway));
        assert_eq!(view.mobs.row(0).pos, point(550.0));
        assert_eq!(view.projectiles.pos[0], point(1210.0));
        assert_eq!(view.projectiles.pos[1], point(650.0));

        let absent = sample.mobs.remove(0);
        sample.sequence += 1;
        let t2 = t1 + Duration::from_millis(100);
        sample.simulation_tick += 2;
        view.accept(sample.clone(), 1, t2);
        assert_eq!(view.mobs.len(), 1);
        sample.sequence += 1;
        sample.simulation_tick += 2;
        sample.mobs.push(wire::Mob {
            pos: point(620.0).into(),
            ..absent
        });
        view.accept(sample, 1, t2 + Duration::from_millis(100));
        assert_eq!(view.mobs.row(1).pos, point(620.0));
        assert!(view.spatial_grid.covers_slice(view.mobs.positions(), |&pos| pos));
    }

    #[test]
    fn draw_pose_clamps_only_the_rotated_local_slot_without_changing_the_roster() {
        let bits = |p: Vec2| [p.x.to_bits(), p.y.to_bits()];
        let now = Instant::now();
        let sampled = Vec2::new(MAP_WIDTH - 36., 36.);
        let mut host = World::new();
        assert!(host.add_coop_boss(4, sampled, "guest", 0));
        let remote = host.bosses.boss_pos[0];
        let mut guest = ClientProjection::default();
        let empty = guest.local_draw_pose(now, Vec2::X, true);
        assert_eq!(bits(empty.at(0, sampled)), bits(sampled));
        assert!(guest.accept(WorldSnapshot::from_frame(&host.replication_frame(), 1), 4, now));
        let t = now + Duration::from_millis(100);
        let pose = guest.local_draw_pose(t, Vec2::new(1., -1.), true);
        let clamped = Vec2::new(MAP_WIDTH - 35., 35.);
        {
            let frame = guest.render_frame().with_local_draw(pose);
            assert_eq!((frame.state.bosses.id[0], frame.state.bosses.id[1]), (4, 1));
            assert_eq!(bits(frame.boss_draw_pos(0)), bits(clamped));
            assert_eq!(bits(frame.boss_draw_pos(1)), bits(remote));
            assert_eq!(bits(frame.state.bosses.boss_pos[0]), bits(sampled));
            assert_eq!(bits(pose.camera_target(true, sampled)), bits(clamped));
            assert_eq!(bits(pose.camera_target(false, remote)), bits(remote));
        }
        // Leaving keyboard play must clear the accumulated lead, even at the same time.
        let inactive = guest.local_draw_pose(t, Vec2::X, false);
        assert_eq!(bits(inactive.camera_target(true, sampled)), bits(sampled));
        let resumed = guest.local_draw_pose(t, Vec2::ZERO, true);
        assert_eq!(bits(resumed.at(0, sampled)), bits(sampled));
        assert_eq!(bits(guest.bosses.boss_pos[0]), bits(sampled));
        assert_eq!(bits(guest.bosses.boss_pos[1]), bits(remote));
    }

    #[test]
    fn followed_camera_and_local_boss_use_the_same_sample_on_discontinuities() {
        let mut host = World::new();
        host.add_coop_boss(4, point(900.0), "guest", 0);
        let mut view = ClientProjection::default();
        let t0 = Instant::now();
        let mut now = t0;
        let mut publish = |host: &World, view: &mut ClientProjection| {
            now += Duration::from_millis(100);
            assert!(view.accept(
                WorldSnapshot::from_frame(&host.replication_frame(), 1),
                4,
                now
            ));
            now
        };
        publish(&host, &mut view);
        host.simulation_tick = 2;
        host.bosses.boss_pos[1] = point(1000.0);
        let t1 = publish(&host, &mut view);
        view.advance(t1 + Duration::from_millis(50));
        fn check(view: ClientProjection, expected: Vec2) -> ClientProjection {
            let scene = PlayScene::Guest(view);
            let free = point(2000.0);
            let viewport = Vec2::new(800.0, 600.0);
            assert_eq!(scene.render_frame().state.bosses.boss_pos[0], expected);
            assert_eq!(scene.camera(free, 1.0, viewport, true).target, expected);
            assert_eq!(scene.camera(free, 1.0, viewport, false).target, free);
            let PlayScene::Guest(view) = scene else {
                unreachable!()
            };
            view
        }
        view = check(view, point(950.0));

        host.simulation_tick += 2;
        host.bosses.boss_pos[1] = point(1400.0);
        publish(&host, &mut view);
        view = check(view, point(1400.0));
        host.simulation_tick += 2;
        host.bosses.boss_health[1].current = 0.0;
        host.bosses.boss_pos[1] = point(1410.0);
        publish(&host, &mut view);
        view = check(view, point(1410.0));
        host.simulation_tick += 2;
        host.bosses.boss_health[1].current = 500.0;
        host.bosses.boss_pos[1] = point(1420.0);
        publish(&host, &mut view);
        view = check(view, point(1420.0));

        // Phylactery revival can occur entirely between successive live snapshots.
        host.simulation_tick += 2;
        host.bosses.boss_health[1].current = host.bosses.boss_health[1].max;
        host.bosses.boss_invulnerable_timer[1] = 2.95;
        host.bosses.boss_pos[1] = point(1430.0);
        publish(&host, &mut view);
        check(view, point(1430.0));
    }
}
