//! Input, host motion and accepted V1 samples on the same controlled LAN clock.
use super::*;
use crate::ecs::systems::tick::{BossInput, step_match};
use serde_json::json;

const OUTAGE: std::ops::Range<u32> = 23_000..35_500;
const NEW_MATCH: u32 = 39_500;
const SLOT: u8 = 2;

fn movement(ms: u32) -> Vec2 {
    if ms < 1500 {
        return Vec2::ZERO;
    }
    if ms >= 41_000 {
        return -Vec2::X;
    }
    if (21_500..23_000).contains(&ms) {
        return if (22_000..22_700).contains(&ms) {
            -Vec2::X
        } else {
            Vec2::ZERO
        };
    }
    if (15_500..21_500).contains(&ms) {
        return Vec2::Y;
    }
    let phase = ms - 1500;
    let direction = [
        Vec2::X,
        Vec2::Y,
        Vec2::new(-1., -1.),
        -Vec2::X,
        Vec2::new(1., -1.),
    ][(phase / 1230 % 5) as usize];
    match phase % 1230 {
        0..600 => direction,
        600..850 => -direction,
        _ => Vec2::ZERO,
    }
}

fn capture(profile: &str, loss: u32, burst: bool, seed: u64) {
    let base = Instant::now();
    let _clock = frame_timing::FrameClock::start(base);
    let mut world = World::seeded(12, true);
    // Populate the interest set without hostile contact during the movement probes.
    let mut rng = fastrand::Rng::with_seed(12);
    let center = world.bosses.boss_pos[0];
    for i in 0..240 {
        let pos = center + Vec2::new(rng.f32() * 700. + 800., rng.f32() * 1400. - 700.);
        world.gems.push(SoulGemEntity {
            id: 30_000 + i,
            pos,
            xp_value: 1.,
            is_magnet: false,
        });
    }
    let mut host = UdpDriver::host("127.0.0.1:0").unwrap();
    host.reserve_primary_boss();
    let proxy = UdpSocket::bind("127.0.0.1:0").unwrap();
    proxy.set_nonblocking(true).unwrap();
    let mut guest = UdpDriver::client(proxy.local_addr().unwrap(), "Probe".into(), 0).unwrap();
    let SessionMode::Client(client) = &guest.mode else {
        unreachable!()
    };
    let port = match &client.link {
        Link::Udp(socket) => socket.local_addr().unwrap().port(),
        #[cfg(feature = "iroh-net")]
        Link::Iroh(_) => unreachable!(),
    };
    let mut route = TestRoute::new(
        proxy,
        host.host_local_addr().unwrap(),
        ([127, 0, 0, 1], port).into(),
        loss,
        seed,
    );
    if burst {
        route.impairments = Some(Impairments::new(seed));
    }
    let mut view = ClientProjection::default();
    let mut rows = Vec::new();
    let mut baselines = Vec::new();
    let mut dashes = 0;
    let mut disconnected = false;
    for ms in (0..=43_000).step_by(FRAME_MS as usize) {
        let now = base + Duration::from_millis(ms.into());
        let _frame = frame_timing::FrameClock::start(now);
        route.outage = OUTAGE.contains(&ms);
        route.wire.block_inputs = (21_900..22_800).contains(&ms);
        route.deliver(ms);
        if ms == NEW_MATCH {
            host.begin_match();
            world.simulation_tick = 0;
            world.game_time = 0.;
            *world.boss_by_id_mut(SLOT).unwrap().boss_pos += Vec2::new(60., 40.);
        }
        let SessionMode::Host(server) = &mut host.mode else {
            unreachable!()
        };
        for command in server.poll(now) {
            if let Command::RemoteAction {
                player_id,
                action_id,
                action,
            } = command
            {
                let accepted = crate::apply_remote_action(&mut world, player_id, action_id, action);
                if matches!(action, PlayerAction::Dash { .. }) && accepted {
                    dashes += 1;
                }
                host.finish_remote_action(player_id, action_id, accepted);
            } else {
                disconnected |= matches!(command, Command::DisconnectBoss { player_id: SLOT });
                crate::execute_command(&mut world, command);
            }
        }
        // Authoritative state changes independent of the guest's input stream.
        match ms {
            17_000 => world.is_network_paused = true,
            18_000 => world.is_network_paused = false,
            19_000 => world.boss_by_id_mut(SLOT).unwrap().boss_health.current = 0.,
            20_000 => {
                let boss = world.boss_by_id_mut(SLOT).unwrap();
                boss.boss_health.current = boss.boss_health.max * 0.35;
                *boss.boss_invulnerable_timer = 0.8;
            }
            21_000 => {
                world
                    .boss_by_id_mut(SLOT)
                    .unwrap()
                    .boss_inventory
                    .bonus_move_speed_multiplier += 0.4
            }
            41_000 => {
                // Keep the co-op tether slack while the guest walks into the wall.
                world.bosses.boss_pos[0] = Vec2::new(200., 300.);
                *world.boss_by_id_mut(SLOT).unwrap().boss_pos = Vec2::new(42., 300.);
            }
            _ => {}
        }
        if ms % 50 == 0 {
            let idle = BossInput {
                movement: Vec2::ZERO,
                aim: Vec2::X,
                dash: false,
            };
            step_match(&mut world, Some(idle), |_| {});
        }
        let SessionMode::Host(server) = &mut host.mode else {
            unreachable!()
        };
        server.publish(&world.replication_frame(), now);
        let SessionMode::Client(client) = &mut guest.mode else {
            unreachable!()
        };
        client.poll(now);
        let connected = client.connected(now);
        let raw = client.latest_snapshot.as_ref().and_then(|s| {
            let b = s.bosses.iter().find(|b| Some(b.id) == client.player_id)?;
            Some([b.pos.x, b.pos.y])
        });
        let update = guest.present_guest(&mut view, now);
        let sample = if update == GuestUpdate::Unchanged {
            None
        } else {
            let b = view.bosses.row(0);
            assert_eq!(b.id, SLOT);
            if (21_300..23_000).contains(&ms) {
                let host_speed = world
                    .boss_by_id(SLOT)
                    .unwrap()
                    .boss_inventory
                    .get_movement_speed(160.);
                assert!(host_speed - b.boss_inventory.get_movement_speed(160.) > 63.);
            }
            if update == GuestUpdate::Baseline {
                baselines.push(ms);
            }
            Some(
                json!({"pos":raw.unwrap(),"tick":view.simulation_tick,"base":update == GuestUpdate::Baseline,
                "speed":b.boss_inventory.get_movement_speed(160.),"pause":view.is_network_paused,
                "alive":b.boss_health.is_alive(),"dash":b.boss_dash_cooldown,"inv":b.boss_invulnerable_timer}),
            )
        };
        let direction = if view.is_network_paused {
            Vec2::ZERO
        } else {
            movement(ms)
        };
        let active = connected && view.ready();
        if active {
            guest.send_command(Command::BossInput {
                player_id: SLOT,
                move_dir: direction.into(),
                aim_dir: Vec2::Y.into(),
                dash_pressed: ms == 16_000,
            });
        }
        route.receive(ms);
        let authority = world.boss_by_id(SLOT).map(|b| [b.boss_pos.x, b.boss_pos.y]);
        rows.push(json!([
            ms,
            [direction.x, direction.y],
            active,
            sample,
            authority
        ]));
    }
    assert_eq!(dashes, 1);
    assert!(route.wire.blocked_inputs > 0);
    assert!(disconnected);
    assert!(baselines.iter().any(|t| *t < 1500));
    assert!(
        baselines
            .iter()
            .any(|t| (OUTAGE.end..NEW_MATCH).contains(t))
    );
    assert!(baselines.iter().any(|t| *t >= NEW_MATCH));
    println!(
        "astra12={}",
        json!({"profile":profile,"seed":seed,"rows":rows,"baselines":baselines,
        "bounds":[crate::core::MAP_WIDTH,crate::core::MAP_HEIGHT],"blocked_inputs":route.wire.blocked_inputs})
    );
}

#[test]
#[ignore = "paired guest prediction experiment over controlled UDP, run with --nocapture"]
fn astra12_prediction_traces() {
    assert_eq!(
        session_version(),
        PROTOCOL_VERSION,
        "run the prediction audit with the release snapshot mode"
    );
    for seed in [0x1050_0011, 0x1050_00b2, 0x1050_0c03] {
        for (profile, loss, burst) in [
            ("jitter", 0, false),
            ("loss3", 3, false),
            ("loss5", 5, false),
            ("burst", 3, true),
        ] {
            capture(profile, loss, burst, seed);
        }
    }
}
