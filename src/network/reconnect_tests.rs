use super::*;
use crate::network::driver::NetworkDriver;

fn server(driver: &mut UdpDriver) -> &mut HostState {
    let SessionMode::Host(host) = &mut driver.mode else {
        panic!("expected host")
    };
    host
}

fn guest(driver: &mut UdpDriver) -> &mut ClientState {
    let SessionMode::Client(client) = &mut driver.mode else {
        panic!("expected guest")
    };
    client
}

fn resume_slot(
    host: &mut UdpDriver,
    client: &mut UdpDriver,
    world: &mut World,
    now: Instant,
    move_port: bool,
) -> Option<Command> {
    let old = guest(client).credentials.unwrap();
    let existing_sequence = guest(client).last_sequence.unwrap();
    let peer = &server(host).peers[0];
    let old_address = peer.address;
    let old_probe = peer.flow.probe;
    let slot = peer.id;
    if move_port {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        guest(client).link = Link::Udp(socket);
    }
    guest(client).last_hello = now - Duration::from_secs(2);
    // Save one legitimate snapshot fragment from the previous attachment.
    let mut old_fragment = [0; MAX_DATAGRAM];
    // On a port move the original socket has already been closed. Same-port recovery
    // exercises delayed delivery on the socket that survives.
    let delayed = if move_port {
        None
    } else {
        let previous_publish = server(host).last_snapshot + SNAPSHOT_INTERVAL;
        server(host).publish(&world.replication_frame(), previous_publish);
        let (len, _) = guest(client).link.recv(&mut old_fragment).unwrap();
        assert!(old.matches_snapshot(&old_fragment[..len]));
        Some(len)
    };
    guest(client).poll(now);
    let commands = server(host).poll(now);
    assert!(
        matches!(commands.as_slice(), [Command::JoinBoss { player_id, ready: false, .. }] if *player_id == slot)
    );
    for command in commands {
        crate::execute_command(world, command);
    }
    guest(client).poll(now);
    let current = guest(client).credentials.unwrap();
    assert_eq!(
        (current.room, current.epoch, current.resume),
        (old.room, old.epoch, old.resume)
    );
    assert!(current.generation > old.generation);
    assert_eq!(client.assigned_player_id(), Some(slot));
    assert!(!guest(client).connected(now));
    assert!(client.take_snapshot().is_none());
    if let Some(len) = delayed {
        assert!(
            guest(client)
                .receive_fragment(&old_fragment[..len], now)
                .is_none()
        );
        assert!(guest(client).pending_snapshots.is_empty());
    }
    let new_address = server(host).peers[0].address;
    assert_eq!(old_address != new_address, move_port);
    // A delayed handshake or Welcome cannot roll back the route or generation.
    let nonce = guest(client).nonce;
    server(host).hello(
        old_probe,
        Some(old.generation),
        false,
        0,
        old_address,
        nonce,
        Some(old.resume),
        String::new(),
        0,
        now,
    );
    guest(client).receive_control(
        ControlPacket::Welcome {
            version: PROTOCOL_VERSION,
            echo: old_probe.serial,
            nonce,
            credentials: old,
            player_id: slot,
        },
        now,
    );
    assert_eq!(
        guest(client).credentials.unwrap().generation,
        current.generation
    );
    assert!(server(host).peers[0].address == new_address);
    assert!(!world.boss_by_id(slot).unwrap().human_controlled);

    let published = now + SNAPSHOT_INTERVAL;
    server(host).publish(&world.replication_frame(), published);
    guest(client).poll(published);
    let baseline = client
        .take_snapshot()
        .expect("fresh baseline after cutover");
    assert_eq!(baseline.simulation_tick, world.simulation_tick);
    assert!(newer_sequence(baseline.sequence, existing_sequence));
    assert!(!server(host).peers[0].ready);
    client.confirm_snapshot(baseline.sequence);
    guest(client).poll(published);
    let mut commands = server(host).poll(published).into_iter();
    let ready = commands.next().expect("confirmation returns control");
    assert!(matches!(ready, Command::JoinBoss { player_id, ready: true, .. } if player_id == slot));
    crate::execute_command(world, ready);
    let replay = commands.next();
    assert!(commands.next().is_none());
    let h = server(host);
    assert_eq!(h.credentials_match(new_address, current), Some(0));
    assert_eq!(h.credentials_match(new_address, old), None);
    assert_eq!(h.credentials_match(old_address, old), None);
    assert!(h.peers[0].ready && world.boss_by_id(slot).unwrap().human_controlled);
    replay
}

