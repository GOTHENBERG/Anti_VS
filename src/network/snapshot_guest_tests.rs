use super::snapshot::*;
use super::client_projection::ClientProjection;
use crate::ecs::world::{MobEntity, PlayerId, World};
use macroquad::prelude::Vec2;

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

    let mut client_world = ClientProjection::default();
    assert!(!client_world.is_network_paused);
    client_world.accept(decoded, 1, std::time::Instant::now());
    assert!(client_world.is_network_paused);
    assert_eq!(client_world.pause_initiator.as_deref(), Some("Босс (Игрок)"));
}

#[test]
fn guest_projection_rebuilds_spatial_grid() {
    let mut host_world = World::new();
    host_world.match_rules = crate::core::time::MatchRules::with_cap_seconds(30.026);
    let mob_pos = Vec2::new(1200.0, 900.0);
    host_world.mobs.push(MobEntity::new_test(501, mob_pos, 1));
    host_world.rebuild_spatial_grid();

    let snapshot = WorldSnapshot::from_frame(&host_world.replication_frame(), 7);
    assert_eq!(snapshot.match_duration_secs, 30.05);
    let mut client_world = ClientProjection::default();
    client_world.accept(snapshot, 1, std::time::Instant::now());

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
    assert!(snapshot.is_valid());
    assert_eq!(snapshot.bosses.iter().map(|boss| boss.id).collect::<Vec<_>>(), [1, 4, 2]);

    let mut view = ClientProjection::default();
    let waypoint = Vec2::new(420.0, 830.0);
    view.accept(snapshot.clone(), 4, std::time::Instant::now());
    view.bosses[0].waypoints.push_back(waypoint);
    view.bosses[0].human_controlled = true;
    view.accept(snapshot.clone(), 4, std::time::Instant::now());
    assert_eq!(view.bosses.iter().map(|boss| boss.id).collect::<Vec<_>>(), [4, 2, 1]);
    assert!(view.bosses[0].human_controlled);
    assert_eq!(view.bosses[0].waypoints.front().copied(), Some(waypoint));
    assert_eq!(view.bosses[0].boss_health.current, 314.0);
    assert_eq!(view.bosses[0].boss_inventory.current_xp, 27.0);
    assert_eq!(view.bosses[0].revive_progress, 1.25);

    let mut malformed = snapshot;
    malformed.simulation_tick = 200;
    malformed.bosses[0].id = 4;
    assert!(!malformed.is_valid());
    view.accept(malformed, 4, std::time::Instant::now());
    assert_eq!(view.simulation_tick, 40, "reject a malformed roster atomically");
    assert_eq!(view.bosses[0].waypoints.front().copied(), Some(waypoint));
}

#[test]
fn guest_focus_keeps_host_soul_link_edges_with_a_downed_boss() {
    use crate::ecs::systems::coop::SoulLinkRing;

    fn edges(bosses: &crate::ecs::world::BossRoster) -> Vec<(PlayerId, PlayerId)> {
        let ring = SoulLinkRing::from_bosses(bosses);
        ring.edges().map(|(a, b)| (bosses[a].id, bosses[b].id)).collect()
    }

    let mut host = World::new();
    for id in [7, 4, 8, 3] {
        assert!(host.add_coop_boss(id, Vec2::ZERO, "ally", 0));
    }
    host.bosses[0].boss_health.current = 0.0;
    let snapshot = WorldSnapshot::from_frame(&host.replication_frame(), 9);
    let mut guest = ClientProjection::default();
    guest.accept(snapshot, 4, std::time::Instant::now());
    assert_eq!(guest.bosses[0].id, 4);
    assert_eq!(edges(&host.bosses), [(7, 4), (4, 8), (8, 3), (3, 7)]);
    assert_eq!(edges(&guest.bosses), edges(&host.bosses));
}

#[test]
fn snapshot_carries_replicated_arcs_and_excludes_local_events() {
    use anti_vs_sim::presentation::{AudioEvent, PresentationEvent, PresentationSink, Tint};
    use crate::window_presentation::PresentationState;
    use macroquad::prelude::WHITE;

    let mut host = World::new();
    host.replace_replicated_arcs([(Vec2::X, Vec2::Y, 0.2)]);
    let baseline = WorldSnapshot::from_frame(&host.replication_frame(), 10);

    let mut presentation = PresentationState::interactive();
    presentation.emit(PresentationEvent::Audio(AudioEvent::BossDash));
    presentation.add_floating_text(Vec2::ZERO, "local".into(), WHITE, 1.0);
    presentation.emit(PresentationEvent::Burst { pos: Vec2::ZERO, count: 2, tint: Tint::White, speed: 40.0 });
    let frame = presentation.authority_frame(&host);
    assert_eq!(frame.effects.lightning_arcs, [(Vec2::X, Vec2::Y, 0.2)]);
    assert_eq!(frame.effects.floating_texts.len(), 1);
    assert_eq!(frame.effects.particles.len(), 2);

    let outgoing = WorldSnapshot::from_frame(&host.replication_frame(), 10);
    assert_eq!(serde_json::to_value(&outgoing).unwrap(), serde_json::to_value(&baseline).unwrap());
    let mut guest = ClientProjection::default();
    guest.accept(outgoing, 1, std::time::Instant::now());
    assert_eq!(guest.render_frame().effects.lightning_arcs, [(Vec2::X, Vec2::Y, 0.2)]);
    assert!(guest.render_frame().effects.particles.is_empty());
    assert_eq!(presentation.drain_audio_events().collect::<Vec<_>>(), [AudioEvent::BossDash]);
    assert!(presentation.pending_audio_events().is_empty());
}

