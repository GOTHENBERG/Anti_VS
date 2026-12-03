use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};

pub(super) const SERVICE_PERIOD: Duration = Duration::from_millis(5);

pub(crate) struct WindowNetwork {
    driver: Arc<Mutex<UdpDriver>>,
    worker: Option<(Arc<AtomicBool>, JoinHandle<()>)>,
    client: bool,
    invitation: Option<String>,
}

impl WindowNetwork {
    pub(crate) fn start(mut driver: UdpDriver) -> io::Result<Self> {
        driver.independent = driver.is_networked();
        let online = driver.independent;
        let client = driver.is_network_client();
        let invitation = driver.invitation_code().map(str::to_owned);
        let driver = Arc::new(Mutex::new(driver));
        let worker = if online {
            let session = Arc::clone(&driver);
            let stop = Arc::new(AtomicBool::new(false));
            let stopped = Arc::clone(&stop);
            let handle = thread::Builder::new()
                .name("network-session".into())
                .spawn(move || {
                    let mut next = Instant::now();
                    while !stopped.load(Ordering::Acquire) {
                        {
                            let mut driver = session.lock().unwrap();
                            driver.service_network(Instant::now());
                        }
                        next += SERVICE_PERIOD;
                        let now = Instant::now();
                        if next < now {
                            next = now + SERVICE_PERIOD;
                        }
                        thread::sleep(next.saturating_duration_since(now));
                    }
                })?;
            Some((stop, handle))
        } else {
            None
        };
        Ok(Self {
            driver,
            worker,
            client,
            invitation,
        })
    }

    pub(crate) fn local() -> Self {
        Self::start(UdpDriver::local()).expect("local session needs no worker")
    }
    pub(crate) fn lock(&self) -> MutexGuard<'_, UdpDriver> {
        self.driver.lock().unwrap()
    }
    pub(crate) fn is_network_client(&self) -> bool {
        self.client
    }
    pub(crate) fn is_networked(&self) -> bool {
        self.worker.is_some()
    }
    pub(crate) fn send_command(&self, command: Command) {
        self.lock().send_command(command);
    }
    pub(crate) fn assigned_player_id(&self) -> Option<PlayerId> {
        self.lock().assigned_player_id()
    }
    pub(crate) fn invitation_code(&self) -> Option<&str> {
        self.invitation.as_deref()
    }
}