#[test]
fn reconnect_fences_input_on_same_and_changed_address() {
    for move_port in [false, true] {
        let (mut host, mut client, slot, mut world) = tests::pair(|_| {});
        // Same-port recovery starts when the client sees stale snapshots, before the host's timeout.
        let now = Instant::now()
            + if move_port {
                SNAPSHOT_INTERVAL
            } else {
                SNAPSHOT_STALE
            };
        assert!(resume_slot(&mut host, &mut client, &mut world, now, move_port).is_none());
        client.send_command(Command::BossInput {
            player_id: slot,
            move_dir: NetVec2 { x: 1.0, y: 0.0 },
            aim_dir: ZERO,
            dash_pressed: false,
        });
        let input_at = now + SNAPSHOT_INTERVAL + INPUT_INTERVAL;
        guest(&mut client).poll(input_at);
        assert!(
            matches!(server(&mut host).poll(input_at).as_slice(), [Command::BossInput { player_id, .. }] if *player_id == slot)
        );
    }
}

#[derive(Clone, Copy, Debug)]
enum DashDelivery {
    FirstSend,
    Retry,
    ReconnectAndRetry,
}

#[test]
fn lan_dash_is_accepted_between_ticks_and_applied_once_on_the_next_tick() {
    use crate::ecs::systems::tick::step_match;

    for delivery in [
        DashDelivery::FirstSend,
        DashDelivery::Retry,
        DashDelivery::ReconnectAndRetry,
    ] {
        let (mut host, mut client, slot, mut world) = tests::pair(|_| {});
        world.is_headless = true;
        world.simulation_tick = 40;
        world.game_time = crate::core::time::ticks_to_seconds(40);
        let origin = world.boss_by_id(slot).unwrap().boss_pos;
        client.send_command(Command::BossInput {
            player_id: slot,
            move_dir: NetVec2 { x: 1.0, y: 0.0 },
            aim_dir: ZERO,
            dash_pressed: true,
        });
        let received_at = Instant::now();
        guest(&mut client).last_input = received_at - INPUT_INTERVAL;
        guest(&mut client).send_updates(received_at);
        let mut paused = false;
        crate::apply_pending_frame_commands(&mut world, &mut host, &mut paused, &mut Vec::new());
        assert_eq!(world.simulation_tick, 40);
        let boss = world.boss_by_id(slot).unwrap();
        assert_eq!(boss.boss_pos, origin);
        assert_eq!(boss.accepted_remote_dash.unwrap().action_id, 1);

        let retry_at = if matches!(delivery, DashDelivery::ReconnectAndRetry) {
            // Replace the UDP socket while the first Result is still unread.
            let resume_at = received_at + ACTION_RETRY;
            assert!(resume_slot(&mut host, &mut client, &mut world, resume_at, true).is_none());
            resume_at + SNAPSHOT_INTERVAL + ACTION_RETRY
        } else {
            received_at + ACTION_RETRY
        };
        if matches!(delivery, DashDelivery::FirstSend) {
            guest(&mut client).poll(received_at);
            assert!(
                guest(&mut client).actions.is_empty(),
                "host acknowledges acceptance before physics"
            );
        } else {
            // Delay reading the Result and let the guest retry while still on tick 40.
            guest(&mut client).send_updates(retry_at);
            assert!(server(&mut host).poll(retry_at).iter().all(|cmd| matches!(cmd,
                    Command::BossInput { player_id, dash_pressed: false, .. } if *player_id == slot)), "{delivery:?}");
        }

        world.is_network_paused = true;
        assert!(step_match(&mut world, None, |_| {}).is_none());
        assert_eq!(world.simulation_tick, 40);
        assert_eq!(world.boss_by_id(slot).unwrap().boss_pos, origin);
        world.is_network_paused = false;
        assert_eq!(
            step_match(&mut world, None, |_| {}).unwrap().dashes,
            1,
            "{delivery:?}"
        );
        assert_eq!(world.simulation_tick, 41);
        let boss = world.boss_by_id(slot).unwrap();
        assert!(boss.boss_pos.x > origin.x);
        assert!(boss.accepted_remote_dash.is_none());

        if !matches!(delivery, DashDelivery::FirstSend) {
            let retry_after_tick = retry_at + ACTION_RETRY;
            guest(&mut client).send_updates(retry_after_tick);
            assert!(
                server(&mut host).poll(retry_after_tick).iter().all(|cmd| matches!(cmd,
                    Command::BossInput { player_id, dash_pressed: false, .. } if *player_id == slot)),
                "{delivery:?}"
            );
            guest(&mut client).poll(retry_after_tick);
            assert!(guest(&mut client).actions.is_empty());
        }
        assert_eq!(
            step_match(&mut world, None, |_| {}).unwrap().dashes,
            0,
            "{delivery:?}"
        );
        assert_eq!(world.simulation_tick, 42);
    }
}

