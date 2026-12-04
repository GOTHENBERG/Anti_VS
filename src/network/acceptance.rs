#[cfg(feature = "audit12")]
#[path = "prediction_audit.rs"]
mod prediction_audit;

use super::*;
use crate::ecs::world::{MobEntity, ProjectileEntity, SoulGemEntity};
use crate::ecs::components::combat::{DamageType, Faction};
use crate::network::driver::NetworkDriver;
use macroquad::prelude::Vec2;

const FRAME_MS: u32 = 10;
const OUTAGE_START: u32 = 5_000;
const OUTAGE_END: u32 = 17_500;
const END_MS: u32 = 24_000;

struct InFlight {
    deliver_at: u32,
    destination: SocketAddr,
    payload: Vec<u8>,
    duplicate: Option<Duplicate>,
}

#[derive(Clone, Copy)]
enum Duplicate {
    Snapshot,
    Action,
    Result,
}

struct BurstLoss {
    rng: fastrand::Rng,
    remaining: u32,
    until_burst: u32,
    consecutive: u32,
    longest: u32,
}

impl BurstLoss {
    fn new(seed: u64) -> Self {
        let mut rng = fastrand::Rng::with_seed(seed);
        let until_burst = rng.u32(8..16);
        Self { rng, remaining: 0, until_burst, consecutive: 0, longest: 0 }
    }

    fn drops_packet(&mut self) -> bool {
        if self.remaining == 0 {
            if self.until_burst > 0 {
                self.until_burst -= 1;
                self.consecutive = 0;
                return false;
            }
            self.remaining = self.rng.u32(3..6);
            self.until_burst = self.rng.u32(24..40);
        }
        self.remaining -= 1;
        self.consecutive += 1;
        self.longest = self.longest.max(self.consecutive);
        true
    }
}

struct Impairments {
    from_host: BurstLoss,
    from_guest: BurstLoss,
    delivered_duplicates: [u32; 3],
}

impl Impairments {
    fn new(seed: u64) -> Self {
        Self {
            from_host: BurstLoss::new(seed),
            from_guest: BurstLoss::new(seed ^ 0x6CD1_A9C8),
            delivered_duplicates: [0; 3],
        }
    }
}

#[cfg(feature = "audit12")]
#[derive(Default)]
struct AuditWire {
    upstream: usize,
    fragments: usize,
    key_bytes: usize,
    key_ack_bytes: usize,
    block_inputs: bool,
    blocked_inputs: usize,
}

struct TestRoute {
    socket: UdpSocket,
    server: SocketAddr,
    guest: SocketAddr,
    incoming: Vec<InFlight>,
    rng: fastrand::Rng,
    parity_rng: fastrand::Rng,
    loss: u32,
    outage: bool,
    sent: u32,
    regular_sent: u32,
    parity_sent: u32,
    lost: u32,
    server_bytes: usize,
    #[cfg(feature = "audit12")]
    wire: AuditWire,
    peak_pending: usize,
    impairments: Option<Impairments>,
}

impl TestRoute {
    fn new(socket: UdpSocket, server: SocketAddr, guest: SocketAddr, loss: u32, seed: u64) -> Self {
        Self { socket, server, guest, incoming: Vec::new(), rng: fastrand::Rng::with_seed(seed),
            parity_rng: fastrand::Rng::with_seed(seed ^ 0x6A9512F3), loss, outage: false,
            sent: 0, regular_sent: 0, parity_sent: 0, lost: 0, server_bytes: 0, #[cfg(feature = "audit12")] wire: Default::default(), peak_pending: 0,
            impairments: None }
    }

    fn deliver(&mut self, elapsed: u32) {
        self.incoming.retain(|packet| {
            if packet.deliver_at <= elapsed {
                if !self.outage {
                    self.socket.send_to(&packet.payload, packet.destination).unwrap();
                    if let Some(duplicate) = packet.duplicate {
                        self.impairments.as_mut().unwrap().delivered_duplicates[duplicate as usize] += 1;
                    }
                }
                false
            } else {
                true
            }
        });
    }

