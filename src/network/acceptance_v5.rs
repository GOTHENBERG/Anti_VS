use super::*;
use crate::ecs::components::combat::{DamageType, Faction};
use crate::ecs::world::{MobEntity, ProjectileEntity};
use macroquad::prelude::Vec2;
use std::io::{BufRead, BufReader};
use std::process::{Child, Stdio};
use std::sync::mpsc;
use std::thread;

fn publish_to_guest(
    host: &mut UdpDriver,
    guest: &mut UdpDriver,
    view: &mut ClientProjection,
    world: &World,
    now: Instant,
) -> GuestUpdate {
    let SessionMode::Host(server) = &mut host.mode else {
        unreachable!()
    };
    let SessionMode::Client(client) = &mut guest.mode else {
        unreachable!()
    };
    server.publish(&world.replication_frame(), now);
    client.poll(now);
    guest.present_guest(view, now)
}

#[test]
fn lan_v5_two_finished_matches_isolate_actions_and_projection() {
    let (mut host, mut guest, slot, mut world) = tests::pair(UdpDriver::reserve_primary_boss);
    let mut view = ClientProjection::default();
    let SessionMode::Client(client) = &guest.mode else {
        unreachable!()
    };
    let first = client.credentials.unwrap();
    let old_host = client.host;
    let guest_address = match &client.link {
        Link::Udp(socket) => {
            SocketAddr::from(([127, 0, 0, 1], socket.local_addr().unwrap().port()))
        }
        #[cfg(feature = "iroh-net")]
        Link::Iroh(_) => unreachable!(),
    };

    world.simulation_tick = world.match_rules.cap_ticks();
    world
        .mobs
        .push(MobEntity::new_test(77, Vec2::splat(1000.0), 1));
    let now = Instant::now() + SNAPSHOT_INTERVAL;
    assert_ne!(
        publish_to_guest(&mut host, &mut guest, &mut view, &world, now),
        GuestUpdate::Unchanged
    );
    assert_eq!(
        guest.authoritative_match_outcome(),
        Some(MatchOutcome::BossTeamWon)
    );
    assert_eq!(view.mobs.row(0).pos, Vec2::splat(1000.0));

    host.begin_match();
    let mut second_world = World::seeded(10502, true);
    for command in host.rejoin_commands() {
        crate::execute_command(&mut second_world, command);
    }
    let new_position = Vec2::splat(1030.0);
    second_world
        .mobs
        .push(MobEntity::new_test(77, new_position, 1));
    let now = now + SNAPSHOT_INTERVAL;
    assert_eq!(
        publish_to_guest(&mut host, &mut guest, &mut view, &second_world, now),
        GuestUpdate::Baseline
    );
    assert_eq!(guest.assigned_player_id(), Some(slot));
    assert_eq!(guest.authoritative_match_outcome(), None);
    assert_eq!(view.simulation_tick, 0);
    assert_eq!((view.mobs.row(0).id, view.mobs.row(0).pos), (77, new_position));
    assert_eq!(view.window_ms(), 0);

    let SessionMode::Client(client) = &mut guest.mode else {
        unreachable!()
    };
    let second = client.credentials.unwrap();
    assert_eq!(first.room, second.room);
    assert_eq!(first.resume, second.resume);
    assert_eq!(first.generation, second.generation);
    assert_eq!(second.epoch, first.epoch + 1);

    // Deliver traffic from the previous match after the new baseline.
    let SessionMode::Host(server) = &mut host.mode else {
        unreachable!()
    };
    let old_sequence = 700;
    let snapshot = WorldSnapshot::from_frame(&world.replication_frame(), old_sequence);
    let mut encoder = SnapshotEncoder::default();
    let body = encoder.encode(&snapshot).unwrap();
    assert!(body.len() <= SNAPSHOT_CHUNK_PAYLOAD);
    let mut datagram = Vec::with_capacity(HEADER_LEN + body.len());
    datagram.extend_from_slice(&SNAPSHOT_MAGIC);
    datagram.extend_from_slice(&first.room);
    datagram.extend_from_slice(&first.epoch.to_be_bytes());
    datagram.extend_from_slice(&old_sequence.to_be_bytes());
    datagram.extend_from_slice(&first.generation.to_be_bytes());
    datagram.extend_from_slice(&0u16.to_be_bytes());
    datagram.extend_from_slice(&1u16.to_be_bytes());
    datagram.extend_from_slice(body);
    server.link.send(Address::Udp(guest_address), &datagram);
    send_control(
        &server.link,
        Address::Udp(guest_address),
        ControlPacket::MatchFinished {
            room: first.room,
            epoch: first.epoch,
            outcome: MatchOutcome::BossTeamWon,
        },
    );
    send_control(
        &client.link,
        old_host,
        ControlPacket::Action {
            credentials: first,
            id: 1,
            action: PlayerAction::Pause { paused: true },
        },
    );
    let now = now + SNAPSHOT_INTERVAL;
    client.poll(now);
    assert!(client.latest_snapshot.is_none());
    let commands = server.poll(now);
    assert!(
        !commands
            .iter()
            .any(|command| matches!(command, Command::RemoteAction { .. }))
    );
    for command in commands {
        crate::execute_command(&mut second_world, command);
    }
    assert!(second_world.boss_by_id(slot).unwrap().human_controlled);
    assert_eq!(guest.authoritative_match_outcome(), None);

    for boss in second_world.bosses.iter_mut() {
        boss.boss_health.current = 0.0;
    }
    second_world.simulation_tick = 2;
    assert_eq!(
        publish_to_guest(&mut host, &mut guest, &mut view, &second_world, now),
        GuestUpdate::Snapshot
    );
    assert_eq!(
        guest.authoritative_match_outcome(),
        Some(MatchOutcome::DirectorWon)
    );
    assert_eq!(view.simulation_tick, 2);
}