impl Drop for WindowNetwork {
    fn drop(&mut self) {
        if let Some((stop, handle)) = self.worker.take() {
            stop.store(true, Ordering::Release);
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::systems::tick;
    use macroquad::prelude::Vec2;

    fn wait_until(mut condition: impl FnMut() -> bool) {
        let start = Instant::now();
        while !condition() {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "LAN service deadline"
            );
            thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn worker_keeps_time_and_replays_the_result_after_a_stalled_frame() {
        let raw = UdpDriver::host("127.0.0.1:0").unwrap();
        let addr = raw.host_local_addr().unwrap();
        let host = WindowNetwork::start(raw).unwrap();
        let guest =
            WindowNetwork::start(UdpDriver::client(addr, "Guest".into(), 0).unwrap()).unwrap();
        let mut world = World::seeded(1042, true);
        let mut view = ClientProjection::default();
        let mut paused = false;
        let mut batch = Vec::new();

        wait_until(|| {
            let mut h = host.lock();
            crate::apply_pending_frame_commands(&mut world, &mut *h, &mut paused, &mut batch);
            h.publish_snapshot(&world.replication_frame());
            drop(h);
            guest.lock().service_guest_frame(&mut view, &mut batch);
            view.ready() && world.bosses[0].human_controlled
        });
        let slot = guest.assigned_player_id().unwrap();
        let input = |direction: Vec2, dash_pressed| Command::BossInput {
            player_id: slot,
            move_dir: direction.into(),
            aim_dir: direction.into(),
            dash_pressed,
        };
        {
            let mut g = guest.lock();
            g.send_command(input(Vec2::X, true));
            g.send_command(input(-Vec2::X, false));
        }

        // Neither window services a frame. Observe delivery from both worker threads.
        let mut inputs = Vec::new();
        let mut snapshots = Vec::new();
        wait_until(|| {
            let g = guest.lock();
            let SessionMode::Client(client) = &g.mode else {
                unreachable!()
            };
            if let Some(t) = client.last_snapshot_received
                && snapshots.last() != Some(&t)
            {
                snapshots.push(t);
            }
            drop(g);
            let h = host.lock();
            let SessionMode::Host(server) = &h.mode else {
                unreachable!()
            };
            let peer = &server.peers[0];
            if let Some(t) = peer.last_input
                && inputs.last() != Some(&t)
            {
                inputs.push(t);
            }
            inputs.len() >= 10
                && snapshots.len() >= 5
                && peer.next_input.is_some_and(|i| i.move_dir.x == 0.0)
        });
        for (name, stamps) in [("input", inputs), ("snapshot", snapshots)] {
            let gaps: Vec<_> = stamps
                .windows(2)
                .map(|w| (w[1] - w[0]).as_micros())
                .collect();
            println!("worker_{name}_arrival_gaps_us={gaps:?}");
        }

        let cutover_at = Instant::now();
        let old_generation = {
            // Drop the receive socket before the host emits its result. The next
            // Hello reattaches this slot while action 1 is still pending on the guest.
            let mut g = guest.lock();
            let SessionMode::Client(client) = &mut g.mode else {
                unreachable!()
            };
            let old = client.credentials.unwrap().generation;
            let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
            socket.set_nonblocking(true).unwrap();
            client.link = Link::Udp(socket);
            client.last_hello = Instant::now() - Duration::from_secs(2);
            crate::apply_pending_frame_commands(
                &mut world,
                &mut *host.lock(),
                &mut paused,
                &mut batch,
            );
            let boss = world.boss_by_id(slot).unwrap();
            assert_eq!(boss.accepted_remote_dash.unwrap().input.movement, Vec2::X);
            assert_eq!(boss.input_move_dir, Vec2::ZERO);
            assert_eq!(
                tick::step_match(&mut world, None, |_| {}).unwrap().dashes,
                1
            );
            old
        };

        wait_until(|| {
            let h = host.lock();
            let SessionMode::Host(server) = &h.mode else {
                unreachable!()
            };
            let peer = &server.peers[0];
            peer.generation > old_generation && !peer.ready && peer.prepared.is_none()
        });
        {
            let mut h = host.lock();
            crate::apply_pending_frame_commands(&mut world, &mut *h, &mut paused, &mut batch);
            assert!(!world.boss_by_id(slot).unwrap().human_controlled);
            h.publish_snapshot(&world.replication_frame());
        }
        wait_until(|| {
            let g = guest.lock();
            let SessionMode::Client(client) = &g.mode else {
                unreachable!()
            };
            client.credentials.unwrap().generation > old_generation
                && client.latest_snapshot.is_some()
        });
        let projected_after = {
            let h = host.lock();
            let SessionMode::Host(server) = &h.mode else {
                unreachable!()
            };
            let peer = &server.peers[0];
            assert_eq!(peer.id, slot);
            assert!(!peer.ready);
            assert_eq!(peer.last_result, Some((1, true)));
            let generation = peer.generation;
            drop(h);

            let mut g = guest.lock();
            // Service one more network pass while the guest window is still stalled.
            g.service_network(Instant::now());
            let SessionMode::Client(client) = &g.mode else {
                unreachable!()
            };
            assert_eq!(client.player_id, Some(slot));
            assert_eq!(client.credentials.unwrap().generation, generation);
            assert!(client.applied_sequence.is_none());
            let action = client.actions.front().unwrap();
            println!(
                "worker_before_projection slot={slot} generation={generation} host_ready=false guest_action={} retry_sent={}",
                action.id,
                action.sent.is_some()
            );
            assert_eq!(action.id, 1);
            assert!(
                action.sent.is_none(),
                "retry spent before baseline projection"
            );
            assert_eq!(
                g.service_guest_frame(&mut view, &mut batch),
                GuestUpdate::Baseline
            );
            cutover_at.elapsed()
        };
        assert_eq!(view.simulation_tick, world.simulation_tick);
        wait_until(|| {
            crate::apply_pending_frame_commands(
                &mut world,
                &mut *host.lock(),
                &mut paused,
                &mut batch,
            );
            let g = guest.lock();
            let SessionMode::Client(client) = &g.mode else {
                unreachable!()
            };
            client.actions.is_empty() && world.boss_by_id(slot).unwrap().human_controlled
        });
        assert_eq!(
            tick::step_match(&mut world, None, |_| {}).unwrap().dashes,
            0
        );
        let h = host.lock();
        let SessionMode::Host(server) = &h.mode else {
            unreachable!()
        };
        assert_eq!(server.peers[0].last_result, Some((1, true)));
        println!(
            "worker_reconnect_projected_us={} ready_and_result_us={}",
            projected_after.as_micros(),
            cutover_at.elapsed().as_micros()
        );
    }
}