    fn receive(&mut self, elapsed: u32) {
        let mut buffer = [0; MAX_DATAGRAM + 1];
        loop {
            let (len, sender) = match self.socket.recv_from(&mut buffer) {
                Ok(result) => result,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) => panic!("proxy receive: {error}"),
            };
            assert!(len <= MAX_DATAGRAM);
            let from_host = sender == self.server;
            let destination = if from_host {
                self.server_bytes += len;
                self.guest
            } else {
                assert_eq!(sender, self.guest);
                self.server
            };
            let is_snapshot = buffer[..len].starts_with(&SNAPSHOT_MAGIC);
            #[cfg(feature = "audit12")]
            let is_key = buffer[..len].starts_with(&replication_audit::KEY);
            #[cfg(feature = "audit12")]
            let is_snapshot = is_snapshot || is_key;
            #[cfg(feature = "audit12")]
            {
                let bytes = &buffer[..len];
                if from_host {
                    self.wire.fragments += usize::from(is_snapshot);
                    if is_key {
                        self.wire.key_bytes += len;
                    }
                } else {
                    self.wire.upstream += len;
                    if bytes.starts_with(b"{\"KeyAck\"") {
                        self.wire.key_ack_bytes += len;
                    }
                }
            }
            self.sent += 1;
            #[cfg(feature = "audit12")]
            if self.wire.block_inputs && !from_host && matches!(
                serde_json::from_slice::<ControlPacket>(&buffer[..len]), Ok(ControlPacket::Input { .. })
            ) {
                self.wire.blocked_inputs += 1;
                self.lost += 1;
                continue;
            }
            let is_parity = len >= HEADER_LEN && is_snapshot
                && buffer[36..38] >= buffer[38..40];
            // Optional parity has its own random stream and leaves the regular packet schedule intact.
            let (rng, position) = if is_parity {
                self.parity_sent += 1;
                (&mut self.parity_rng, self.parity_sent)
            } else {
                self.regular_sent += 1;
                (&mut self.rng, self.regular_sent)
            };
            let burst_drop = !self.outage && self.impairments.as_mut().is_some_and(|profile| {
                if from_host { &mut profile.from_host } else { &mut profile.from_guest }.drops_packet()
            });
            if self.outage || rng.u32(0..100) < self.loss || burst_drop {
                self.lost += 1;
                continue;
            }
            // A deliberately broad delay distribution permutes a snapshot's fragments.
            let delay = 15 + rng.u32(0..31) + if position % 7 == 0 { 25 } else { 0 };
            if self.impairments.is_some() {
                let duplicate = if is_snapshot {
                    (position % 7 == 0).then_some(Duplicate::Snapshot)
                } else {
                    match serde_json::from_slice::<ControlPacket>(&buffer[..len]) {
                        Ok(ControlPacket::Action { .. }) => Some(Duplicate::Action),
                        Ok(ControlPacket::Result { .. }) => Some(Duplicate::Result),
                        _ => None,
                    }
                };
                if let Some(kind) = duplicate {
                    self.incoming.push(InFlight {
                        deliver_at: elapsed + delay + 20,
                        destination,
                        payload: buffer[..len].to_vec(),
                        duplicate: Some(kind),
                    });
                }
            }
            self.incoming.push(InFlight {
                deliver_at: elapsed + delay,
                destination,
                payload: buffer[..len].to_vec(),
                duplicate: None,
            });
        }
        self.peak_pending = self.peak_pending.max(self.incoming.len());
    }
}

struct Guest {
    driver: UdpDriver,
    route: TestRoute,
    view: crate::network::client_projection::ClientProjection,
    last_sequence: Option<u32>,
    last_tick: Option<u32>,
    snapshots: usize,
    min_visible: usize,
    peak_partial: usize,
    ages: Vec<u32>,
    stream_ages: Vec<u32>,
}