const HOST_WORKER: &str = "network::session::acceptance_v5::lan_v5_host_process_worker";
const WORKER_BIND: &str = "ANTI_VS_TEST_V5_BIND";
const WORKER_TICK: &str = "ANTI_VS_TEST_V5_TICK";

struct HostProcess(Child);

impl HostProcess {
    fn start(bind: &str, tick: u32) -> (Self, SocketAddr) {
        let mut host = Self(
            std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", HOST_WORKER, "--ignored", "--nocapture"])
                .env(WORKER_BIND, bind)
                .env(WORKER_TICK, tick.to_string())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let stderr = BufReader::new(host.0.stderr.take().unwrap());
        let (send, receive) = mpsc::channel();
        thread::spawn(move || {
            for line in stderr.lines().map_while(Result::ok) {
                if let Some(address) = line.strip_prefix("v5 listening on ") {
                    let _ = send.send(address.parse::<SocketAddr>().unwrap());
                } else {
                    eprintln!("{line}");
                }
            }
        });
        let address = receive
            .recv_timeout(Duration::from_secs(5))
            .expect("host startup");
        (host, address)
    }

    fn stop(&mut self) {
        self.0.kill().unwrap();
        assert!(!self.0.wait().unwrap().success());
    }
}

impl Drop for HostProcess {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

#[test]
#[ignore = "worker spawned by lan_v5_guest_recovers_after_host_process_restart"]
fn lan_v5_host_process_worker() {
    let Ok(bind) = std::env::var(WORKER_BIND) else {
        return;
    };
    let tick = std::env::var(WORKER_TICK).unwrap().parse::<u32>().unwrap();
    let mut host = UdpDriver::host(&bind).unwrap();
    let mut world = World::seeded(u64::from(tick), true);
    world.simulation_tick = tick;
    world.mobs.push(MobEntity::new_test(
        77,
        Vec2::splat(1000.0 + tick as f32),
        1,
    ));
    eprintln!("v5 listening on {}", host.host_local_addr().unwrap());
    let mut paused = false;
    let mut batch = Vec::new();
    loop {
        crate::apply_pending_frame_commands(&mut world, &mut host, &mut paused, &mut batch);
        host.publish_snapshot(&world.replication_frame());
        thread::sleep(Duration::from_millis(5));
    }
}

fn wait_for_guest(
    guest: &mut UdpDriver,
    view: &mut ClientProjection,
    time_offset: Duration,
    condition: impl Fn(&ClientState, &ClientProjection) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        let now = Instant::now() + time_offset;
        guest.service_network(now);
        guest.present_guest(view, now);
        let SessionMode::Client(client) = &guest.mode else {
            unreachable!()
        };
        if condition(client, view) {
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
    panic!("guest condition timed out: {}", guest.network_label());
}

#[test]
fn lan_v5_guest_recovers_after_host_process_restart() {
    let (mut old_host, address) = HostProcess::start("127.0.0.1:0", 40);
    let mut guest = UdpDriver::client(address, "Guest".into(), 0).unwrap();
    let mut view = ClientProjection::default();
    wait_for_guest(&mut guest, &mut view, Duration::ZERO, |client, view| {
        view.ready() && view.simulation_tick == 40 && client.confirmed_at.is_some()
    });
    assert_eq!(view.mobs.row(0).pos, Vec2::splat(1040.0));
    let SessionMode::Client(client) = &mut guest.mode else {
        unreachable!()
    };
    let old = client.credentials.unwrap();
    old_host.stop();
    client.enqueue_action(PlayerAction::Pause { paused: false });

    let time_offset = CLIENT_TIMEOUT + SNAPSHOT_STALE;
    let now = Instant::now() + time_offset;
    guest.service_network(now);
    assert!(guest.network_label().contains("Связь с хостом потеряна"));
    assert_eq!(guest.present_guest(&mut view, now), GuestUpdate::Unchanged);
    assert_eq!(view.simulation_tick, 40);

    let (_new_host, rebound) = HostProcess::start(&address.to_string(), 2);
    assert_eq!(rebound, address);
    wait_for_guest(&mut guest, &mut view, time_offset, |client, view| {
        client.credentials.is_some_and(|c| c.room != old.room) && view.simulation_tick == 2
    });
    let SessionMode::Client(client) = &mut guest.mode else {
        unreachable!()
    };
    assert_ne!(client.credentials.unwrap().resume, old.resume);
    assert_eq!(client.retired_room, Some(old.room));
    assert_eq!(client.player_id, Some(PRIMARY_BOSS_ID));
    assert_eq!(view.window_ms(), 0);
    assert_eq!(
        (view.mobs.row(0).id, view.mobs.row(0).pos),
        (77, Vec2::splat(1002.0))
    );
    assert_eq!(client.next_action, 1);
    assert!(client.actions.is_empty());
    client.enqueue_action(PlayerAction::Pause { paused: true });
    wait_for_guest(&mut guest, &mut view, time_offset, |client, view| {
        client.actions.is_empty() && view.is_network_paused
    });
}

fn projectile(id: usize, pos: Vec2, vel: Vec2, faction: Faction) -> ProjectileEntity {
    ProjectileEntity {
        id,
        pos,
        prev_pos: pos,
        vel,
        damage: 1.0,
        damage_type: DamageType::Physical,
        armor_penetration: 0.0,
        lifetime: 1.0,
        radius: 3.0,
        pierce: 1,
        faction,
        owner_boss_id: None,
        homing_strength: 0.0,
        source_weapon: None,
    }
}

#[test]
fn lan_v5_projectile_budget_keeps_earliest_threats() {
    let (mut host, mut guest, slot, mut world) = tests::pair(|_| {});
    let origin = world.boss_by_id(slot).unwrap().boss_pos;
    let mut view = ClientProjection::default();
    let mut now = Instant::now();
    for (detail, cap) in [
        (SnapshotDetail::Full, 320),
        (SnapshotDetail::Reduced, 200),
        (SnapshotDetail::Low, 128),
    ] {
        let SessionMode::Host(server) = &mut host.mode else {
            unreachable!()
        };
        server.peers[0].detail = detail;
        const FIRST_URGENT: usize = 100;
        let farther = origin + Vec2::X * 100.0;
        world.projectiles = vec![
            projectile(1, origin, Vec2::ZERO, Faction::Boss),
            projectile(
                2,
                origin + Vec2::X * 55.0,
                Vec2::X * 3000.0,
                Faction::Director,
            ),
            projectile(
                3,
                origin + Vec2::X * 60.0,
                -Vec2::X * 400.0,
                Faction::Director,
            ),
        ].into_iter().collect();
        world.projectiles.extend(
            (FIRST_URGENT..FIRST_URGENT + cap)
                .map(|id| projectile(id, farther, -Vec2::X * 3000.0, Faction::Director)),
        );
        world.simulation_tick += 2;
        now += SNAPSHOT_INTERVAL;
        assert_ne!(
            publish_to_guest(&mut host, &mut guest, &mut view, &world, now),
            GuestUpdate::Unchanged
        );
        assert_eq!(view.projectiles.len(), cap);
        assert!(
            view.projectiles.iter().all(|p| p.id >= FIRST_URGENT),
            "{detail:?}: closer but less urgent shots hid an imminent hit"
        );
    }
}

#[test]
fn lan_v5_projectile_at_budget_boundary_returns_at_current_position() {
    let (mut host, mut guest, slot, mut world) = tests::pair(|_| {});
    let mut view = ClientProjection::default();
    let origin = world.boss_by_id(slot).unwrap().boss_pos;
    let mut now = Instant::now();
    const CAP: usize = 128;
    const INCUMBENT: usize = 1000;
    const CHALLENGER: usize = 1001;
    let SessionMode::Host(server) = &mut host.mode else {
        unreachable!()
    };
    server.peers[0].detail = SnapshotDetail::Low;
    world.projectiles = (1..CAP)
        .map(|id| projectile(id, origin, Vec2::ZERO, Faction::Boss))
        .collect();
    world.projectiles.extend([
        projectile(
            INCUMBENT,
            origin + Vec2::X * 100.0,
            Vec2::ZERO,
            Faction::Boss,
        ),
        projectile(
            CHALLENGER,
            origin + Vec2::X * 102.0,
            Vec2::ZERO,
            Faction::Boss,
        ),
    ]);

    // Both objects remain in the authoritative world as they trade distance ranks.
    for (distance, visible) in [
        (102.0, INCUMBENT),
        (98.0, INCUMBENT),
        (75.0, CHALLENGER),
        (130.0, INCUMBENT),
    ] {
        world.projectiles.pos[CAP] = origin + Vec2::X * distance;
        if distance == 130.0 {
            world.projectiles.pos[CAP - 1] = origin + Vec2::X * 80.0;
        }
        world.simulation_tick += 2;
        now += SNAPSHOT_INTERVAL;
        assert_ne!(
            publish_to_guest(&mut host, &mut guest, &mut view, &world, now),
            GuestUpdate::Unchanged
        );
        assert_eq!(world.projectiles.len(), CAP + 1);
        assert_eq!(view.projectiles.len(), CAP);
        let mut boundary = view.projectiles.iter().filter(|p| p.id >= INCUMBENT);
        let shown = boundary.next().unwrap();
        assert_eq!(shown.id, visible, "challenger distance {distance}");
        assert!(boundary.next().is_none());
        assert_eq!(
            shown.pos,
            world
                .projectiles
                .iter()
                .find(|p| p.id == visible)
                .unwrap()
                .pos
        );
    }
}

#[test]
fn lan_v5_lost_interest_change_resumes_from_current_positions() {
    let (mut host, mut guest, slot, mut world) = tests::pair(|_| {});
    let mut view = ClientProjection::default();
    let origin = world.boss_by_id(slot).unwrap().boss_pos;
    let mut now = Instant::now() + SNAPSHOT_INTERVAL;
    let tracked_id = 500;
    let start = origin + Vec2::X * 100.0;
    world.projectiles = (1..=128)
        .map(|id| projectile(id, origin, Vec2::ZERO, Faction::Boss))
        .collect();
    world.mobs = (1..=400)
        .map(|id| MobEntity::new_test(id, origin, 1))
        .collect();
    world
        .projectiles
        .push(projectile(tracked_id, start, Vec2::ZERO, Faction::Boss));
    world.mobs.push(MobEntity::new_test(tracked_id, start, 1));
    world.projectiles.pos[0] = origin + Vec2::X * 200.0;
    world.mobs.positions_mut()[0] = world.projectiles.pos[0];
    let SessionMode::Host(server) = &mut host.mode else {
        unreachable!()
    };
    server.peers[0].detail = SnapshotDetail::Low;
    world.simulation_tick = 2;
    publish_to_guest(&mut host, &mut guest, &mut view, &world, now);
    let positions = |view: &ClientProjection| {
        (
            view.projectiles
                .iter()
                .find(|p| p.id == tracked_id)
                .unwrap()
                .pos,
            view.mobs.iter().find(|m| m.id == tracked_id).unwrap().pos,
        )
    };
    assert_eq!(positions(&view), (start, start));

    // Drop the complete update in which both IDs are outside this guest's budget.
    now += SNAPSHOT_INTERVAL;
    world.simulation_tick += 2;
    world.projectiles.pos[0] = origin;
    world.mobs.positions_mut()[0] = origin;
    let SessionMode::Host(server) = &mut host.mode else {
        unreachable!()
    };
    server.publish(&world.replication_frame(), now);
    let sent = server.peers[0].prepared.as_ref().unwrap();
    assert!(sent.projectiles.iter().all(|p| p.id != tracked_id as u64));
    assert!(sent.mobs.iter().all(|m| m.id != tracked_id as u64));
    let SessionMode::Client(client) = &mut guest.mode else {
        unreachable!()
    };
    let mut buffer = [0; MAX_DATAGRAM + 1];
    let mut fragments = 0;
    while let Some((len, from)) = client.link.recv(&mut buffer) {
        assert!(from == client.host);
        if buffer[..len].starts_with(&SNAPSHOT_MAGIC) {
            fragments += 1;
        }
    }
    assert!(fragments > 0);

    // Four ticks and a short displacement would otherwise interpolate from the old position.
    let returned = origin + Vec2::X * 60.0;
    world.projectiles.pos[0] = origin + Vec2::X * 200.0;
    world.mobs.positions_mut()[0] = world.projectiles.pos[0];
    *world.projectiles.last_mut().unwrap().pos = returned;
    *world.mobs.positions_mut().last_mut().unwrap() = returned;
    let boss_destination = origin + Vec2::Y * 10.0;
    *world.boss_by_id_mut(slot).unwrap().boss_pos = boss_destination;
    now += SNAPSHOT_INTERVAL;
    world.simulation_tick += 2;
    assert_eq!(
        publish_to_guest(&mut host, &mut guest, &mut view, &world, now),
        GuestUpdate::Snapshot
    );
    assert_eq!(positions(&view), (returned, returned));
    assert_eq!(view.bosses.boss_pos[0], origin);

    let next = returned + Vec2::X * 20.0;
    *world.projectiles.last_mut().unwrap().pos = next;
    *world.mobs.positions_mut().last_mut().unwrap() = next;
    now += SNAPSHOT_INTERVAL;
    world.simulation_tick += 2;
    assert_eq!(
        publish_to_guest(&mut host, &mut guest, &mut view, &world, now),
        GuestUpdate::Snapshot
    );
    assert_eq!(positions(&view), (returned, returned));
    view.advance(now + SNAPSHOT_INTERVAL);
    assert_eq!(positions(&view), (next, next));
    assert_eq!(view.bosses.boss_pos[0], boss_destination);
}
