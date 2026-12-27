use super::*;

#[test]
fn duplicate_ui_confirmations_do_not_consume_the_action_budget() {
    let (_, mut guest, _, _) = tests::pair(|_| {});
    let SessionMode::Client(g) = &mut guest.mode else { unreachable!() };
    let on = PlayerAction::Pause { paused: true };
    let off = PlayerAction::Pause { paused: false };
    let pick = PlayerAction::SelectPerk { offer: 7, choice_index: 0 };
    for _ in 0..40 { g.enqueue_action(on); }
    g.enqueue_action(off);
    g.enqueue_action(on);
    for _ in 0..40 { g.enqueue_action(pick); }
    let different = PlayerAction::SelectPerk { offer: 7, choice_index: 1 };
    g.enqueue_action(different);
    assert_eq!(g.actions.iter().map(|p| (p.id, p.action)).collect::<Vec<_>>(),
        [(1,on), (2,off), (3,on), (4,pick), (5,different)]);
}

#[test]
fn lan_snapshot_assembly_evicts_the_oldest_and_expires() {
    let (host, mut guest, _, _) = tests::pair(|_| {});
    let SessionMode::Host(host) = &host.mode else {
        unreachable!()
    };
    let guest_addr = host.peers[0].address;
    let SessionMode::Client(client) = &mut guest.mode else {
        unreachable!()
    };
    let credentials = client.credentials.unwrap();
    let first = client.last_sequence.unwrap() + 1;
    let now = Instant::now();
    let fragment = |sequence: u32| {
        let mut packet = [0; SNAPSHOT_DATAGRAM];
        packet[..4].copy_from_slice(&SNAPSHOT_MAGIC);
        packet[4..20].copy_from_slice(&credentials.room);
        packet[20..24].copy_from_slice(&credentials.epoch.to_be_bytes());
        packet[24..28].copy_from_slice(&sequence.to_be_bytes());
        packet[28..36].copy_from_slice(&credentials.generation.to_be_bytes());
        packet[38..40].copy_from_slice(&2u16.to_be_bytes());
        packet
    };
    for sequence in first..=first + MAX_PENDING_SNAPSHOTS as u32 {
        let received = now + Duration::from_millis(u64::from(sequence - first));
        host.link.send(guest_addr, &fragment(sequence));
        client.poll(received);
        assert!(client.latest_snapshot.is_none());
        assert!(client.pending_snapshots.len() <= MAX_PENDING_SNAPSHOTS);
    }
    assert_eq!(client.pending_snapshots.len(), MAX_PENDING_SNAPSHOTS);
    assert!(!client.pending_snapshots.contains_key(&first));
    let last_received = now + Duration::from_millis(MAX_PENDING_SNAPSHOTS as u64);
    host.link.send(guest_addr, &fragment(first));
    client.poll(last_received);
    assert!(!client.pending_snapshots.contains_key(&first));
    client.poll(last_received + SNAPSHOT_DEADLINE);
    assert!(client.pending_snapshots.is_empty());
}