fn scenario_world(impairment_seed: Option<u64>) -> World {
    let mut world = World::new();
    world.is_headless = true;
    let center = world.bosses[0].boss_pos;
    // Spread varying fractional coordinates, live statuses and health values across a wide horde.
    let mut rng = fastrand::Rng::with_seed(impairment_seed.unwrap_or(0x5581));
    let mob_count = if impairment_seed.is_some() { 600 } else { 20_000 };
    for i in 0..mob_count {
        let x = (rng.f32() - 0.5) * 7500.0;
        let y = (rng.f32() - 0.5) * 5200.0;
        let mut mob = MobEntity::new_test(100 + i, center + Vec2::new(x, y), (1 + i % 18) as u8);
        mob.health.current *= rng.f32() * 0.8 + 0.2;
        mob.vel = Vec2::new(rng.f32() * 45.0, rng.f32() * 38.0);
        world.mobs.push(mob);
    }
    for i in 0..350 {
        let pos = center + Vec2::new(rng.f32() * 2200.0 - 1100.0, rng.f32() * 1800.0 - 900.0);
        world.gems.push(SoulGemEntity { id: 30_000 + i, pos, xp_value: 1.0 + i as f32, is_magnet: false });
    }
    for i in 0..320 {
        let pos = center + Vec2::new(rng.f32() * 1900.0 - 950.0, rng.f32() * 1500.0 - 750.0);
        world.projectiles.push(ProjectileEntity {
            id: 35_000 + i, pos, prev_pos: pos, vel: Vec2::new(rng.f32() * 250.0, rng.f32() * 250.0),
            damage: 30.0, damage_type: DamageType::Physical, armor_penetration: 0.0,
            lifetime: 30.0, radius: 3.0, pierce: 1, faction: Faction::Boss,
            owner_boss_id: Some(1), homing_strength: 0.0, source_weapon: None,
        });
    }
    world.rebuild_spatial_grid();
    world
}

fn percentile(values: &mut [u32], quantile: f32) -> u32 {
    if values.is_empty() { return 0; }
    values.sort_unstable();
    values[((values.len() - 1) as f32 * quantile).round() as usize]
}

