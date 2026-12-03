//! Guest-owned render state and interpolation between accepted host samples.
use std::collections::HashMap;
use std::hash::Hash;
use std::time::Instant;

use macroquad::prelude::Vec2;

use super::snapshot::WorldSnapshot;
use crate::core::{
    MAP_HEIGHT, MAP_WIDTH,
    spatial_grid::SpatialGrid,
    time::{FIXED_SIM_DT, MatchRules},
};
use crate::ecs::world::{
    AcidPoolEntity, BlackHoleEntity, BossPlayerState, BossRoster, DirectorState, MatchView,
    MobEntity, PlayerId, PresentationState, ProjectileEntity, RenderFrame, SoulGemEntity,
    StructureEntity,
};

pub(crate) struct ClientProjection {
    pub bosses: BossRoster,
    pub directors: Vec<DirectorState>,
    pub mobs: Vec<MobEntity>,
    pub projectiles: Vec<ProjectileEntity>,
    pub gems: Vec<SoulGemEntity>,
    structures: Vec<StructureEntity>,
    acid_pools: Vec<AcidPoolEntity>,
    black_holes: Vec<BlackHoleEntity>,
    pub spatial_grid: SpatialGrid,
    soul_link_tension: f32,
    pub effects: PresentationState,
    pub simulation_tick: u32,
    pub match_rules: MatchRules,
    pub is_network_paused: bool,
    pub pause_initiator: Option<String>,
    received: Option<Instant>,
    interval: f32,
    boss_tracks: Tracks<PlayerId>,
    mob_tracks: Tracks<usize>,
    projectile_tracks: Tracks<usize>,
}

