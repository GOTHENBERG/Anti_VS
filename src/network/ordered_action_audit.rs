//! Compare action transports using the same release session and authority.
use super::*;
use crate::ecs::components::inventory::PerkChoice;
use crate::network::iroh_link::IrohLink;
use crate::network::iroh_link::ordered_action_link::{
    ACTION, Audit, CONFIRM_SNAPSHOT, INPUT, RESULT,
};
use macroquad::prelude::Vec2;
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;

const SLOT: u8 = PRIMARY_BOSS_ID;
const CONFIRMATION_BUDGET: Duration = Duration::from_secs(5);

struct Match {
    host: UdpDriver,
    guest: UdpDriver,
    world: World,
    view: ClientProjection,
    host_audit: Arc<Audit>,
    guest_audit: Arc<Audit>,
    started: Instant,
    applied: Vec<(u64, bool, u64)>,
    confirmed: Vec<(u64, u64)>,
    hold_action: bool,
    dispatched: Option<Command>,
    draw: bool,
    next_tick: Instant,
    dashes: usize,
}

impl Match {
    fn connect(ordered: bool) -> Self {
        let (host, guest, address) = IrohLink::test_pair(false, |host, guest| {
            if ordered {
                host.ordered_audit().enable();
                guest.ordered_audit().enable();
            }
        })
        .unwrap();
        let host_audit = host.ordered_audit();
        let guest_audit = guest.ordered_audit();
        let mut fixture = Self {
            host: UdpDriver::new_host(Link::Iroh(host), None, None).unwrap(),
            guest: UdpDriver::new_client(
                Link::Iroh(guest),
                Address::Iroh(address),
                None,
                "Audit".into(),
                0,
            )
            .unwrap(),
            world: World::seeded(123, true),
            view: ClientProjection::default(),
            host_audit,
            guest_audit,
            started: Instant::now(),
            applied: Vec::new(),
            confirmed: Vec::new(),
            hold_action: false,
            dispatched: None,
            draw: true,
            next_tick: Instant::now(),
            dashes: 0,
        };
        fixture.until("direct path and confirmed baseline", |m| {
            let client = m.client();
            let (Link::Iroh(link), Address::Iroh(address)) = (&client.link, client.host) else {
                unreachable!()
            };
            m.ready() && link.route(address) == "direct"
        });
        fixture
    }

    fn client(&self) -> &ClientState {
        let SessionMode::Client(client) = &self.guest.mode else {
            unreachable!()
        };
        client
    }

    fn server(&self) -> &HostState {
        let SessionMode::Host(server) = &self.host.mode else {
            unreachable!()
        };
        server
    }

    fn ready(&self) -> bool {
        self.server().peers.first().is_some_and(|peer| peer.ready)
    }

    fn ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    fn apply(&mut self, command: Command) {
        if let Command::RemoteAction {
            player_id,
            action_id,
            action,
        } = command
        {
            assert_eq!(player_id, SLOT);
            let accepted =
                crate::apply_remote_action(&mut self.world, player_id, action_id, action);
            self.host
                .finish_remote_action(player_id, action_id, accepted);
            self.applied.push((action_id, accepted, self.ms()));
        } else {
            crate::execute_command(&mut self.world, command);
        }
    }

    fn service(&mut self) {
        let before = self.client().actions.front().map(|a| a.id);
        let now = Instant::now();
        let SessionMode::Client(client) = &mut self.guest.mode else {
            unreachable!()
        };
        client.poll(now);
        if let Some(id) =
            before.filter(|id| self.client().actions.front().is_none_or(|a| a.id != *id))
        {
            self.confirmed.push((id, self.ms()));
        }
        if self.draw {
            self.guest.present_guest(&mut self.view, now);
        }
        let SessionMode::Host(server) = &mut self.host.mode else {
            unreachable!()
        };
        for command in server.poll(now) {
            if self.hold_action && matches!(command, Command::RemoteAction { .. }) {
                assert!(self.dispatched.replace(command).is_none());
            } else {
                self.apply(command);
            }
        }
        if now >= self.next_tick {
            self.next_tick = now + Duration::from_millis(50);
            if let Some(report) =
                crate::ecs::systems::tick::step_match(&mut self.world, None, |_| {})
            {
                self.dashes += report.dashes;
            }
        }
        let SessionMode::Host(server) = &mut self.host.mode else {
            unreachable!()
        };
        server.publish(&self.world.replication_frame(), now);
        thread::sleep(Duration::from_millis(2));
    }

