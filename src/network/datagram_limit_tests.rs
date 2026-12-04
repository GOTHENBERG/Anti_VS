use super::*;
use crate::ecs::world::MobEntity;
use macroquad::prelude::Vec2;
use std::thread;

// Pin the route limits independently of the encoder so a larger frame fails here.
const SOL_LIMIT: usize = 1139;
const FULL_FRAGMENT: usize = 1064;

#[cfg(feature = "audit12")]
#[derive(Default)]
struct KeyLoss {
    first: Option<Instant>,
    old_packets: Vec<Vec<u8>>,
    ack_dropped: bool,
}

struct LanRoute {
    #[cfg(feature = "audit12")]
    key_loss: Option<KeyLoss>,
    socket: UdpSocket,
    host: SocketAddr,
    guest: SocketAddr,
    limit: usize,
    oversized: usize,
}

impl LanRoute {
    fn forward(&mut self) {
        let mut packet = [0; MAX_DATAGRAM + 1];
        loop {
            let (len, sender) = match self.socket.recv_from(&mut packet) {
                Ok(received) => received,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) => panic!("UDP relay receive: {error}"),
            };
            let target = if sender == self.host {
                self.guest
            } else {
                assert_eq!(sender, self.guest);
                self.host
            };
            #[cfg(feature = "audit12")]
            if let Some(loss) = &mut self.key_loss {
                if sender == self.host && packet.starts_with(&replication_audit::KEY)
                    && loss.first.get_or_insert_with(Instant::now).elapsed() < Duration::from_millis(500) {
                    loss.old_packets.push(packet[..len].to_vec());
                    continue;
                }
                if sender == self.guest && !loss.ack_dropped && matches!(serde_json::from_slice(&packet[..len]), Ok(ControlPacket::KeyAck {..})) {
                    loss.ack_dropped = true;
                    continue;
                }
            }
            if len > self.limit {
                assert!(packet.starts_with(&SNAPSHOT_MAGIC));
                self.oversized += 1;
            } else {
                assert_eq!(self.socket.send_to(&packet[..len], target).unwrap(), len);
            }
        }
    }
}

struct Fixture {
    host: UdpDriver,
    guest: UdpDriver,
    lan: Option<LanRoute>,
    world: World,
    started: Instant,
    view: ClientProjection,
    batch: Vec<Command>,
    paused: bool,
    baselines: Vec<(u64, u32)>,
    snapshots: usize,
}

impl Fixture {
    fn new(mut host: UdpDriver, mut guest: UdpDriver, lan: Option<LanRoute>) -> Self {
        host.independent = true;
        guest.independent = true;
        Self {
            host,
            guest,
            lan,
            world: World::seeded(1044, true),
            started: Instant::now(),
            view: ClientProjection::default(),
            batch: Vec::new(),
            paused: false,
            baselines: Vec::new(),
            snapshots: 0,
        }
    }

    fn set_dense(&mut self, dense: bool) {
        self.world.mobs.clear();
        if dense {
            let mut rng = fastrand::Rng::with_seed(1044);
            let center = self.world.bosses[0].boss_pos;
            for id in 100..340 {
                let position = center + Vec2::new(rng.f32() * 800.0, rng.f32() * 600.0);
                self.world.mobs.push(MobEntity::new_test(id, position, 1));
            }
        }
        self.world.rebuild_spatial_grid();
        let snapshot = WorldSnapshot::from_frame(&self.world.replication_frame(), 1);
        let mut encoder = SnapshotEncoder::default();
        let payload = encoder.encode(&snapshot).unwrap().len();
        if dense {
            assert!(payload + HEADER_LEN > SOL_LIMIT);
            println!("dense fixture: {payload} encoded bytes");
        } else {
            assert!(payload + HEADER_LEN < FULL_FRAGMENT);
        }
    }

    fn service(&mut self) {
        if let Some(lan) = &mut self.lan {
            lan.forward();
        }
        self.host.service_network(Instant::now());
        crate::apply_pending_frame_commands(
            &mut self.world,
            &mut self.host,
            &mut self.paused,
            &mut self.batch,
        );
        // Stamp the fixture on the authoritative 20 Hz schedule.
        self.world.simulation_tick = (self.started.elapsed().as_millis() / 50) as u32;
        self.world.game_time = self.world.simulation_tick as f32 * crate::core::time::FIXED_SIM_DT;
        self.host.publish_snapshot(&self.world.replication_frame());
        if let Some(lan) = &mut self.lan {
            lan.forward();
        }
        self.guest.service_network(Instant::now());
        match self
            .guest
            .service_guest_frame(&mut self.view, &mut self.batch)
        {
            GuestUpdate::Baseline => {
                assert_eq!(self.guest.assigned_player_id(), Some(PRIMARY_BOSS_ID));
                self.baselines.push((
                    self.client().credentials.unwrap().generation,
                    self.view.simulation_tick,
                ));
            }
            GuestUpdate::Snapshot => self.snapshots += 1,
            GuestUpdate::Unchanged => {}
        }
    }