#[derive(Clone, Copy, Debug)]
enum BreakAt {
    Sent,
    Dispatched,
    ResultLost,
}

fn apply_dash(world: &mut World, host: &mut UdpDriver, command: Command) -> bool {
    let Command::RemoteAction {
        player_id,
        action_id,
        action: action @ PlayerAction::Dash { .. },
    } = command
    else {
        panic!("expected one dispatched dash");
    };
    assert_eq!(action_id, 1);
    let accepted = crate::apply_remote_action(world, player_id, action_id, action);
    host.finish_remote_action(player_id, action_id, accepted);
    accepted
}

#[test]
fn reconnect_completes_or_replays_the_same_action_result() {
    for cut in [BreakAt::Sent, BreakAt::Dispatched, BreakAt::ResultLost] {
        for accepted in [true, false] {
            let (mut host, mut client, slot, mut world) = tests::pair(|_| {});
            world.is_headless = true;
            world.is_network_paused = !accepted;
            let start = Instant::now();
            // No continuous input is delivered. The first queued sample must survive reattachment.
            let origin = world.boss_by_id(slot).unwrap().boss_pos;
            client.send_command(Command::BossInput {
                player_id: slot, move_dir: NetVec2 { x: 0.0, y: -1.0 },
                aim_dir: NetVec2 { x: 1.0, y: 0.0 }, dash_pressed: true,
            });
            guest(&mut client).pending_input = None;
            guest(&mut client).send_updates(start);
            let mut in_flight = None;
            let mut applications = 0;
            match cut {
                BreakAt::Sent => {
                    // Drop the first delivery before the session handles it.
                    let mut buf = [0; MAX_DATAGRAM];
                    let (len, _) = server(&mut host).link.recv(&mut buf).unwrap();
                    assert!(matches!(
                        serde_json::from_slice(&buf[..len]),
                        Ok(ControlPacket::Action { id: 1, .. })
                    ));
                }
                BreakAt::Dispatched | BreakAt::ResultLost => {
                    let mut commands = server(&mut host).poll(start);
                    assert_eq!(commands.len(), 1);
                    let command = commands.pop().unwrap();
                    if matches!(cut, BreakAt::Dispatched) {
                        in_flight = Some(command);
                    } else {
                        assert_eq!(apply_dash(&mut world, &mut host, command), accepted);
                        applications += 1;
                        // The old socket (with its unread Result) is dropped by resume_slot.
                        world.is_network_paused = false;
                    }
                }
            }
            let old = guest(&mut client).credentials.unwrap();
            let resume_at = start + ACTION_RETRY;
            let replay = resume_slot(&mut host, &mut client, &mut world, resume_at, true);
            if matches!(cut, BreakAt::Sent) {
                // First delivery was lost. The retry arrives with the baseline confirmation.
                assert!(replay.is_some());
                in_flight = replay;
            } else {
                assert!(replay.is_none(), "duplicate dispatch at cutover: {cut:?}");
            }
            guest(&mut client).receive_control(
                ControlPacket::Result {
                    room: old.room,
                    epoch: old.epoch,
                    generation: old.generation,
                    id: 1,
                    accepted: !accepted,
                },
                resume_at + SNAPSHOT_INTERVAL,
            );
            assert_eq!(guest(&mut client).actions.front().unwrap().id, 1);
            let retry_at = resume_at + SNAPSHOT_INTERVAL + ACTION_RETRY;
            guest(&mut client).send_updates(retry_at);
            assert!(
                server(&mut host).poll(retry_at).is_empty(),
                "duplicate dispatch at {cut:?}"
            );
            if let Some(command) = in_flight {
                assert_eq!(apply_dash(&mut world, &mut host, command), accepted);
                applications += 1;
            }
            assert_eq!(applications, 1);
            assert_eq!(server(&mut host).peers[0].last_result, Some((1, accepted)));
            guest(&mut client).poll(retry_at);
            assert!(guest(&mut client).actions.is_empty());
            client.record_diagnostics(retry_at);
            assert_eq!(client.network_label().contains("отклонил"), !accepted);
            world.is_network_paused = false;
            let first = crate::ecs::systems::tick::step_match(&mut world, None, |_| {}).unwrap();
            let position = world.boss_by_id(slot).unwrap().boss_pos;
            let expected_y = if accepted { origin.y - 180.0 } else { origin.y };
            assert_eq!((position.x, position.y), (origin.x, expected_y), "{cut:?}");
            let second = crate::ecs::systems::tick::step_match(&mut world, None, |_| {}).unwrap();
            assert_eq!(
                (first.dashes, second.dashes),
                (usize::from(accepted), 0),
                "{cut:?}, slot {slot}"
            );
        }
    }
}