#[cfg(feature = "iroh-net")]
#[test]
fn iroh_queue_overflow_recovers_a_fresh_base_and_replays_the_original_result() {
    use crate::ecs::systems::tick;
    use crate::network::iroh_link::{
        BASELINE_RX_QUEUE, BASELINE_TX_QUEUE, CONTROL_QUEUE, SNAPSHOT_QUEUE, TestQueues, new_secret,
    };

    fn host_state(driver: &mut UdpDriver) -> &mut HostState {
        let SessionMode::Host(host) = &mut driver.mode else {
            unreachable!()
        };
        host
    }
    fn guest_state(driver: &mut UdpDriver) -> &mut ClientState {
        let SessionMode::Client(guest) = &mut driver.mode else {
            unreachable!()
        };
        guest
    }
    fn queues(link: &Link) -> ([usize; 6], u64) {
        let Link::Iroh(link) = link else {
            unreachable!()
        };
        link.queues()
    }

    let host_id = new_secret().unwrap().public();
    let guest_id = new_secret().unwrap().public();
    let (host_link, mut host_route) = TestQueues::new(host_id, guest_id);
    let (guest_link, mut guest_route) = TestQueues::new(guest_id, host_id);
    let mut host = UdpDriver::new_host(Link::Iroh(host_link), None, None).unwrap();
    let mut guest = UdpDriver::new_client(
        Link::Iroh(guest_link),
        Address::Iroh(host_id),
        None,
        "Guest".into(),
        0,
    )
    .unwrap();
    let mut world = World::seeded(1043, true);
    let mut view = ClientProjection::default();
    let now = Instant::now();

    guest_state(&mut guest).poll(now);
    guest_route.forward_to(&host_route);
    for command in host_state(&mut host).poll(now) {
        crate::execute_command(&mut world, command);
    }
    host_route.forward_to(&guest_route);
    guest_state(&mut guest).poll(now);
    let slot = guest.assigned_player_id().unwrap();
    assert!(!world.boss_by_id(slot).unwrap().human_controlled);

    let h = host_state(&mut host);
    let Link::Iroh(link) = &h.link else {
        unreachable!()
    };
    for _ in 0..=CONTROL_QUEUE {
        link.send(guest_id, b"queued control");
    }
    for _ in 0..=SNAPSHOT_QUEUE {
        link.send(guest_id, &SNAPSHOT_MAGIC);
    }
    for _ in 0..BASELINE_TX_QUEUE {
        link.send_baseline(guest_id, b"old base", &[]);
    }
    world.simulation_tick = 40;
    h.publish(&world.replication_frame(), now);
    assert_eq!(
        queues(&h.link),
        (
            [0, 0, 0, CONTROL_QUEUE, SNAPSHOT_QUEUE, BASELINE_TX_QUEUE],
            3
        )
    );
    assert_eq!(h.sequence, 1);
    host_route.forward_to(&guest_route);
    let g = guest_state(&mut guest);
    assert_eq!(
        queues(&g.link),
        (
            [CONTROL_QUEUE, SNAPSHOT_QUEUE, BASELINE_RX_QUEUE, 0, 0, 0],
            6
        )
    );
    g.poll(now);
    assert_eq!(
        queues(&g.link).0[0..3],
        [0, CONTROL_QUEUE + SNAPSHOT_QUEUE - MAX_PACKETS_PER_POLL, 0]
    );
    assert!(g.latest_snapshot.is_none());
    assert!(!host_state(&mut host).peers[0].ready);

    world.simulation_tick = 41;
    let retry_base = now + Duration::from_millis(750);
    host_state(&mut host).publish(&world.replication_frame(), retry_base);
    host_route.forward_to(&guest_route);
    guest_state(&mut guest).poll(retry_base);
    assert_eq!(
        guest.present_guest(&mut view, retry_base),
        GuestUpdate::Baseline
    );
    assert_eq!(view.simulation_tick, 41);
    assert_eq!(guest_state(&mut guest).applied_sequence, Some(2));
    assert!(!host_state(&mut host).peers[0].ready);
    guest_state(&mut guest).poll(retry_base);
    guest_route.forward_to(&host_route);
    for command in host_state(&mut host).poll(retry_base) {
        crate::execute_command(&mut world, command);
    }
    assert!(world.boss_by_id(slot).unwrap().human_controlled);
    host_route.forward_to(&guest_route);

    let g = guest_state(&mut guest);
    let dash = PlayerAction::Dash { move_dir: ZERO, aim_dir: NetVec2 { x: 1.0, y: 0.0 } };
    g.enqueue_action(dash);
    for _ in 0..MAX_PENDING_ACTIONS {
        // Edge-triggered dash presses stay distinct even with identical vectors.
        g.enqueue_action(dash);
    }
    assert_eq!(g.actions.len(), MAX_PENDING_ACTIONS);
    assert_eq!(g.next_action, MAX_PENDING_ACTIONS as u64 + 1);
    g.poll(retry_base);
    guest_route.forward_to(&host_route);
    let commands = host_state(&mut host).poll(retry_base);
    assert!(matches!(commands.as_slice(), [Command::RemoteAction {
        player_id, action_id: 1, action
    }] if *player_id == slot && *action == dash));

    let Link::Iroh(link) = &host_state(&mut host).link else {
        unreachable!()
    };
    for _ in 0..CONTROL_QUEUE {
        link.send(guest_id, b"queued control");
    }
    let accepted = crate::apply_remote_action(&mut world, slot, 1, dash);
    assert!(accepted);
    host.finish_remote_action(slot, 1, accepted);
    assert_eq!(queues(&host_state(&mut host).link).1, 4);
    assert_eq!(
        tick::step_match(&mut world, None, |_| {}).unwrap().dashes,
        1
    );
    host_route.forward_to(&guest_route);
    guest_state(&mut guest).poll(retry_base);
    assert_eq!(guest_state(&mut guest).actions.front().unwrap().id, 1);

    let retry_action = retry_base + ACTION_RETRY;
    guest_state(&mut guest).poll(retry_action);
    guest_route.forward_to(&host_route);
    assert!(host_state(&mut host).poll(retry_action).is_empty());
    assert_eq!(host_state(&mut host).peers[0].last_result, Some((1, true)));
    host_route.forward_to(&guest_route);
    guest_state(&mut guest).poll(retry_action);
    assert_eq!(guest_state(&mut guest).actions.front().unwrap().id, 2);
    assert_eq!(
        guest_state(&mut guest).actions.len(),
        MAX_PENDING_ACTIONS - 1
    );
    assert_eq!(
        tick::step_match(&mut world, None, |_| {}).unwrap().dashes,
        0
    );
}