    fn until(&mut self, label: &str, condition: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + CONFIRMATION_BUDGET;
        while !condition(self) {
            assert!(
                Instant::now() < deadline,
                "{label}: applied={:?} confirmed={:?}",
                self.applied,
                self.confirmed
            );
            self.service();
        }
    }

    fn reset_batch(&mut self) {
        self.applied.clear();
        self.confirmed.clear();
        self.started = Instant::now();
    }

    fn queue(&mut self, command: Command) {
        self.guest.send_command(command);
    }

    fn pause(&mut self, paused: bool) {
        self.queue(Command::TogglePause {
            player_id: SLOT,
            paused,
        });
    }

    fn upgrade(&mut self, choice_index: u8) {
        self.queue(Command::SelectPerk {
            player_id: SLOT,
            choice_index,
        });
    }

    fn offer(&mut self) {
        let boss = self.world.bosses.row_mut(0);
        *boss.perk_offer_id += 1;
        *boss.pending_level_ups = 1;
        *boss.level_up_options = Some(vec![PerkChoice::LimitBreakPredatorSpeed; 3]);
        let stamp = crate::network::snapshot::perk_offer_stamp(&self.world, SLOT).unwrap();
        self.until("guest sees perk offer", |m| {
            m.client().local_offer == Some(stamp)
        });
    }

    fn assert_batch(&mut self, id: u64, expected: &[bool]) {
        self.until("all queued action results", |m| {
            m.client().actions.is_empty()
        });
        assert_eq!(
            self.applied
                .iter()
                .map(|&(id, accepted, _)| (id, accepted))
                .collect::<Vec<_>>(),
            expected
                .iter()
                .copied()
                .zip(id..)
                .map(|(ok, id)| (id, ok))
                .collect::<Vec<_>>()
        );
        assert!(
            self.confirmed
                .iter()
                .map(|&(id, _)| id)
                .eq(id..id + expected.len() as u64)
        );
        for audit in [&self.host_audit, &self.guest_audit] {
            assert_eq!(audit.queue_drops.load(Ordering::Relaxed), 0);
        }
    }
}

#[test]
#[ignore = "direct iroh timing and controlled action faults, run with --nocapture"]
fn action12_channel_latency() {
    assert_eq!(session_version(), PROTOCOL_VERSION);
    for ordered in [false, true] {
        let mut m = Match::connect(ordered);
        for (scene, lost_action, lost_result, delay) in [
            ("plain", 0, 0, 0),
            ("action", 1, 0, 60),
            ("result", 0, 1, 60),
            ("burst", 3, 3, 280),
        ] {
            for _ in 0..12 {
                m.offer();
                let id = m.client().next_action;
                let speed = m.world.bosses.boss_inventory[0].bonus_move_speed_multiplier;
                m.guest_audit.fault(
                    ACTION,
                    if ordered {
                        lost_action.min(1)
                    } else {
                        lost_action
                    },
                    delay,
                );
                m.host_audit.fault(
                    RESULT,
                    if ordered {
                        lost_result.min(1)
                    } else {
                        lost_result
                    },
                    delay,
                );
                m.reset_batch();
                m.pause(true);
                m.upgrade(0);
                m.pause(false);
                assert_eq!(m.client().actions.len(), 3);
                m.assert_batch(id, &[true, true, true]);
                assert!(!m.world.is_network_paused);
                assert_eq!(
                    m.world.bosses.boss_inventory[0].bonus_move_speed_multiplier,
                    speed + 0.08
                );
                assert_eq!(
                    m.guest_audit.hits.load(Ordering::Relaxed),
                    if ordered {
                        lost_action.min(1)
                    } else {
                        lost_action
                    }
                );
                assert_eq!(
                    m.host_audit.hits.load(Ordering::Relaxed),
                    if ordered {
                        lost_result.min(1)
                    } else {
                        lost_result
                    }
                );
                println!(
                    "action12={}",
                    json!({
                        "ordered":ordered,"scene":scene,"apply_ms":m.applied.iter().map(|row| row.2).collect::<Vec<_>>(),
                        "confirm_ms":m.confirmed.iter().map(|row| row.1).collect::<Vec<_>>(),
                    })
                );
            }
        }
    }
}