#[cfg(feature = "iroh-net")]
#[test]
fn replacing_quic_connection_at_same_endpoint_requires_new_baseline() {
    let (server_link, client_link, endpoint) =
        super::super::iroh_link::IrohLink::local_pair(false).unwrap();
    let mut host = UdpDriver::new_host(Link::Iroh(server_link), None, None).unwrap();
    let mut client = UdpDriver::new_client(
        Link::Iroh(client_link),
        Address::Iroh(endpoint),
        None,
        "Guest".into(),
        0,
    )
    .unwrap();
    let mut world = World::new();
    let mut previous: Option<Credentials> = None;
    let deadline = Instant::now() + Duration::from_secs(12);
    while Instant::now() < deadline {
        client.poll_commands();
        for command in host.poll_commands() {
            crate::execute_command(&mut world, command);
        }
        host.publish_snapshot(&world.replication_frame());
        if let Some(snapshot) = client.take_snapshot() {
            client.confirm_snapshot(snapshot.sequence);
        }
        if let Some(peer) = server(&mut host).peers.first().filter(|p| p.ready) {
            let credentials = guest(&mut client).credentials.unwrap();
            if let Some(old) = previous {
                if peer.generation > old.generation && peer.generation == credentials.generation {
                    assert_eq!(peer.id, PRIMARY_BOSS_ID);
                    assert_eq!(credentials.resume, old.resume);
                    assert_eq!(credentials.epoch, old.epoch);
                    assert!(guest(&mut client).applied_sequence.is_some());
                    return;
                }
            } else {
                previous = Some(credentials);
                let Link::Iroh(link) = &guest(&mut client).link else {
                    unreachable!()
                };
                link.close_connection();
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("QUIC reconnection did not confirm a fresh baseline for the same slot");
}