fn benchmark_scenario(guest_count: usize, loss: u32, adaptive: bool, parity: bool, impairment_seed: Option<u64>) {
    let wall = Instant::now();
    let base = wall + Duration::from_secs(2);
    let mut world = scenario_world(impairment_seed);
    let mut host = UdpDriver::host("127.0.0.1:0").unwrap();
    let SessionMode::Host(server) = &mut host.mode else { unreachable!() };
    server.adaptive_detail = adaptive;
    server.snapshot_parity = parity;
    let host_addr = host.host_local_addr().unwrap();
    let mut guests: Vec<Guest> = (0..guest_count).map(|i| {
        let proxy = UdpSocket::bind("127.0.0.1:0").unwrap();
        proxy.set_nonblocking(true).unwrap();
        let mut driver = UdpDriver::client(proxy.local_addr().unwrap(), format!("Guest{}", i + 1), 0).unwrap();
        let SessionMode::Client(client) = &mut driver.mode else { unreachable!() };
        let socket = match &client.link {
            Link::Udp(socket) => socket,
            #[cfg(feature = "iroh-net")]
            Link::Iroh(_) => panic!("LAN connection must use UDP"),
        };
        let local_addr = SocketAddr::from(([127, 0, 0, 1], socket.local_addr().unwrap().port()));
        let seed = impairment_seed.unwrap_or(0xAB25_0A01) + i as u64 + 257 * u64::from(loss);
        let mut route = TestRoute::new(proxy, host_addr, local_addr, loss, seed);
        route.impairments = impairment_seed.map(|_| Impairments::new(seed));
        Guest { driver, route, view: Default::default(), last_sequence: None, last_tick: None,
            snapshots: 0, min_visible: usize::MAX, peak_partial: 0, ages: Vec::new(), stream_ages: Vec::new() }
    }).collect();
    #[cfg(feature = "audit12")]
    let mut deliveries = vec![Vec::new(); guest_count];
    let mut start_actions = HashMap::<(u8, u64), u32>::new();
    let mut awaiting_results = HashMap::<(u8, u64), u32>::new();
    let mut durations = Vec::new();
    let mut confirmations = Vec::new();
    let mut applied_first = HashMap::<u8, u32>::new();
    let mut initial_bases = HashMap::<u8, u32>::new();
    let mut initial_ready = HashMap::<u8, u32>::new();
    let mut disconnected = false;
    let mut recovery_ms = None;
    let mut ready_ms = None;
    let mut before_slot = None;
    let mut last_before_outage = None;
    let mut benchmark_failures = Vec::new();

    for elapsed in (0..=END_MS).step_by(FRAME_MS as usize) {
        let now = base + Duration::from_millis(u64::from(elapsed));
        let tick = elapsed / 50;
        world.simulation_tick = tick;
        world.game_time = tick as f32 * crate::core::time::FIXED_SIM_DT;

        let interrupted_index = guest_count - 1;
        for (index, guest) in guests.iter_mut().enumerate() {
            guest.route.outage = index == interrupted_index && (OUTAGE_START..OUTAGE_END).contains(&elapsed);
            if elapsed == OUTAGE_START && index == interrupted_index {
                before_slot = guest.driver.assigned_player_id();
                last_before_outage = guest.last_tick;
            }
            guest.route.deliver(elapsed);
        }

        let SessionMode::Host(server) = &mut host.mode else { unreachable!() };
        let commands = server.poll(now);
        for command in commands {
            if let Command::JoinBoss { player_id, ready: true, .. } = &command {
                initial_ready.entry(*player_id).or_insert(elapsed);
            }
            match command {
                Command::RemoteAction { player_id, action_id, action } => {
                    let Some(issued) = start_actions.remove(&(player_id, action_id)) else {
                        panic!("action {player_id}/{action_id} delivered twice");
                    };
                    let accepted = crate::apply_remote_action(&mut world, player_id, action_id, action);
                    if accepted {
                        durations.push(elapsed - issued);
                        applied_first.entry(player_id).or_insert(elapsed);
                    } else {
                        benchmark_failures.push((player_id, action_id));
                    }
                    host.finish_remote_action(player_id, action_id, accepted);
                }
                Command::DisconnectBoss { player_id } => {
                    if Some(player_id) == before_slot { disconnected = true; }
                    crate::execute_command(&mut world, Command::DisconnectBoss { player_id });
                }
                Command::JoinBoss { player_id, ready: true, .. } if elapsed >= OUTAGE_END && Some(player_id) == before_slot => {
                    ready_ms.get_or_insert(elapsed - OUTAGE_END);
                    crate::execute_command(&mut world, command);
                }
                command => crate::execute_command(&mut world, command),
            }
        }

        let SessionMode::Host(server) = &mut host.mode else { unreachable!() };
        server.publish(&world.replication_frame(), now);

        for (index, guest) in guests.iter_mut().enumerate() {
            let SessionMode::Client(client) = &mut guest.driver.mode else { unreachable!() };
            if impairment_seed.is_some() && elapsed % 50 == 0 {
                client.pending_input = Some((Input { move_dir: ZERO, aim_dir: ZERO }, now));
            }
            if client.connected(now) && !guest.route.outage && (1_500..22_000).contains(&elapsed)
                && (elapsed + index as u32 * 30) % 700 == 0
            {
                let id = client.player_id.unwrap();
                start_actions.insert((id, client.next_action), elapsed);
                awaiting_results.insert((id, client.next_action), elapsed);
                client.enqueue_action(PlayerAction::Pause { paused: elapsed / 700 % 2 == 0 });
            }
            let in_flight = client.actions.front().map(|action| action.id);
            client.poll(now);
            if let (Some(player_id), Some(action_id)) = (client.player_id, in_flight) {
                if client.actions.front().is_none_or(|action| action.id != action_id) {
                    let issued = awaiting_results.remove(&(player_id, action_id)).expect("unknown confirmed action");
                    confirmations.push(elapsed - issued);
                }
            }
            let has_fresh_connection = client.connected(now);
            let partial = client.pending_snapshots.len();
            #[cfg(feature = "audit12")]
            let partial = partial + client.audit.pending.len();
            guest.peak_partial = guest.peak_partial.max(partial);
            if guest.driver.present_guest(&mut guest.view, now) != GuestUpdate::Unchanged {
                let SessionMode::Client(client) = &guest.driver.mode else { unreachable!() };
                let sequence = client.applied_sequence.expect("projected snapshot");
                let slot = guest.driver.assigned_player_id().unwrap();
                initial_bases.entry(slot).or_insert(elapsed);
                assert!(guest.last_sequence.is_none_or(|previous| newer_sequence(sequence, previous)));
                assert!(guest.last_tick.is_none_or(|previous| guest.view.simulation_tick >= previous));
                guest.last_sequence = Some(sequence);
                #[cfg(feature = "audit12")]
                deliveries[index].push((elapsed,guest.view.simulation_tick,sequence));
                guest.last_tick = Some(guest.view.simulation_tick);
                if elapsed >= 1_500 {
                    guest.snapshots += 1;
                    guest.min_visible = guest.min_visible.min(guest.view.mobs.len());
                    guest.ages.push(elapsed.saturating_sub(guest.view.simulation_tick * 50));
                }
                if index == interrupted_index && elapsed >= OUTAGE_END && recovery_ms.is_none() {
                    assert_eq!(before_slot, Some(slot));
                    assert!(Some(guest.view.simulation_tick) > last_before_outage);
                    recovery_ms = Some(elapsed - OUTAGE_END);
                }
            }
            if elapsed >= 1_500 && !guest.route.outage && has_fresh_connection {
                if let Some(last_tick) = guest.last_tick {
                    guest.stream_ages.push(elapsed.saturating_sub(last_tick * 50));
                }
            }
            guest.route.receive(elapsed);
        }
    }

    assert!(benchmark_failures.is_empty(), "{benchmark_failures:?}");
    assert!(start_actions.is_empty(), "actions still pending: {start_actions:?}");
    assert!(awaiting_results.is_empty(), "action results still pending: {awaiting_results:?}");
    assert_eq!(applied_first.len(), guest_count);
    assert!(disconnected, "the interrupted guest did not enter disconnected state");
    let recovery_count = recovery_ms.expect("the interrupted guest never restored a baseline");
    assert!(recovery_count <= 2000);
    let ready_count = ready_ms.expect("the interrupted guest never regained the controls");
    assert!(ready_count <= 2_500);
    if let Some(seed) = impairment_seed {
        for guest in &guests {
            let profile = guest.route.impairments.as_ref().unwrap();
            assert!(profile.from_host.longest >= 3);
            assert!(profile.from_guest.longest >= 3);
            assert!(profile.delivered_duplicates.iter().all(|&count| count > 0));
            println!("seed={seed:#x} burst_host={} burst_guest={} duplicates_snapshot/action/result={:?}",
                profile.from_host.longest, profile.from_guest.longest, profile.delivered_duplicates);
        }
        assert!(world.boss_by_id(before_slot.unwrap()).unwrap().human_controlled);
    }
    let mut ages: Vec<_> = guests.iter().flat_map(|guest| guest.ages.iter().copied()).collect();
    let mut stream_ages: Vec<_> = guests.iter().flat_map(|guest| guest.stream_ages.iter().copied()).collect();
    let total_bytes: usize = guests.iter().map(|guest| guest.route.server_bytes).sum();
    let total_sent: u32 = guests.iter().map(|guest| guest.route.sent).sum();
    let total_lost: u32 = guests.iter().map(|guest| guest.route.lost).sum();
    let partials = guests.iter().map(|guest| guest.peak_partial).max().unwrap();
    let pending = guests.iter().map(|guest| guest.route.peak_pending).max().unwrap();
    let min_visible = guests.iter().map(|guest| guest.min_visible).min().unwrap();
    assert!(partials <= MAX_PENDING_SNAPSHOTS);
    assert_eq!(initial_bases.len(), guest_count);
    assert_eq!(initial_ready.len(), guest_count);
    let mut join_base_ms: Vec<_> = initial_bases.values().copied().collect();
    let mut join_ready_ms: Vec<_> = initial_ready.values().copied().collect();
    join_base_ms.sort_unstable();
    join_ready_ms.sort_unstable();
    #[cfg(feature = "audit12")]
    println!("audit12_trace={}", serde_json::json!({"deliveries":deliveries,"counts":host.audit12_counts(),"min_visible":min_visible,
        "upstream":guests.iter().map(|g|g.route.wire.upstream).sum::<usize>(),
        "fragments":guests.iter().map(|g|g.route.wire.fragments).sum::<usize>(),
        "key_bytes":guests.iter().map(|g|g.route.wire.key_bytes).sum::<usize>(),
        "key_ack_bytes":guests.iter().map(|g|g.route.wire.key_ack_bytes).sum::<usize>()}));
    println!("audit_11_3_metrics={}", serde_json::json!({
        "transport":"LAN/local simulated impairment", "clock":"controlled 10ms",
        "guests":guest_count,"loss_percent":loss,"adaptive":adaptive,"parity":parity,
        "seed":impairment_seed,"join_attempts":guest_count,"join_successes":initial_ready.len(),
        "join_base_ms":join_base_ms,"join_ready_ms":join_ready_ms,
        "recovery_base_ms":recovery_count,"recovery_ready_ms":ready_count,
        "action_apply_ms":durations,"action_confirm_ms":confirmations,
        "decoded_age_ms":ages,"view_age_ms":stream_ages,
        "host_offered_bytes":total_bytes,"duration_ms":END_MS,
        "partial_snapshot_peak":partials,"router_pending_peak":pending,
        "sent_packets":total_sent,"lost_packets":total_lost
    }));
    println!(
        "adaptive={adaptive} parity={parity} guests={guest_count} loss={loss}% applied={} action_ms={}/{} result_ms={}/{} decoded_age_ms={}/{} view_age_ms={}/{} snapshots={} min_mobs={} recovery_ms={recovery_count}/{ready_count} host_mbps={:.2} loss_pkts={total_lost}/{total_sent} pending={partials}/{pending} wall_s={:.2}",
        durations.len(), percentile(&mut durations, 0.50), percentile(&mut durations, 0.95),
        percentile(&mut confirmations, 0.50), percentile(&mut confirmations, 0.95),
        percentile(&mut ages, 0.50), percentile(&mut ages, 0.95),
        percentile(&mut stream_ages, 0.50), percentile(&mut stream_ages, 0.95),
        guests.iter().map(|guest| guest.snapshots).sum::<usize>(), min_visible,
        total_bytes as f64 * 8_000.0 / f64::from(END_MS) / 1_000_000.0,
        wall.elapsed().as_secs_f64()
    );
}

#[test]
#[ignore = "run explicitly to exercise the full network acceptance matrix"]
fn production_lan_loss_matrix() {
    for (adaptive, parity) in [(false, false), (true, false), (true, true)] {
        for guests in [1, 4, 8] {
            for loss in [1, 3, 5] {
                benchmark_scenario(guests, loss, adaptive, parity, None);
            }
        }
    }
}

#[test]
#[ignore = "run explicitly to compare optional parity at eight guests"]
fn production_lan_parity_sample() {
    for parity in [false, true] {
        for loss in [3, 5] {
            benchmark_scenario(8, loss, true, parity, None);
        }
    }
}

#[test]
fn production_lan_v5_bursts_and_duplicates_recover_across_seeds() {
    for seed in [0x1050_0011, 0x1050_00B2, 0x1050_0C03] {
        benchmark_scenario(1, 3, true, true, Some(seed));
    }
}

#[cfg(feature = "audit12")]
#[test]
#[ignore = "paired release replication and smoothing measurements"]
fn sol12_matrix() {
    for guests in [1, 4, 8] {
        for loss in [1, 3, 5] {
            benchmark_scenario(guests, loss, true, true, None);
        }
    }
    production_lan_v5_bursts_and_duplicates_recover_across_seeds();
}