#[test]
#[ignore = "switch live QUIC connections at three action boundaries, run with --nocapture"]
fn action12_reconnect() {
    assert_eq!(session_version(), PROTOCOL_VERSION);
    for ordered in [false, true] {
        for cut in ["before_dispatch", "before_execution", "before_result"] {
            for accepted in [true, false] {
                let mut m = Match::connect(ordered);
                if !accepted {
                    m.offer();
                }
                let old = m.client().credentials.unwrap();
                let id = m.client().next_action;
                let (audit, prefix) = if cut == "before_result" {
                    (m.host_audit.clone(), RESULT)
                } else {
                    (m.guest_audit.clone(), ACTION)
                };
                if cut == "before_execution" {
                    m.hold_action = true;
                } else {
                    audit.fault(prefix, 64, 30_000);
                }
                m.reset_batch();
                if accepted {
                    m.pause(true);
                } else {
                    m.upgrade(u8::MAX);
                }
                m.pause(false);
                assert_eq!(m.client().actions.len(), 2);
                m.until(cut, |m| {
                    m.dispatched.is_some() || audit.hits.load(Ordering::Relaxed) > 0
                });
                assert_eq!(m.applied.len(), usize::from(cut == "before_result"));
                assert!(m.confirmed.is_empty());
                let Link::Iroh(link) = &m.client().link else {
                    unreachable!()
                };
                link.close_connection();
                let cut_ms = m.ms();
                m.draw = false;
                m.until("new generation baseline downloaded", |m| {
                    m.client()
                        .credentials
                        .is_some_and(|c| c.generation > old.generation)
                        && m.client().latest_snapshot.is_some()
                });
                let new = m.client().credentials.unwrap();
                assert_eq!(
                    (new.room, new.epoch, new.resume),
                    (old.room, old.epoch, old.resume)
                );
                assert_eq!(m.guest.assigned_player_id(), Some(SLOT));
                audit.fault(prefix, 0, 0);
                let guard_until = m.ms() + 250;
                m.until("wait with unprojected baseline", |m| m.ms() >= guard_until);
                assert!(!m.ready() && m.client().applied_sequence.is_none());
                assert_eq!(m.applied.len(), usize::from(cut == "before_result"));
                assert!(m.confirmed.is_empty());
                m.guest_audit.fault(CONFIRM_SNAPSHOT, 1, 0);
                m.draw = true;
                m.until("first baseline ACK dropped", |m| {
                    m.guest_audit.hits.load(Ordering::Relaxed) == 1
                });
                assert!(!m.ready());
                assert_eq!(m.applied.len(), usize::from(cut == "before_result"));
                m.until("new baseline confirmed", Match::ready);
                if let Some(dispatched) = m.dispatched.take() {
                    m.apply(dispatched);
                    m.hold_action = false;
                }
                m.assert_batch(id, &[accepted, true]);
                let SessionMode::Client(client) = &mut m.guest.mode else {
                    unreachable!()
                };
                client.monitor.request_sample();
                m.guest.record_diagnostics(Instant::now());
                assert_eq!(
                    m.guest.network_label().contains("Хост отклонил действие"),
                    !accepted
                );
                assert!(!m.world.is_network_paused);
                println!(
                    "action12_reconnect={}",
                    json!({
                        "ordered":ordered,"cut":cut,"accepted":accepted,
                        "recovered_ms":m.confirmed.last().unwrap().1 - cut_ms,
                    })
                );
            }
        }
    }
}

#[test]
#[ignore = "check independent loss of dash direction on each action channel"]
fn action12_dash_direction() {
    for ordered in [false, true] {
        for blocked in [false, true] {
            let mut m = Match::connect(ordered);
            let input = |aim: Vec2, dash_pressed| Command::BossInput {
                player_id: SLOT,
                move_dir: ZERO,
                aim_dir: aim.into(),
                dash_pressed,
            };
            m.queue(input(Vec2::Y, false));
            m.until("old aim at authority", |m| {
                m.world.bosses.input_aim_dir[0] == Vec2::Y
            });
            if blocked {
                m.guest_audit.fault(INPUT, 64, 0);
                m.queue(input(Vec2::X, false));
                m.until("new aim datagram lost", |m| {
                    m.guest_audit.hits.load(Ordering::Relaxed) > 0
                });
                assert_eq!(m.world.bosses.input_aim_dir[0], Vec2::Y);
            }
            let origin = m.world.bosses.boss_pos[0];
            let id = m.client().next_action;
            m.reset_batch();
            m.queue(input(Vec2::X, true));
            m.assert_batch(id, &[true]);
            m.until("authoritative dash", |m| m.dashes > 0);
            let delta = m.world.bosses.boss_pos[0] - origin;
            if blocked {
                assert_eq!(m.world.bosses.input_aim_dir[0], Vec2::Y);
            }
            assert!((delta.x - 180.).abs() < 0.01 && delta.y.abs() < 0.01);
            assert_eq!(m.dashes, 1);
            println!(
                "action12_dash={}",
                json!({"ordered":ordered,"blocked_input":blocked,"dx":delta.x,"dy":delta.y})
            );
        }
    }
}