impl Default for ClientProjection {
    fn default() -> Self {
        // BossRoster requires a focus. The window waits for a baseline before drawing it.
        let focus = BossPlayerState::new(1, Vec2::new(MAP_WIDTH, MAP_HEIGHT) * 0.5, "", 0);
        Self {
            bosses: BossRoster::from_players(vec![focus]).unwrap(),
            directors: vec![],
            mobs: vec![],
            projectiles: vec![],
            gems: vec![],
            structures: vec![],
            acid_pools: vec![],
            black_holes: vec![],
            spatial_grid: SpatialGrid::new(MAP_WIDTH, MAP_HEIGHT),
            soul_link_tension: 0.0,
            effects: Default::default(),
            simulation_tick: 0,
            match_rules: MatchRules::default(),
            is_network_paused: false,
            pause_initiator: None,
            received: None,
            interval: 0.0,
            boss_tracks: Default::default(),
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
        let same_focus = self.ready() && self.bosses[0].id == local_id;
        let continuous = same_focus && matches!(ticks, Some(0..=4));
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
        self.boss_tracks.replace(
            roster.iter().map(|boss| {
                let keep = continuous
                    && self.bosses.index_of(boss.id).is_some_and(|i| {
                        let old = &self.bosses[i];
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
            roster[0].waypoints = std::mem::take(&mut self.bosses[0].waypoints);
        }
        roster[0].human_controlled = true;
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
        self.mobs
            .extend(snapshot.mobs.into_iter().map(MobEntity::from));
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
        self.effects.replace_replicated_arcs(
            snapshot
                .lightning_arcs
                .into_iter()
                .map(|(a, b, t)| (a.into(), b.into(), t)),
        );
        self.soul_link_tension = snapshot.soul_link_tension;
        self.mob_tracks.replace(
            self.mobs.iter().map(|m| (m.id, m.pos, continuous)),
            160.0,
            same_tick,
        );
        self.projectile_tracks.replace(
            self.projectiles.iter().map(|p| (p.id, p.pos, continuous)),
            260.0,
            same_tick,
        );
        self.sample(now, true);
        true
    }

    pub fn advance(&mut self, now: Instant) {
        self.sample(now, false);
    }

    fn sample(&mut self, now: Instant, roster_changed: bool) {
        let Some(received) = self.received else {
            return;
        };
        let alpha = if self.interval > 0.0 {
            (now.saturating_duration_since(received).as_secs_f32() / self.interval).min(1.0)
        } else {
            1.0
        };
        for (boss, (_, track)) in self.bosses.iter_mut().zip(&self.boss_tracks.current) {
            boss.boss_pos = track.sample(alpha);
        }
        let mut rebuild = roster_changed;
        for (mob, (_, track)) in self.mobs.iter_mut().zip(&self.mob_tracks.current) {
            let pos = track.sample(alpha);
            rebuild |= mob.pos != pos;
            mob.pos = pos;
        }
        for (projectile, (_, track)) in self
            .projectiles
            .iter_mut()
            .zip(&self.projectile_tracks.current)
        {
            projectile.pos = track.sample(alpha);
        }
        if rebuild {
            self.spatial_grid.rebuild_from_slice(&self.mobs, |m| m.pos);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ecs::world::World, network::snapshot_v1 as wire, play_scene::PlayScene};
    use std::time::Duration;

    fn point(x: f32) -> Vec2 {
        Vec2::new(x, 512.0)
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
        let mut sample = WorldSnapshot::from_frame(&host.replication_frame(), 1);
        sample.projectiles = vec![shot(1, 600.0), shot(2, 800.0)];
        let mut view = ClientProjection::default();
        let t0 = Instant::now();
        assert!(view.accept(sample.clone(), 1, t0));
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
            (view.mobs[0].pos, view.mobs[1].pos),
            (point(1600.0), point(550.0))
        );
        assert_eq!(
            (view.projectiles[0].pos, view.projectiles[1].pos),
            (point(1200.0), point(650.0))
        );
        assert!(view.spatial_grid.covers_slice(&view.mobs, |m| m.pos));

        // Unchanged endpoints keep their original clock. Corrections at the same tick snap.
        sample.mobs.reverse();
        sample.projectiles[0].pos = point(1210.0).into();
        assert!(view.accept(sample.clone(), 1, halfway));
        assert_eq!(view.mobs[0].pos, point(550.0));
        assert_eq!(view.projectiles[0].pos, point(1210.0));
        assert_eq!(view.projectiles[1].pos, point(650.0));

        let absent = sample.mobs.remove(0);
        let t2 = t1 + Duration::from_millis(100);
        sample.simulation_tick += 2;
        view.accept(sample.clone(), 1, t2);
        assert_eq!(view.mobs.len(), 1);
        sample.simulation_tick += 2;
        sample.mobs.push(wire::Mob {
            pos: point(620.0).into(),
            ..absent
        });
        view.accept(sample, 1, t2 + Duration::from_millis(100));
        assert_eq!(view.mobs[1].pos, point(620.0));
        assert!(view.spatial_grid.covers_slice(&view.mobs, |m| m.pos));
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
        host.bosses[1].boss_pos = point(1000.0);
        let t1 = publish(&host, &mut view);
        view.advance(t1 + Duration::from_millis(50));
        fn check(view: ClientProjection, expected: Vec2) -> ClientProjection {
            let scene = PlayScene::Guest(view);
            let free = point(2000.0);
            let viewport = Vec2::new(800.0, 600.0);
            assert_eq!(scene.render_frame().state.bosses[0].boss_pos, expected);
            assert_eq!(scene.camera(free, 1.0, viewport, true).target, expected);
            assert_eq!(scene.camera(free, 1.0, viewport, false).target, free);
            let PlayScene::Guest(view) = scene else {
                unreachable!()
            };
            view
        }
        view = check(view, point(950.0));

        host.simulation_tick += 2;
        host.bosses[1].boss_pos = point(1400.0);
        publish(&host, &mut view);
        view = check(view, point(1400.0));
        host.simulation_tick += 2;
        host.bosses[1].boss_health.current = 0.0;
        host.bosses[1].boss_pos = point(1410.0);
        publish(&host, &mut view);
        view = check(view, point(1410.0));
        host.simulation_tick += 2;
        host.bosses[1].boss_health.current = 500.0;
        host.bosses[1].boss_pos = point(1420.0);
        publish(&host, &mut view);
        view = check(view, point(1420.0));

        // Phylactery revival can occur entirely between successive live snapshots.
        host.simulation_tick += 2;
        host.bosses[1].boss_health.current = host.bosses[1].boss_health.max;
        host.bosses[1].boss_invulnerable_timer = 2.95;
        host.bosses[1].boss_pos = point(1430.0);
        publish(&host, &mut view);
        check(view, point(1430.0));
    }
}
