//! Drive the window's network phases over loopback with separately scheduled frames.
use super::*;
use crate::ai::models::DirectorModel;
use crate::core::time::FrameTickAccumulator;
use crate::ecs::systems::tick::BossInput;
use crate::render::main_menu::GameRole;
use macroquad::prelude::Vec2;
use std::cell::Cell;

thread_local! {
    static FRAME_TIME: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub(super) fn now() -> Option<Instant> {
    FRAME_TIME.get()
}

pub(super) struct FrameClock(Option<Instant>);

impl FrameClock {
    pub(super) fn start(at: Instant) -> Self {
        Self(FRAME_TIME.replace(Some(at)))
    }
}

impl Drop for FrameClock {
    fn drop(&mut self) {
        FRAME_TIME.set(self.0);
    }
}

const PROBE_AT: Duration = Duration::from_secs(4);

fn micros(time: Duration) -> u64 {
    time.as_micros() as u64
}

#[derive(Clone, Copy, Serialize)]
struct FrameRate {
    fps: u32,
    stall_ms: u64,
}

impl FrameRate {
    fn period(self) -> Duration {
        Duration::from_nanos(1_000_000_000u64.div_ceil(u64::from(self.fps)))
    }

    fn stall(self) -> Duration {
        Duration::from_millis(self.stall_ms)
    }
}

struct Frames {
    rate: FrameRate,
    previous: Duration,
    next: Duration,
    first_after_probe: Option<Duration>,
    max_gap: Duration,
}

impl Frames {
    fn new(rate: FrameRate) -> Self {
        Self {
            rate,
            previous: Duration::ZERO,
            next: Duration::ZERO,
            first_after_probe: None,
            max_gap: Duration::ZERO,
        }
    }

    fn step(&mut self) -> Duration {
        let at = self.next;
        let elapsed = at - self.previous;
        self.previous = at;
        self.next += self.rate.period();
        if at < PROBE_AT && self.next >= PROBE_AT {
            self.next += self.rate.stall();
        }
        if at >= PROBE_AT {
            self.first_after_probe.get_or_insert(at);
        }
        self.max_gap = self.max_gap.max(elapsed);
        elapsed
    }
}

#[derive(Serialize)]
struct TickStamp {
    at_us: u64,
    tick: u32,
}

#[derive(Serialize)]
struct BaselineStamp {
    at_us: u64,
    slot: PlayerId,
    generation: u64,
    sequence: u32,
    tick: u32,
}

#[derive(Default, Serialize)]
struct DashTrace {
    queued_us: Option<u64>,
    sent_us: Option<u64>,
    accepted: Option<TickStamp>,
    applied: Option<TickStamp>,
}

#[derive(Default, Serialize)]
struct Trace {
    input_sent_us: Vec<u64>,
    snapshots_sent: Vec<TickStamp>,
    baselines_projected: Vec<BaselineStamp>,
    baselines_confirmed_us: Vec<u64>,
    skipped_snapshot_sequences: u32,
    max_host_ticks_per_frame: u32,
    first_new_tick_after_stall_us: Option<u64>,
    dash: DashTrace,
}

fn run(host_rate: FrameRate, guest_rate: FrameRate) -> Trace {
    let base = Instant::now();
    let _clock = FrameClock::start(base);
    let mut host = UdpDriver::host("127.0.0.1:0").unwrap();
    let mut guest = UdpDriver::client(host.host_local_addr().unwrap(), "Guest".into(), 0).unwrap();
    host.independent = true;
    guest.independent = true;
    let mut next_service = Duration::ZERO;
    let mut host_frames = Frames::new(host_rate);
    let mut guest_frames = Frames::new(guest_rate);
    let mut world = World::seeded(0x1041, true);
    let mut view = ClientProjection::default();
    let mut accumulator = FrameTickAccumulator::default();
    let mut host_batch = Vec::new();
    let mut guest_batch = Vec::new();
    let mut paused = false;
    let mut local_input = BossInput {
        movement: Vec2::ZERO,
        aim: Vec2::ZERO,
        dash: false,
    };
    let model = DirectorModel::default();
    let mut trace = Trace::default();
    let mut confirmed_generation = None;
    let mut pre_stall_tick = 0;
    let end = PROBE_AT + host_rate.stall().max(guest_rate.stall()) + Duration::from_secs(6);

    loop {
        let at = host_frames.next.min(guest_frames.next).min(next_service);
        if at > end {
            break;
        }
        FRAME_TIME.set(Some(base + at));
        let at_us = micros(at);
        if at == next_service {
            next_service += window_service::SERVICE_PERIOD;
            let SessionMode::Host(server) = &host.mode else {
                unreachable!()
            };
            let sequence_before = server.sequence;
            host.service_network(base + at);
            let SessionMode::Host(server) = &host.mode else {
                unreachable!()
            };
            if server.sequence != sequence_before {
                let sample = server.peers[0].prepared.as_ref().unwrap();
                trace.snapshots_sent.push(TickStamp {
                    at_us,
                    tick: sample.simulation_tick,
                });
            }
            let SessionMode::Client(client) = &guest.mode else {
                unreachable!()
            };
            let input_before = client.input_seq;
            guest.service_network(base + at);
            let SessionMode::Client(client) = &guest.mode else {
                unreachable!()
            };
            if client.input_seq > input_before {
                trace.input_sent_us.push(at_us);
            }
            if trace.dash.sent_us.is_none()
                && client
                    .actions
                    .front()
                    .is_some_and(|action| action.sent.is_some())
            {
                trace.dash.sent_us = Some(at_us);
            }
        }
        if at == host_frames.next {
            let elapsed = host_frames.step();
            let tick_before = world.simulation_tick;
            let is_running = !paused
                && !world.is_network_paused
                && !crate::ecs::systems::tick::match_finished(&world);
            if !is_running {
                crate::apply_pending_frame_commands(
                    &mut world,
                    &mut host,
                    &mut paused,
                    &mut host_batch,
                );
            }
            if is_running && !paused && !world.is_network_paused {
                crate::advance_runtime_frame(
                    &mut world,
                    &mut accumulator,
                    elapsed.as_secs_f32(),
                    GameRole::Director,
                    &model,
                    &mut local_input,
                    |world| {
                        crate::apply_pending_frame_commands(
                            world,
                            &mut host,
                            &mut paused,
                            &mut host_batch,
                        );
                        let SessionMode::Host(server) = &host.mode else {
                            unreachable!()
                        };
                        if let Some(peer) = server.peers.first().filter(|peer| peer.ready) {
                            let boss = world.boss_by_id(peer.id).unwrap();
                            assert!(boss.human_controlled);
                            if confirmed_generation != Some(peer.generation) {
                                let baseline = trace
                                    .baselines_projected
                                    .last()
                                    .expect("guest must project before confirmation");
                                assert_eq!(
                                    (peer.id, peer.generation),
                                    (baseline.slot, baseline.generation)
                                );
                                assert!(at_us > baseline.at_us);
                                trace.baselines_confirmed_us.push(at_us);
                                confirmed_generation = Some(peer.generation);
                            }
                            if let Some(dash) = boss.accepted_remote_dash
                                && trace.dash.accepted.is_none()
                            {
                                assert_eq!(dash.action_id, 1);
                                trace.dash.accepted = Some(TickStamp {
                                    at_us,
                                    tick: world.simulation_tick,
                                });
                            }
                        }
                    },
                    |world, tick| {
                        if tick.dashes > 0 {
                            assert_eq!(tick.dashes, 1);
                            assert!(trace.dash.applied.is_none(), "dash applied twice");
                            trace.dash.applied = Some(TickStamp {
                                at_us,
                                tick: world.simulation_tick,
                            });
                        }
                    },
                );
            } else {
                accumulator.reset();
            }
            trace.max_host_ticks_per_frame = trace
                .max_host_ticks_per_frame
                .max(world.simulation_tick - tick_before);
            if at < PROBE_AT {
                pre_stall_tick = world.simulation_tick;
            }
            host.publish_snapshot(&world.replication_frame());
        }
        if at == guest_frames.next {
            guest_frames.step();
            let SessionMode::Client(client) = &guest.mode else {
                unreachable!()
            };
            let applied_before = client.applied_sequence;
            let update = guest.service_guest_frame(&mut view, &mut guest_batch);
            let SessionMode::Client(client) = &guest.mode else {
                unreachable!()
            };
            if update != GuestUpdate::Unchanged {
                let sequence = client.applied_sequence.unwrap();
                assert_eq!(
                    view.simulation_tick,
                    trace.snapshots_sent[(sequence - 1) as usize].tick
                );
                if (host_rate.stall_ms > 0 || guest_rate.stall_ms > 0)
                    && host_frames.first_after_probe.is_some()
                    && guest_frames.first_after_probe.is_some()
                    && view.simulation_tick > pre_stall_tick
                {
                    trace.first_new_tick_after_stall_us.get_or_insert(at_us);
                }
                if update == GuestUpdate::Baseline {
                    let credentials = client.credentials.unwrap();
                    let baseline = BaselineStamp {
                        at_us,
                        slot: client.player_id.unwrap(),
                        generation: credentials.generation,
                        sequence,
                        tick: view.simulation_tick,
                    };
                    if let Some(previous) = trace.baselines_projected.last() {
                        assert_eq!(baseline.slot, previous.slot);
                        assert!(baseline.generation > previous.generation);
                        assert!(
                            baseline.sequence > previous.sequence && baseline.tick > previous.tick
                        );
                    }
                    trace.baselines_projected.push(baseline);
                } else {
                    trace.skipped_snapshot_sequences += sequence - applied_before.unwrap() - 1;
                }
            }
            if view.ready() && guest.is_network_connected() {
                let dash_pressed = at >= PROBE_AT && trace.dash.queued_us.is_none();
                if dash_pressed {
                    trace.dash.queued_us = Some(at_us);
                }
                guest.send_command(Command::BossInput {
                    player_id: guest.assigned_player_id().unwrap(),
                    move_dir: Vec2::X.into(),
                    aim_dir: Vec2::X.into(),
                    dash_pressed,
                });
            }
        }
    }

    assert_eq!(host_frames.max_gap, host_rate.period() + host_rate.stall());
    assert_eq!(
        guest_frames.max_gap,
        guest_rate.period() + guest_rate.stall()
    );
    assert!(!trace.baselines_projected.is_empty());
    assert_eq!(
        trace.baselines_confirmed_us.len(),
        trace.baselines_projected.len()
    );
    assert!(!trace.input_sent_us.is_empty() && !trace.snapshots_sent.is_empty());
    let queued = trace.dash.queued_us.expect("dash queued");
    let sent = trace.dash.sent_us.expect("dash sent");
    let accepted = trace.dash.accepted.as_ref().expect("dash accepted");
    let applied = trace.dash.applied.as_ref().expect("dash applied");
    assert!(queued < sent && sent <= accepted.at_us && accepted.at_us <= applied.at_us);
    assert_eq!(applied.tick, accepted.tick + 1);

    println!(
        "frame_timing_config {}",
        serde_json::json!({
            "host": host_rate, "guest": guest_rate, "probe_at_us": micros(PROBE_AT),
            "host_first_frame_after_probe_us": micros(host_frames.first_after_probe.unwrap()),
            "guest_first_frame_after_probe_us": micros(guest_frames.first_after_probe.unwrap()),
            "input_target_us": micros(INPUT_INTERVAL), "snapshot_target_us": micros(SNAPSHOT_INTERVAL),
        })
    );
    println!(
        "frame_timing_trace {}",
        serde_json::to_string(&trace).unwrap()
    );
    trace
}

#[test]
fn lan_frame_timing_matches_window_service_order() {
    let fast = FrameRate {
        fps: 60,
        stall_ms: 0,
    };
    let slow = FrameRate {
        fps: 7,
        stall_ms: 4200,
    };
    for (host, guest) in [(fast, slow), (slow, fast)] {
        let trace = run(host, guest);
        assert_eq!(trace.baselines_projected.len(), 1);
        for stamps in trace.input_sent_us.windows(2) {
            assert_eq!(stamps[1] - stamps[0], micros(INPUT_INTERVAL));
        }
        for stamps in trace.snapshots_sent.windows(2) {
            assert_eq!(stamps[1].at_us - stamps[0].at_us, micros(SNAPSHOT_INTERVAL));
        }
        if host.stall_ms > 0 {
            let during: Vec<_> = trace
                .snapshots_sent
                .iter()
                .filter(|s| (micros(PROBE_AT)..micros(PROBE_AT + host.stall())).contains(&s.at_us))
                .collect();
            assert!(during.len() >= 40);
            assert!(during.iter().all(|s| s.tick == during[0].tick));
            assert_eq!(trace.max_host_ticks_per_frame, 4);
        } else {
            assert!(trace.skipped_snapshot_sequences >= 40);
        }
    }
}

#[test]
#[ignore = "run explicitly to record a configurable frame timing trace"]
fn production_lan_frame_timing() {
    fn setting(name: &str, default: u64, range: std::ops::RangeInclusive<u64>) -> u64 {
        let value = match std::env::var(name) {
            Ok(value) => value
                .parse()
                .unwrap_or_else(|_| panic!("{name} must be an integer")),
            Err(std::env::VarError::NotPresent) => default,
            Err(error) => panic!("{name}: {error}"),
        };
        assert!(range.contains(&value), "{name} must be in {range:?}");
        value
    }

    run(
        FrameRate {
            fps: setting("ANTI_VS_NET_HOST_FPS", 60, 1..=240) as u32,
            stall_ms: setting("ANTI_VS_NET_HOST_STALL_MS", 0, 0..=10_000),
        },
        FrameRate {
            fps: setting("ANTI_VS_NET_GUEST_FPS", 60, 1..=240) as u32,
            stall_ms: setting("ANTI_VS_NET_GUEST_STALL_MS", 0, 0..=10_000),
        },
    );
}