    fn until(&mut self, state: &str, condition: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !condition(self) {
            assert!(
                Instant::now() < deadline,
                "{state}: sent={}, dropped={}, bases={:?}, snapshots={}",
                self.server().sequence,
                self.oversized(),
                self.baselines,
                self.snapshots
            );
            self.service();
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn server(&self) -> &HostState {
        let SessionMode::Host(host) = &self.host.mode else {
            unreachable!()
        };
        host
    }

    fn client(&self) -> &ClientState {
        let SessionMode::Client(client) = &self.guest.mode else {
            unreachable!()
        };
        client
    }

    fn ready(&self) -> bool {
        self.world.bosses[0].human_controlled
    }

    fn set_limit(&mut self, limit: usize) {
        if let Some(lan) = &mut self.lan {
            lan.limit = limit;
            return;
        }
        #[cfg(feature = "iroh-net")]
        if let (Link::Iroh(host), Link::Iroh(guest)) = (&self.server().link, &self.client().link) {
            host.limit_datagrams(limit);
            guest.limit_datagrams(limit);
            return;
        }
        unreachable!()
    }

    fn expect_dense_updates(&mut self) {
        let before = self.snapshots;
        let tick = self.view.simulation_tick;
        let generation = self.client().credentials.unwrap().generation;
        let dropped = self.oversized();
        self.until("two dense periodic updates", |t| t.snapshots >= before + 2);
        assert!(self.ready() && self.view.simulation_tick > tick);
        assert_eq!(self.view.mobs.len(), 240);
        assert_eq!(self.client().credentials.unwrap().generation, generation);
        assert_eq!(self.oversized(), dropped);
    }

    fn oversized(&self) -> usize {
        if let Some(lan) = &self.lan {
            return lan.oversized;
        }
        #[cfg(feature = "iroh-net")]
        if let Link::Iroh(link) = &self.server().link {
            return link.datagrams_over_limit();
        }
        unreachable!()
    }
}

#[test]
fn lan_small_datagram_limit_delivers_fragmented_join_updates_and_recovery() {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    let host = UdpDriver::host("127.0.0.1:0").unwrap();
    let guest = UdpDriver::client(socket.local_addr().unwrap(), "Guest".into(), 0).unwrap();
    let SessionMode::Client(client) = &guest.mode else {
        unreachable!()
    };
    let guest_port = match &client.link {
        Link::Udp(socket) => socket.local_addr().unwrap().port(),
        #[cfg(feature = "iroh-net")]
        Link::Iroh(_) => unreachable!(),
    };
    let route = LanRoute {
        #[cfg(feature = "audit12")]
        key_loss: None,
        socket,
        host: host.host_local_addr().unwrap(),
        guest: SocketAddr::from(([127, 0, 0, 1], guest_port)),
        limit: FULL_FRAGMENT - 1,
        oversized: 0,
    };
    let mut test = Fixture::new(host, guest, Some(route));

    test.set_dense(true);
    test.until("fragmented initial base", |t| {
        t.server().sequence >= 3 && t.oversized() >= 3
    });
    assert_eq!(test.guest.assigned_player_id(), Some(PRIMARY_BOSS_ID));
    assert!(test.baselines.is_empty() && !test.ready());
    let initial_drops = test.oversized();

    test.set_limit(SOL_LIMIT);
    test.until("dense entry base", |t| t.ready() && t.baselines.len() == 1);
    assert_eq!(test.view.mobs.len(), 240);
    test.expect_dense_updates();
    assert_eq!(test.oversized(), initial_drops);
    test.set_limit(FULL_FRAGMENT);
    test.expect_dense_updates();
    let (generation, baseline_tick) = test.baselines[0];
    let before = test.snapshots;
    let before_drops = test.oversized();
    let last_tick = test.view.simulation_tick;
    test.set_limit(FULL_FRAGMENT - 1);
    test.until("fragmented periodic updates and reconnect", |t| {
        t.client()
            .credentials
            .is_some_and(|c| c.generation > generation)
            && t.oversized() > before_drops
    });
    let retry = test.server().sequence + 3;
    test.until("fragmented reconnect base", |t| {
        t.server().sequence >= retry
    });
    assert_eq!(test.snapshots, before);
    assert_eq!(test.baselines, [(generation, baseline_tick)]);
    assert!(!test.ready());

    let recovery_drops = test.oversized();
    test.set_limit(FULL_FRAGMENT);
    test.until("dense reconnect base", |t| {
        t.baselines.len() == 2 && t.ready()
    });
    assert!(test.baselines[1].0 > generation && test.baselines[1].1 > last_tick);
    test.expect_dense_updates();
    assert_eq!(test.oversized(), recovery_drops);
    test.set_dense(false);
    test.until("compact periodic snapshot", |t| t.view.mobs.is_empty());
    println!(
        "LAN limits={SOL_LIMIT}/{FULL_FRAGMENT} initial_drops={initial_drops} total_drops={} bases={:?} periodic={}",
        test.oversized(),
        test.baselines,
        test.snapshots
    );
}

#[cfg(feature = "iroh-net")]
#[test]
fn iroh_small_datagram_limit_delivers_dense_updates_and_keeps_stream_recovery() {
    let (host_link, guest_link, host_id) =
        super::super::iroh_link::IrohLink::local_pair(false).unwrap();
    host_link.limit_datagrams(SOL_LIMIT);
    guest_link.limit_datagrams(SOL_LIMIT);
    let host = UdpDriver::new_host(Link::Iroh(host_link), None, None).unwrap();
    let guest = UdpDriver::new_client(
        Link::Iroh(guest_link),
        Address::Iroh(host_id),
        None,
        "Guest".into(),
        0,
    )
    .unwrap();
    let mut test = Fixture::new(host, guest, None);

    test.set_dense(true);
    test.until("stream entry base", |t| t.baselines.len() == 1 && t.ready());
    let (generation, _) = test.baselines[0];
    assert_eq!(test.view.mobs.len(), 240);
    test.expect_dense_updates();
    test.set_limit(FULL_FRAGMENT);
    test.expect_dense_updates();
    assert_eq!(test.oversized(), 0);
    test.set_limit(FULL_FRAGMENT - 1);
    test.until("oversized periodic fragment", |t| t.oversized() > 0);
    let before = test.snapshots;
    let last_tick = test.view.simulation_tick;
    test.until("stream recovery after loss of periodic snapshots", |t| {
        t.baselines.len() == 2 && t.ready()
    });
    assert_eq!(test.snapshots, before);
    assert!(test.baselines[1].0 > generation && test.baselines[1].1 > last_tick);
    assert_eq!(test.view.mobs.len(), 240);

    test.set_limit(FULL_FRAGMENT);
    test.expect_dense_updates();
    test.set_dense(false);
    test.until("compact periodic snapshot", |t| t.view.mobs.is_empty());
    assert_eq!(test.baselines.len(), 2);
    assert!(test.view.mobs.is_empty());
    println!(
        "iroh direct limits={SOL_LIMIT}/{FULL_FRAGMENT} datagrams_dropped={} bases={:?} periodic={}",
        test.oversized(),
        test.baselines,
        test.snapshots
    );
}

#[cfg(all(feature = "audit12",feature = "iroh-net"))]
#[test]
#[ignore = "step 12 experimental direct transport"]
fn sol12_direct_delta_reconnect() {
    assert!(replication_audit::delta_enabled());
    let (a,b,id) = super::super::iroh_link::IrohLink::local_pair(false).unwrap();
    let host = UdpDriver::new_host(Link::Iroh(a),None,None).unwrap();
    let guest = UdpDriver::new_client(Link::Iroh(b),Address::Iroh(id),None,"Guest".into(),0).unwrap();
    let mut f = Fixture::new(host,guest,None);
    f.set_dense(true);
    f.until("delta projected", |f| f.client().audit.applied_deltas > 0 && f.view.mobs.len()==240);
    let old = f.client().credentials.unwrap();
    if let Link::Iroh(link) = &f.client().link {link.close_connection();}
    f.until("new generation delta", |f| f.client().credentials.is_some_and(|c| c.generation>old.generation)
        && f.client().audit.applied_deltas>0 && f.ready());
    assert_eq!(f.view.mobs.len(),240);
}

#[cfg(feature = "audit12")]
#[test]
#[ignore = "step 12 deliberate loss of key, ACK and late prior-match packets"]
fn sol12_lan_key_loss() {
    assert!(replication_audit::delta_enabled());
    let socket=UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    let host=UdpDriver::host("127.0.0.1:0").unwrap();
    let guest=UdpDriver::client(socket.local_addr().unwrap(),"Guest".into(),0).unwrap();
    let SessionMode::Client(c)=&guest.mode else {unreachable!()};
    let Link::Udp(sock)=&c.link else {unreachable!()};
    let route=LanRoute{key_loss: Some(Default::default()),host:host.host_local_addr().unwrap(),
        guest:SocketAddr::from(([127,0,0,1],sock.local_addr().unwrap().port())),socket,limit:FULL_FRAGMENT,oversized:0};
    let mut f=Fixture::new(host,guest,Some(route));
    f.set_dense(true);
    f.until("retry key and ACK", |f| f.client().audit.applied_deltas>0 && f.server().peers[0].audit.retries>=2);
    let old=f.client().credentials.unwrap();
    assert!(f.lan.as_ref().unwrap().key_loss.as_ref().unwrap().ack_dropped);
    f.host.begin_match();
    f.until("new match and compression base", |f| f.client().credentials.is_some_and(|c| c.epoch!=old.epoch)
        && f.client().audit.applied_deltas>0);
    let c=f.client().credentials;
    let key=f.client().audit.key.clone();
    let route=f.lan.as_ref().unwrap();
    let packets=&route.key_loss.as_ref().unwrap().old_packets;
    assert!(packets.len()>1);
    for packet in packets {route.socket.send_to(packet,route.guest).unwrap();}
    f.guest.service_network(Instant::now());
    assert!(f.client().credentials == c);
    assert_eq!(f.client().audit.key,key);
}
