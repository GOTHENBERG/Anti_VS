#[cfg(test)]
use crate::ecs::world::World;
use super::SNAPSHOT_INTERVAL;
use super::client_projection::ClientProjection;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::ecs::world::{MAX_BOSSES, PRIMARY_BOSS_ID, PlayerId, ReplicationFrame, valid_boss_id};
use crate::network::driver::NetworkDriver;
use crate::network::snapshot::{SnapshotBuilder, SnapshotDetail, WorldSnapshot};
use crate::network::snapshot_codec::{MAX_SNAPSHOT_BYTES, SnapshotDecoder, SnapshotEncoder};
use crate::protocol::commands::{Command, MatchOutcome, NetVec2, PlayerAction};

#[path = "diagnostics.rs"]
mod diagnostics;
use diagnostics::{Flow, Monitor, Probe};

#[path = "window_service.rs"]
mod window_service;
pub(crate) use window_service::WindowNetwork;

fn session_now() -> Instant {
    #[cfg(test)]
    if let Some(now) = frame_timing::now() {
        return now;
    }
    Instant::now()
}

#[cfg(feature = "audit12")]
#[path = "replication_audit.rs"]
pub(crate) mod replication_audit;
const PROTOCOL_VERSION: u16 = 7;
fn session_version() -> u16 {
    #[cfg(feature = "audit12")]
    if replication_audit::delta_enabled() { return 8; }
    PROTOCOL_VERSION
}
const INPUT_INTERVAL: Duration = Duration::from_millis(50);
const INPUT_TIMEOUT: Duration = Duration::from_millis(350);
const ACTION_RETRY: Duration = Duration::from_millis(120);
const CLIENT_TIMEOUT: Duration = Duration::from_secs(12);
const SLOT_RESERVATION: Duration = Duration::from_secs(60);
const SNAPSHOT_STALE: Duration = Duration::from_secs(3);
const SNAPSHOT_DEADLINE: Duration = Duration::from_secs(1);
const MAX_PACKETS_PER_POLL: usize = 256;
const MAX_PENDING_ACTIONS: usize = 16;
const MAX_PENDING_SNAPSHOTS: usize = 3;
const MAX_PARITY_DATA_CHUNKS: usize = 64;
const COVERAGE_WINDOW: u32 = u16::BITS;
const DETAIL_CHANGE_INTERVAL: Duration = Duration::from_millis(1500);
const DETAIL_RECOVERY_INTERVAL: Duration = Duration::from_secs(8);
// The session version fixes the stride used for reassembly and XOR recovery.
pub(crate) const SNAPSHOT_CHUNK_PAYLOAD: usize = 1024;
pub(crate) const SNAPSHOT_HEADER_LEN: usize = 40;
const HEADER_LEN: usize = SNAPSHOT_HEADER_LEN;
const SNAPSHOT_DATAGRAM: usize = HEADER_LEN + SNAPSHOT_CHUNK_PAYLOAD;
pub(super) const MAX_DATAGRAM: usize = 1140; // Control messages and shared receive buffers.
const _: () = assert!(SNAPSHOT_DATAGRAM <= MAX_DATAGRAM);
pub(super) const SNAPSHOT_MAGIC: [u8; 4] = *b"AVS3";
#[cfg(feature = "iroh-net")]
pub(super) const MAX_BASELINE_PACKET: usize = BASELINE_HEADER_LEN + MAX_SNAPSHOT_BYTES;
#[cfg(feature = "iroh-net")]
const BASELINE_HEADER_LEN: usize = 36;
const ZERO: NetVec2 = NetVec2 { x: 0.0, y: 0.0 };

type Capability = [u8; 16];

fn new_capability() -> io::Result<Capability> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(bytes)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Address {
    Udp(SocketAddr),
    #[cfg(feature = "iroh-net")]
    Iroh(iroh::EndpointId),
}

enum Link {
    Udp(UdpSocket),
    #[cfg(feature = "iroh-net")]
    Iroh(super::iroh_link::IrohLink),
}

impl Link {
    fn transport_id(&self, address: Address) -> Option<u64> {
        match (self, address) {
            #[cfg(feature = "iroh-net")]
            (Self::Iroh(link), Address::Iroh(id)) => link.connection_id(id),
            _ => None,
        }
    }

    fn send(&self, address: Address, bytes: &[u8]) {
        match (self, address) {
            (Self::Udp(socket), Address::Udp(address)) => {
                let _ = socket.send_to(bytes, address);
            }
            #[cfg(feature = "iroh-net")]
            (Self::Iroh(link), Address::Iroh(address)) => link.send(address, bytes),
            #[cfg(feature = "iroh-net")]
            _ => {}
        }
    }

    fn recv(&mut self, buffer: &mut [u8]) -> Option<(usize, Address)> {
        match self {
            Self::Udp(socket) => {
                let (length, address) = socket.recv_from(buffer).ok()?;
                Some((length, Address::Udp(address)))
            }
            #[cfg(feature = "iroh-net")]
            Self::Iroh(link) => {
                let (address, bytes) = link.recv()?;
                let length = bytes.len();
                buffer.get_mut(..length)?.copy_from_slice(&bytes);
                Some((length, Address::Iroh(address)))
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Credentials {
    generation: u64,
    room: Capability,
    epoch: u32,
    resume: Capability,
}

impl Credentials {
    fn matches_snapshot(&self, header: &[u8]) -> bool {
        header.starts_with(&SNAPSHOT_MAGIC) && header.get(4..20) == Some(self.room.as_slice())
            && header.get(20..24) == Some(self.epoch.to_be_bytes().as_slice())
            && header.get(28..36) == Some(self.generation.to_be_bytes().as_slice())
    }
}

#[derive(Serialize, Deserialize)]
enum ControlPacket {
    Hello {
        #[serde(default)]
        probe: Probe,
        #[serde(default)]
        generation: Option<u64>,
        #[serde(default)]
        need_baseline: bool,
        version: u16,
        #[serde(default)]
        nonce: Capability,
        #[serde(default)]
        resume: Option<Capability>,
        #[serde(default)]
        invitation: Option<Capability>,
        name: String,
        skin: u8,
    },
    Welcome {
        #[serde(default)]
        echo: u64,
        version: u16,
        nonce: Capability,
        credentials: Credentials,
        player_id: PlayerId,
    },
    RejectVersion {
        supported: u16,
        nonce: Capability,
    },
    RejectJoin {
        nonce: Capability,
        room_full: bool,
    },
    #[cfg(feature = "audit12")]
    KeyAck { credentials: Credentials, sequence: u32 },
    #[cfg(feature = "audit12")]
    NeedKey { credentials: Credentials, sequence: u32 },
    ConfirmSnapshot {
        credentials: Credentials,
        sequence: u32,
        /// Fraction of the most recent complete snapshots, in percent.
        #[serde(default)]
        coverage: Option<u8>,
    },
    Input {
        credentials: Credentials,
        seq: u32,
        move_dir: NetVec2,
        aim_dir: NetVec2,
    },
    Action {
        credentials: Credentials,
        id: u64,
        action: PlayerAction,
    },
    Result {
        generation: u64,
        room: Capability,
        epoch: u32,
        id: u64,
        accepted: bool,
    },
    MatchFinished {
        room: Capability,
        epoch: u32,
        outcome: MatchOutcome,
    },
}

#[cfg(all(test, feature = "audit12", feature = "iroh-net"))]
#[path = "ordered_action_audit.rs"]
mod ordered_action_audit;

fn send_control(link: &Link, to: Address, packet: ControlPacket) -> u64 {
    if let Ok(bytes) = serde_json::to_vec(&packet) {
        if bytes.len() <= MAX_DATAGRAM {
            link.send(to, &bytes);
            return bytes.len() as u64;
        }
    }
    0
}

// Preserve the phase on a late wake and send at most one update.
fn advance_deadline(last: &mut Instant, now: Instant, period: Duration) {
    let remainder = now.duration_since(*last).as_nanos() % period.as_nanos();
    *last = now - Duration::from_nanos(remainder as u64);
}

pub(super) fn newer_sequence(candidate: u32, previous: u32) -> bool {
    let distance = candidate.wrapping_sub(previous);
    distance > 0 && distance <= u32::MAX / 2
}

#[derive(Clone, Copy, PartialEq)]
struct Input {
    move_dir: NetVec2,
    aim_dir: NetVec2,
}

impl Input {
    fn command(self, player_id: PlayerId) -> Command {
        Command::BossInput {
            player_id,
            move_dir: self.move_dir,
            aim_dir: self.aim_dir,
            dash_pressed: false,
        }
    }

    fn is_finite(self) -> bool {
        self.move_dir.is_finite() && self.aim_dir.is_finite()
    }
}

struct Peer {
    #[cfg(feature = "audit12")]
    audit: replication_audit::HostBase,
    generation: u64,
    transport_id: Option<u64>,
    confirmed_generation: Option<u64>,
    flow: Flow,
    id: PlayerId,
    name: String,
    skin: u8,
    address: Address,
    nonce: Capability,
    resume: Capability,
    last_seen: Instant,
    disconnected: bool,
    ready: bool,
    first_baseline: Option<u32>,
    #[cfg(feature = "iroh-net")]
    last_baseline_sent: Option<Instant>,
    last_input: Option<Instant>,
    last_input_seq: Option<u32>,
    next_input: Option<Input>,
    action_to_deliver: Option<(u64, PlayerAction, Option<Input>)>,
    prepared: Option<WorldSnapshot>,
    sent_projectiles: HashSet<u64>,
    can_capture: bool,
    in_flight: Option<u64>,
    // Stop-and-wait: the guest cannot issue the next ID until it consumes this result.
    // These two states (in_flight, last_result) belong to the slot and match across attachments.
    last_result: Option<(u64, bool)>,
    detail: SnapshotDetail,
    detail_changed: Instant,
    last_feedback: Option<u32>,
    good_coverage_since: Option<Instant>,
}

impl Peer {
    fn join(&self) -> Command {
        Command::JoinBoss {
            player_id: self.id,
            name: self.name.clone(),
            skin: self.skin,
            ready: self.ready,
        }
    }

    fn reset_input_and_actions(&mut self) {
        self.last_input = None;
        self.last_input_seq = None;
        self.next_input = None;
        self.action_to_deliver = None;
        self.in_flight = None;
        self.last_result = None;
        self.last_feedback = None;
    }

    fn require_baseline(&mut self) {
        #[cfg(feature = "audit12")]
        { self.audit = Default::default(); }
        self.ready = false;
        self.first_baseline = None;
        self.prepared = None;
        self.sent_projectiles.clear();
        self.can_capture = false;
        self.good_coverage_since = None;
        #[cfg(feature = "iroh-net")]
        { self.last_baseline_sent = None; }
    }

    fn adjust_detail(&mut self, sequence: u32, coverage: u8, now: Instant) {
        if self.last_feedback.is_some_and(|previous| !newer_sequence(sequence, previous)) {
            return;
        }
        self.last_feedback = Some(sequence);
        if coverage <= 60 {
            self.good_coverage_since = None;
            if now.duration_since(self.detail_changed) >= DETAIL_CHANGE_INTERVAL {
                let reduced = self.detail.reduce();
                if reduced != self.detail {
                    self.detail = reduced;
                    self.detail_changed = now;
                }
            }
        } else if (95..=100).contains(&coverage) {
            let recovered_at = *self.good_coverage_since.get_or_insert(now);
            if now.duration_since(recovered_at) >= DETAIL_RECOVERY_INTERVAL {
                self.detail = self.detail.increase();
                self.detail_changed = now;
                self.good_coverage_since = None;
            }
        } else {
            self.good_coverage_since = None;
        }
    }
}

struct PendingSnapshot {
    seen: Vec<bool>,
    received: usize,
    compressed: Vec<u8>,
    last_chunk_end: usize,
    created: Instant,
    parity: Option<SnapshotParity>,
}

struct SnapshotParity {
    bytes: Box<[u8; SNAPSHOT_CHUNK_PAYLOAD]>,
    compressed_len: usize,
}

fn xor_fragment(parity: &mut [u8], fragment: &[u8]) {
    for (parity_byte, &data_byte) in parity.iter_mut().zip(fragment) {
        *parity_byte ^= data_byte;
    }
}

impl PendingSnapshot {
    fn recover_missing_chunk(&mut self) {
        let Some(parity) = &mut self.parity else { return; };
        if self.received + 1 != self.seen.len()
            || (self.last_chunk_end != 0 && self.last_chunk_end != parity.compressed_len)
        {
            return;
        }
        let Some(missing) = self.seen.iter().position(|seen| !seen) else { return; };
        let compressed = &mut self.compressed[..parity.compressed_len];
        for (index, chunk) in compressed.chunks_mut(SNAPSHOT_CHUNK_PAYLOAD).enumerate() {
            if index != missing {
                xor_fragment(parity.bytes.as_mut_slice(), chunk);
            }
        }
        let start = missing * SNAPSHOT_CHUNK_PAYLOAD;
        let end = (start + SNAPSHOT_CHUNK_PAYLOAD).min(parity.compressed_len);
        compressed[start..end].copy_from_slice(&parity.bytes[..end - start]);
        self.last_chunk_end = parity.compressed_len;
        self.seen[missing] = true;
        self.received += 1;
    }
}

struct HostState {
    last_generation: u64,
    monitor: Monitor,
    link: Link,
    room: Capability,
    epoch: u32,
    invitation: Option<Capability>,
    invite_code: Option<String>,
    primary_reserved: bool,
    // Bounded by the number of supported boss slots. Iterating in slot order preserves command order.
    peers: Vec<Peer>,
    inbox: Vec<Command>,
    last_snapshot: Instant,
    sequence: u32,
    snapshot_builder: SnapshotBuilder,
    last_capture: Option<Instant>,
    outcome: Option<MatchOutcome>,
    encoder: Option<SnapshotEncoder>,
    adaptive_detail: bool,
    #[cfg(test)]
    snapshot_parity: bool,
}

impl HostState {
    fn queue_slot_state(inbox: &mut Vec<Command>, slot: PlayerId, state: Command) {
        // Preserve a pending spawn before a disconnect. A rejoin supersedes both.
        inbox.retain(|command| match command {
            Command::JoinBoss { player_id, .. } if matches!(state, Command::JoinBoss { .. }) => *player_id != slot,
            Command::DisconnectBoss { player_id } => *player_id != slot,
            _ => true,
        });
        inbox.push(state);
    }

    fn result(&mut self, index: usize, id: u64, accepted: bool) {
        let to = self.peers[index].address;
        self.peers[index].flow.tx += send_control(
            &self.link,
            to,
            ControlPacket::Result {
                generation: self.peers[index].generation,
                room: self.room,
                epoch: self.epoch,
                id,
                accepted,
            },
        );
    }

    // All guest input, actions and snapshot acknowledgements pass this ownership check.
    fn credentials_match(&self, address: Address, credentials: Credentials) -> Option<usize> {
        if credentials.room != self.room || credentials.epoch != self.epoch {
            return None;
        }
        self.peers.iter().position(|peer| {
            peer.address == address && peer.resume == credentials.resume && !peer.disconnected
                && peer.generation == credentials.generation
                && peer.transport_id == self.link.transport_id(address)
        })
    }

    fn hello(
        &mut self,
        probe: Probe,
        generation: Option<u64>,
        need_baseline: bool,
        length: usize,
        address: Address,
        nonce: Capability,
        resume: Option<Capability>,
        name: String,
        skin: u8,
        now: Instant,
    ) {
        let transport_id = self.link.transport_id(address);
        let index = self.peers.iter().position(|peer| {
            Some(peer.resume) == resume
                || peer.nonce == nonce
        });
        let index = if let Some(index) = index {
            // A signed transport connection or the session capability allows an address change.
            let peer = &mut self.peers[index];
            // Hello serials increase across retries and path changes for the life of this client.
            if probe.serial <= peer.flow.probe.serial { return; }
            if peer.address != address && let Some(confirmed) = peer.confirmed_generation {
                // A port can change twice before Welcome arrives. During that handshake
                // the last confirmed attachment may still request the pending baseline.
                let known_attachment = generation == Some(peer.generation)
                    || (!peer.ready && generation == Some(confirmed));
                if resume != Some(peer.resume) || !known_attachment { return; }
            }
            let needs_baseline = peer.disconnected || peer.address != address
                || peer.transport_id != transport_id || (need_baseline && generation == Some(peer.generation));
            peer.address = address;
            peer.nonce = nonce;
            peer.last_seen = now;
            if needs_baseline {
                self.last_generation += 1;
                peer.generation = self.last_generation;
                peer.transport_id = transport_id;
                peer.last_input_seq = None;
                peer.action_to_deliver = None;
                peer.disconnected = false;
                peer.require_baseline();
                peer.next_input = None;
                peer.last_input = None;
                Self::queue_slot_state(&mut self.inbox, peer.id, peer.join());
            }
            index
        } else {
            let first_slot = PRIMARY_BOSS_ID + u8::from(self.primary_reserved);
            let Some(id) = (first_slot..=MAX_BOSSES as PlayerId).find(|id| self.peers.iter().all(|peer| peer.id != *id)) else {
                send_control(&self.link, address, ControlPacket::RejectJoin { nonce, room_full: true });
                return;
            };
            let Ok(resume) = new_capability() else { return; };
            self.last_generation += 1;
            let peer = Peer {
                #[cfg(feature = "audit12")]
                audit: Default::default(),
                generation: self.last_generation,
                transport_id,
                confirmed_generation: None,
                flow: Flow::default(),
                id,
                name: name.chars().take(32).collect(),
                skin: skin % 5,
                address,
                nonce,
                resume,
                last_seen: now,
                disconnected: false,
                ready: false,
                first_baseline: None,
                prepared: None,
                sent_projectiles: HashSet::new(),
                can_capture: false,
                #[cfg(feature = "iroh-net")]
                last_baseline_sent: None,
                last_input: None,
                last_input_seq: None,
                next_input: None,
                action_to_deliver: None,
                in_flight: None,
                last_result: None,
                detail: SnapshotDetail::Full,
                detail_changed: now,
                last_feedback: None,
                good_coverage_since: None,
            };
            Self::queue_slot_state(&mut self.inbox, peer.id, peer.join());
            let index = self.peers.partition_point(|peer| peer.id < id);
            self.peers.insert(index, peer);
            index
        };
        let peer = &mut self.peers[index];
        peer.flow.rx += length as u64;
        peer.flow.probe = probe;
        peer.flow.tx += send_control(
            &self.link,
            address,
            ControlPacket::Welcome {
                echo: probe.serial,
                version: session_version(),
                nonce,
                credentials: Credentials {
                    generation: peer.generation,
                    room: self.room,
                    epoch: self.epoch,
                    resume: peer.resume,
                },
                player_id: peer.id,
            },
        );
    }

    fn receive(&mut self, now: Instant) {
        for peer in &mut self.peers {
            let transport_changed = peer.transport_id != self.link.transport_id(peer.address);
            if !peer.disconnected && (now.duration_since(peer.last_seen) > CLIENT_TIMEOUT || transport_changed) {
                peer.disconnected = true;
                peer.require_baseline();
                peer.next_input = None;
                peer.last_input = None;
                peer.action_to_deliver = None;
                Self::queue_slot_state(&mut self.inbox, peer.id, Command::DisconnectBoss { player_id: peer.id });
            }
        }
        self.peers
            .retain(|peer| now.duration_since(peer.last_seen) < SLOT_RESERVATION);

        let mut buffer = [0u8; MAX_DATAGRAM + 1];
        for packet_index in 0..MAX_PACKETS_PER_POLL {
            let Some((length, address)) = self.link.recv(&mut buffer) else {
                break;
            };
            if packet_index + 1 == MAX_PACKETS_PER_POLL { self.monitor.saturated(now); }
            if length > MAX_DATAGRAM {
                continue;
            }
            let Ok(control) = serde_json::from_slice::<ControlPacket>(&buffer[..length]) else {
                continue;
            };
            match control {
                ControlPacket::Hello {
                    probe, generation, need_baseline, version, nonce, resume, invitation, name, skin,
                } => {
                    if version != session_version() {
                        send_control(
                            &self.link,
                            address,
                            ControlPacket::RejectVersion { supported: session_version(), nonce },
                        );
                    } else if self.invitation == invitation {
                        self.hello(probe, generation, need_baseline, length, address, nonce, resume, name, skin, now);
                    } else {
                        send_control(&self.link, address, ControlPacket::RejectJoin { nonce, room_full: false });
                    }
                }
                ControlPacket::Input { credentials, seq, move_dir, aim_dir } => {
                    let Some(index) = self.credentials_match(address, credentials) else {
                        continue;
                    };
                    let input = Input { move_dir, aim_dir };
                    let peer = &mut self.peers[index];
                    peer.flow.rx += length as u64;
                    if peer.ready && input.is_finite()
                        && peer.last_input_seq.is_none_or(|previous| newer_sequence(seq, previous))
                    {
                        peer.last_input_seq = Some(seq);
                        peer.last_seen = now;
                        peer.last_input = Some(now);
                        peer.next_input = Some(input);
                    }
                }
                ControlPacket::Action { credentials, id, action } => {
                    let Some(index) = self.credentials_match(address, credentials) else {
                        continue;
                    };
                    let peer = &mut self.peers[index];
                    peer.flow.rx += length as u64;
                    if !peer.ready {
                        continue;
                    }
                    peer.last_seen = now;
                    if let Some((previous, accepted)) = peer.last_result {
                        if id == previous {
                            self.result(index, id, accepted);
                            continue;
                        }
                    }
                    let expected = peer.last_result.map_or(1, |(previous, _)| previous.saturating_add(1));
                    if id == expected && peer.in_flight.is_none() && peer.action_to_deliver.is_none() {
                        peer.action_to_deliver = Some((id, action, peer.next_input.take()));
                    }
                }
                #[cfg(feature = "audit12")]
                ControlPacket::NeedKey { credentials, sequence } => {
                    if let Some(index) = self.credentials_match(address, credentials) {
                        let peer = &mut self.peers[index];
                        peer.flow.rx += length as u64;
                        peer.audit.request(sequence);
                    }
                }
                #[cfg(feature = "audit12")]
                ControlPacket::KeyAck { credentials, sequence } => {
                    if let Some(index) = self.credentials_match(address, credentials) {
                        let peer = &mut self.peers[index];
                        peer.flow.rx += length as u64;
                        peer.audit.ack(sequence, now);
                    }
                }
                ControlPacket::ConfirmSnapshot { credentials, sequence, coverage } => {
                    let Some(index) = self.credentials_match(address, credentials) else { continue; };
                    let peer = &mut self.peers[index];
                    peer.flow.rx += length as u64;
                    if newer_sequence(sequence, self.sequence) {
                        continue;
                    }
                    if !peer.ready
                        && peer.first_baseline.is_some_and(|base| sequence == base || newer_sequence(sequence, base))
                    {
                        peer.ready = true;
                        peer.confirmed_generation = Some(peer.generation);
                        Self::queue_slot_state(&mut self.inbox, peer.id, peer.join());
                    }
                    if peer.ready && self.adaptive_detail {
                        if let Some(coverage @ 0..=100) = coverage {
                            peer.adjust_detail(sequence, coverage, now);
                        }
                    }
                }
                _ => {}
            }
        }

        for peer in &mut self.peers {
            if peer.last_input.is_some_and(|last| now.duration_since(last) > INPUT_TIMEOUT) {
                peer.last_input = None;
                peer.next_input = Some(Input { move_dir: ZERO, aim_dir: ZERO });
            }
        }
    }

    fn drain_commands(&mut self, batch: &mut Vec<Command>) {
        for peer in &mut self.peers {
            // The window applies lifecycle commands under the same session lock before capture.
            peer.can_capture = !peer.disconnected;
            if let Some((id, action, preceding_input)) = peer.action_to_deliver.take() {
                if let Some(input) = preceding_input {
                    self.inbox.push(input.command(peer.id));
                }
                peer.in_flight = Some(id);
                self.inbox.push(Command::RemoteAction { player_id: peer.id, action_id: id, action });
            }
            if let Some(input) = peer.next_input.take() {
                self.inbox.push(input.command(peer.id));
            }
        }
        std::mem::swap(&mut self.inbox, batch);
    }

    fn poll_into(&mut self, now: Instant, batch: &mut Vec<Command>) {
        self.receive(now);
        self.drain_commands(batch);
    }

    #[cfg(test)]
    fn poll(&mut self, now: Instant) -> Vec<Command> {
        let mut batch = Vec::new();
        self.poll_into(now, &mut batch);
        batch
    }

    fn publish(&mut self, frame: &ReplicationFrame<'_>, now: Instant) {
        if now.duration_since(self.last_snapshot) >= SNAPSHOT_INTERVAL {
            self.capture(frame, now);
            self.publish_prepared(now);
        }
    }

    fn capture(&mut self, frame: &ReplicationFrame<'_>, now: Instant) {
        self.last_capture = Some(now);
        self.monitor.tick = Some(frame.simulation_tick);
        self.outcome = if !frame.state().bosses.iter().any(|boss| boss.boss_health.is_alive()) {
            Some(MatchOutcome::DirectorWon)
        } else if frame.simulation_tick >= frame.match_rules.cap_ticks() {
            Some(MatchOutcome::BossTeamWon)
        } else {
            None
        };
        let count = self.peers.iter().filter(|p| !p.disconnected).count();
        for peer in self.peers.iter_mut().filter(|p| p.can_capture && !p.disconnected) {
            let target = peer.prepared.get_or_insert_with(WorldSnapshot::default);
            self.snapshot_builder.build_into(target, frame, peer.id, peer.detail, count, &peer.sent_projectiles);
        }
    }

    fn publish_prepared(&mut self, now: Instant) {
        if now.duration_since(self.last_snapshot) < SNAPSHOT_INTERVAL
            || !self.peers.iter().any(|p| !p.disconnected && p.prepared.is_some()) {
            return;
        }
        if self.sequence == 0 { self.last_snapshot = now; }
        else { advance_deadline(&mut self.last_snapshot, now, SNAPSHOT_INTERVAL); }
        self.sequence = self.sequence.wrapping_add(1);
        let mut packet = [0; SNAPSHOT_DATAGRAM];
        packet[..4].copy_from_slice(&SNAPSHOT_MAGIC);
        packet[4..20].copy_from_slice(&self.room);
        packet[20..24].copy_from_slice(&self.epoch.to_be_bytes());
        packet[24..28].copy_from_slice(&self.sequence.to_be_bytes());
        // Sequence lives in the snapshot and in each fragment header.
        #[cfg(test)]
        let parity_enabled = self.snapshot_parity;
        #[cfg(not(test))]
        let parity_enabled = true;
        #[cfg(feature = "iroh-net")]
        let is_iroh = matches!(self.link, Link::Iroh(_));
        let snapshot_due = |peer: &Peer| {
            #[cfg(feature = "iroh-net")]
            if is_iroh && !peer.ready
                && peer.last_baseline_sent.is_some_and(|sent| now.duration_since(sent) < Duration::from_millis(750))
            {
                return false;
            }
            !peer.disconnected
        };
        for peer in self.peers.iter_mut().filter(|peer| !peer.disconnected) {
            packet[28..36].copy_from_slice(&peer.generation.to_be_bytes());
            if let Some(outcome) = self.outcome {
                peer.flow.tx += send_control(&self.link, peer.address, ControlPacket::MatchFinished {
                    room: self.room, epoch: self.epoch, outcome,
                });
            }
            if !snapshot_due(peer) {
                continue;
            }
            let Some(snapshot) = &mut peer.prepared else { continue; };
            snapshot.sequence = self.sequence;
            let Some(compressed) = self.encoder.get_or_insert_with(SnapshotEncoder::default).encode(snapshot)
            else { continue; };
            peer.sent_projectiles.clear();
            peer.sent_projectiles.extend(snapshot.projectiles.iter().map(|projectile| projectile.id));
            if !peer.ready {
                peer.first_baseline.get_or_insert(self.sequence);
                #[cfg(feature = "iroh-net")]
                if let (Link::Iroh(link), Address::Iroh(address)) = (&self.link, peer.address) {
                    peer.last_baseline_sent = Some(now);
                    peer.flow.tx += (BASELINE_HEADER_LEN + compressed.len()) as u64;
                    link.send_baseline(address, &packet[..BASELINE_HEADER_LEN], compressed);
                    continue;
                }
            }
            let parity = parity_enabled && peer.ready && peer.detail != SnapshotDetail::Full;
            #[cfg(feature = "audit12")]
            let alternative = if peer.ready && replication_audit::delta_enabled() {
                peer.audit.prepare(now, snapshot, compressed, parity)
            } else { None };
            #[cfg(feature = "audit12")]
            if let Some(key) = peer.audit.key_to_send(now) {
                let mut header = packet;
                header[..4].copy_from_slice(&replication_audit::KEY);
                header[24..28].copy_from_slice(&key.sequence.to_be_bytes());
                #[cfg(feature = "iroh-net")]
                if let (Link::Iroh(link), Address::Iroh(address)) = (&self.link, peer.address) {
                    peer.flow.tx += (BASELINE_HEADER_LEN + key.full.len()) as u64;
                    link.send_baseline(address, &header[..BASELINE_HEADER_LEN], &key.full);
                } else {
                    peer.flow.tx += send_fragments(&self.link, peer.address, &mut header, &key.full, parity);
                }
                #[cfg(not(feature = "iroh-net"))]
                { peer.flow.tx += send_fragments(&self.link, peer.address, &mut header, &key.full, parity); }
                if key.sequence == self.sequence { continue; }
            }
            #[cfg(feature = "audit12")]
            let compressed = alternative.as_deref().unwrap_or(compressed);
            peer.flow.tx += send_fragments(&self.link, peer.address, &mut packet, compressed, parity);
        }
    }
}

fn send_fragments(link: &Link, address: Address, packet: &mut [u8; SNAPSHOT_DATAGRAM], compressed: &[u8], parity_enabled: bool) -> u64 {
    let mut sent = 0;
    let count = compressed.len().div_ceil(SNAPSHOT_CHUNK_PAYLOAD);
    let send_parity = parity_enabled
        && (2..=MAX_PARITY_DATA_CHUNKS).contains(&count);
    let mut parity = [0; SNAPSHOT_CHUNK_PAYLOAD];
    for (index, bytes) in compressed.chunks(SNAPSHOT_CHUNK_PAYLOAD).enumerate() {
        packet[36..38].copy_from_slice(&(index as u16).to_be_bytes());
        packet[38..40].copy_from_slice(&(count as u16).to_be_bytes());
        packet[HEADER_LEN..HEADER_LEN + bytes.len()].copy_from_slice(bytes);
        sent += (HEADER_LEN + bytes.len()) as u64;
        link.send(address, &packet[..HEADER_LEN + bytes.len()]);
        if send_parity {
            xor_fragment(&mut parity, bytes);
        }
    }
    if send_parity {
        // The index range above count stores the final data chunk length minus one.
        let last_chunk_len = compressed.len() - (count - 1) * SNAPSHOT_CHUNK_PAYLOAD;
        let parity_index = (count + last_chunk_len - 1) as u16;
        packet[36..38].copy_from_slice(&parity_index.to_be_bytes());
        packet[HEADER_LEN..].copy_from_slice(&parity);
        sent += packet.len() as u64;
        link.send(address, packet);
    }
    sent
}

struct PendingAction {
    id: u64,
    action: PlayerAction,
    sent: Option<Instant>,
    metric_enqueued: Option<Instant>,
}

#[derive(Default)]
struct WanGuestProbe {
    next: Option<Instant>,
    step: u8,
    last_offer: Option<u64>,
}

struct ClientState {
    #[cfg(feature = "audit12")]
    audit: replication_audit::GuestBase,
    transport_id: Option<u64>,
    metric_join_started: Option<Instant>,
    metric_recovery_started: Option<Instant>,
    metric_probe: WanGuestProbe,
    recovering: bool,
    awaiting_recovery_base: bool,
    flow: Flow,
    awaiting_echo: bool,
    last_welcome: Option<Instant>,
    monitor: Monitor,
    link: Link,
    host: Address,
    name: String,
    skin: u8,
    nonce: Capability,
    invitation: Option<Capability>,
    credentials: Option<Credentials>,
    retired_room: Option<Capability>,
    player_id: Option<PlayerId>,
    last_hello: Instant,
    last_input: Instant,
    pending_input: Option<(Input, Instant)>,
    input_seq: u32,
    next_action: u64,
    actions: VecDeque<PendingAction>,
    local_offer: Option<u64>,
    pending_snapshots: HashMap<u32, PendingSnapshot>,
    latest_snapshot: Option<WorldSnapshot>,
    last_sequence: Option<u32>,
    last_snapshot_received: Option<Instant>,
    applied_sequence: Option<u32>,
    confirmed_at: Option<Instant>,
    interpolation_ms: u32,
    notice: Option<String>,
    outcome: Option<MatchOutcome>,
    coverage_bits: u16,
    coverage_span: u32,
    decoder: Option<SnapshotDecoder>,
}

impl ClientState {
    fn run_wan_probe(&mut self, now: Instant) {
        if self.outcome.is_some() || !self.actions.is_empty() || !self.connected(now) {
            return;
        }
        if let Some(offer) = self.local_offer.filter(|offer| Some(*offer) != self.metric_probe.last_offer) {
            self.metric_probe.last_offer = Some(offer);
            self.enqueue_action(PlayerAction::SelectPerk { choice_index: 0, offer });
            return;
        }
        let next = self.metric_probe.next.get_or_insert(now + Duration::from_secs(3));
        if now < *next || self.metric_probe.step >= 12 {
            return;
        }
        let step = self.metric_probe.step;
        self.metric_probe.step += 1;
        *next = now + Duration::from_secs(4);
        let action = match step {
            2 | 7 => PlayerAction::Pause { paused: true },
            3 | 8 => PlayerAction::Pause { paused: false },
            _ => PlayerAction::Dash { move_dir: NetVec2 { x: 1.0, y: 0.0 }, aim_dir: NetVec2 { x: 1.0, y: 0.0 } },
        };
        self.enqueue_action(action);
    }

    fn connected(&self, now: Instant) -> bool {
        !self.recovering && self.player_id.is_some()
            && self.last_snapshot_received.is_some_and(|received| now.duration_since(received) < SNAPSHOT_STALE)
    }

    fn reset_epoch(&mut self) {
        self.next_action = 1;
        self.actions.clear();
        self.outcome = None;
        self.reset_connection();
        self.awaiting_recovery_base = false;
    }

    fn reset_connection(&mut self) {
        #[cfg(feature = "audit12")]
        { self.audit = Default::default(); }
        self.recovering = false;
        self.input_seq = 0;
        self.pending_input = None;
        for action in &mut self.actions {
            action.sent = None;
        }
        self.local_offer = None;
        self.pending_snapshots.clear();
        self.latest_snapshot = None;
        self.last_sequence = None;
        self.last_snapshot_received = None;
        self.monitor.reset_match();
        self.applied_sequence = None;
        self.confirmed_at = None;
        self.interpolation_ms = 0;
        self.coverage_bits = 0;
        self.coverage_span = 0;
    }

    fn enqueue_action(&mut self, action: PlayerAction) {
        // Repeated UI confirmation is one pending intent, not another command.
        // A pause request is an explicit target state; never fold across another
        // action. Dash presses and distinct choices keep their original ordering.
        if matches!(action, PlayerAction::Pause { .. })
            && self.actions.back().is_some_and(|p| p.action == action)
            || matches!(action, PlayerAction::SelectPerk { .. })
            && self.actions.iter().any(|p| p.action == action)
        {
            return;
        }
        if self.actions.len() >= MAX_PENDING_ACTIONS {
            self.monitor.warn(session_now(), "Перегрузка · очередь действий заполнена");
            return;
        }
        self.actions.push_back(PendingAction {
            id: self.next_action,
            action,
            sent: None,
            metric_enqueued: super::wan_metrics_enabled().then(session_now),
        });
        self.next_action += 1;
    }

    fn send(&mut self, command: Command) {
        match command {
            Command::BossInput { player_id, move_dir, aim_dir, dash_pressed }
                if Some(player_id) == self.player_id && move_dir.is_finite() && aim_dir.is_finite() =>
            {
                self.pending_input = Some((Input { move_dir, aim_dir }, session_now()));
                if dash_pressed && self.connected(session_now()) {
                    self.enqueue_action(PlayerAction::Dash { move_dir, aim_dir });
                }
            }
            Command::TogglePause { player_id, paused } if Some(player_id) == self.player_id => {
                if self.connected(session_now()) {
                    self.enqueue_action(PlayerAction::Pause { paused });
                }
            }
            Command::SelectPerk { player_id, choice_index } if Some(player_id) == self.player_id => {
                if let Some(offer) = self.local_offer {
                    self.enqueue_action(PlayerAction::SelectPerk { choice_index, offer });
                }
            }
            _ => {}
        }
    }

    fn send_updates(&mut self, now: Instant) {
        let transport_changed = self.credentials.is_some() && self.transport_id != self.link.transport_id(self.host);
        if transport_changed || self.last_snapshot_received.is_some_and(|last| now.duration_since(last) >= SNAPSHOT_STALE) {
            if super::wan_metrics_enabled() && self.metric_recovery_started.is_none() && self.applied_sequence.is_some() {
                self.metric_recovery_started = Some(now);
            }
            self.recovering = true;
        }
        let is_connected = self.connected(now);
        let hello_interval = if is_connected { Duration::from_secs(2) } else { Duration::from_millis(500) };
        if now.duration_since(self.last_hello) >= hello_interval {
            self.last_hello = now;
            self.flow.probe.serial += 1;
            self.flow.probe.attempts += u64::from(!is_connected);
            self.awaiting_echo = true;
            self.flow.tx += send_control(
                &self.link,
                self.host,
                ControlPacket::Hello {
                    probe: self.flow.probe,
                    generation: self.credentials.map(|c| c.generation),
                    need_baseline: self.recovering,
                    version: session_version(),
                    nonce: self.nonce,
                    resume: self.credentials.map(|credentials| credentials.resume),
                    invitation: self.invitation,
                    name: self.name.clone(),
                    skin: self.skin,
                },
            );
        }

        let Some(credentials) = self.credentials else { return; };
        if self.recovering { return; }
        let input_due = now.duration_since(self.last_input) >= INPUT_INTERVAL;
        if input_due {
            advance_deadline(&mut self.last_input, now, INPUT_INTERVAL);
        }
        // A stalled guest frame can leave a decoded baseline waiting for projection.
        // Send its confirmation before spending a retry on the new attachment.
        let Some(sequence) = self.applied_sequence else { return; };
        if self.confirmed_at.is_none_or(|time| now.duration_since(time) >= Duration::from_millis(500)) {
            self.confirmed_at = Some(now);
            let coverage = (self.coverage_span == COVERAGE_WINDOW)
                .then(|| (self.coverage_bits.count_ones() * 100 / COVERAGE_WINDOW) as u8);
            self.flow.tx += send_control(&self.link, self.host, ControlPacket::ConfirmSnapshot { credentials, sequence, coverage });
        }
        if input_due {
            let held = self.pending_input.map(|(sample, sampled_at)| {
                if now.saturating_duration_since(sampled_at) < INPUT_TIMEOUT { sample }
                else { Input { move_dir: ZERO, aim_dir: ZERO } }
            });
            if let Some(input) = held {
                self.input_seq = self.input_seq.wrapping_add(1);
                self.flow.tx += send_control(
                    &self.link,
                    self.host,
                    ControlPacket::Input {
                        credentials,
                        seq: self.input_seq,
                        move_dir: input.move_dir,
                        aim_dir: input.aim_dir,
                    },
                );
            }
        }
        if let Some(action) = self.actions.front_mut() {
            if action.sent.is_none_or(|sent| now.duration_since(sent) >= ACTION_RETRY) {
                action.sent = Some(now);
                self.flow.tx += send_control(
                    &self.link,
                    self.host,
                    ControlPacket::Action { credentials, id: action.id, action: action.action },
                );
            }
        }
    }

    fn receive_control(&mut self, control: ControlPacket, now: Instant) {
        match control {
            ControlPacket::Welcome { echo, version, nonce, credentials, player_id }
                if version == session_version() && nonce == self.nonce && valid_boss_id(player_id) =>
            {
                if let Some(previous) = self.credentials {
                    if previous.room != credentials.room {
                        if Some(credentials.room) == self.retired_room || self.connected(now) {
                            return;
                        }
                        self.retired_room = Some(previous.room);
                        self.reset_epoch();
                    } else if credentials.generation < previous.generation {
                        return;
                    } else if previous.epoch != credentials.epoch {
                        if !newer_sequence(credentials.epoch, previous.epoch) {
                            return;
                        }
                        self.reset_epoch();
                    } else if previous.resume != credentials.resume || self.player_id != Some(player_id) {
                        // The host released the old slot after its reservation expired.
                        if self.connected(now) {
                            return;
                        }
                        self.reset_epoch();
                    } else if previous.generation != credentials.generation {
                        self.reset_connection();
                        self.awaiting_recovery_base = true;
                    }
                }
                if self.awaiting_echo && echo == self.flow.probe.serial {
                    self.awaiting_echo = false;
                    self.flow.probe.sample(now.saturating_duration_since(self.last_hello));
                }
                self.last_welcome = Some(now);
                self.credentials = Some(credentials);
                self.transport_id = self.link.transport_id(self.host);
                self.player_id = Some(player_id);
                self.notice = None;
            }
            ControlPacket::RejectVersion { supported, nonce } if nonce == self.nonce => {
                self.notice = Some(format!(
                    "Несовместимая версия сети. У хоста {supported}, у игрока {}.", session_version()
                ));
            }
            ControlPacket::RejectJoin { nonce, room_full } if nonce == self.nonce => {
                self.notice = Some(if room_full { "В комнате нет свободных мест" } else { "Приглашение не принято хостом" }.into());
            }
            ControlPacket::Result { generation, room, epoch, id, accepted } => {
                let current_matches = self.credentials.is_some_and(|c| c.room == room && c.epoch == epoch && c.generation == generation);
                if current_matches && self.actions.front().is_some_and(|action| action.id == id) {
                    if let Some(action) = self.actions.pop_front()
                        && let Some(enqueued) = action.metric_enqueued {
                        eprintln!("[wan11_3] event=action_result kind={} slot={} id={id} accepted={accepted} elapsed_us={}",
                            super::metric_action_kind(action.action), self.player_id.unwrap_or_default(),
                            now.saturating_duration_since(enqueued).as_micros());
                    }
                    if !accepted {
                        self.monitor.warn(now, "Хост отклонил действие");
                    }
                }
            }
            ControlPacket::MatchFinished { room, epoch, outcome }
                if self.credentials.is_some_and(|credentials| credentials.room == room && credentials.epoch == epoch) =>
            {
                if self.outcome.is_none() && super::wan_metrics_enabled() {
                    eprintln!("[wan11_3] event=match_finished slot={}", self.player_id.unwrap_or_default());
                }
                self.outcome.get_or_insert(outcome);
            }
            _ => {}
        }
    }

    fn receive_fragment(&mut self, bytes: &[u8], now: Instant) -> Option<(u32, Vec<u8>)> {
        let credentials = self.credentials?;
        let (header, body) = bytes.split_at_checked(HEADER_LEN)?;
        if self.recovering || !credentials.matches_snapshot(header)
            || body.is_empty()
            || body.len() > SNAPSHOT_CHUNK_PAYLOAD
        {
            return None;
        }
        let sequence = u32::from_be_bytes(header[24..28].try_into().ok()?);
        if self.last_sequence.is_some_and(|last| !newer_sequence(sequence, last)) {
            return None;
        }
        let index = u16::from_be_bytes(header[36..38].try_into().ok()?);
        let count = u16::from_be_bytes(header[38..40].try_into().ok()?);
        let index = usize::from(index);
        let count = usize::from(count);
        if !(1..=MAX_SNAPSHOT_BYTES.div_ceil(SNAPSHOT_CHUNK_PAYLOAD)).contains(&count) {
            return None;
        }
        let parity_len = if index >= count {
            let last_len = index - count + 1;
            let compressed_len = (count - 1) * SNAPSHOT_CHUNK_PAYLOAD + last_len;
            if !(2..=MAX_PARITY_DATA_CHUNKS).contains(&count)
                || body.len() != SNAPSHOT_CHUNK_PAYLOAD || last_len > SNAPSHOT_CHUNK_PAYLOAD
                || compressed_len > MAX_SNAPSHOT_BYTES
            {
                return None;
            }
            Some(compressed_len)
        } else {
            if index + 1 < count && body.len() != SNAPSHOT_CHUNK_PAYLOAD {
                return None;
            }
            None
        };
        let assembly_limit = MAX_PENDING_SNAPSHOTS;
        #[cfg(feature = "audit12")]
        let assembly_limit = assembly_limit - usize::from(!self.audit.pending.is_empty());
        if !self.pending_snapshots.contains_key(&sequence)
            && self.pending_snapshots.len() >= assembly_limit
        {
            let oldest = *self.pending_snapshots.keys()
                .min_by_key(|&&seq| self.pending_snapshots[&seq].created)?;
            if !newer_sequence(sequence, oldest) { return None; }
            self.pending_snapshots.remove(&oldest);
        }
        let pending = self.pending_snapshots.entry(sequence).or_insert_with(|| PendingSnapshot {
            seen: vec![false; count],
            received: 0,
            compressed: vec![0; (count * SNAPSHOT_CHUNK_PAYLOAD).min(MAX_SNAPSHOT_BYTES)],
            last_chunk_end: 0,
            created: now,
            parity: None,
        });
        if pending.seen.len() != count {
            return None;
        }
        if let Some(compressed_len) = parity_len {
            if pending.parity.is_none() {
                pending.parity = Some(SnapshotParity {
                    bytes: Box::new(body.try_into().ok()?), compressed_len,
                });
            }
        } else if !pending.seen[index] {
            let start = index * SNAPSHOT_CHUNK_PAYLOAD;
            let end = start + body.len();
            pending.compressed.get_mut(start..end)?.copy_from_slice(body);
            pending.seen[index] = true;
            pending.received += 1;
            if index + 1 == count {
                pending.last_chunk_end = end;
            }
        }
        pending.recover_missing_chunk();
        if pending.received != count {
            return None;
        }
        let mut pending = self.pending_snapshots.remove(&sequence)?;
        pending.compressed.truncate(pending.last_chunk_end);
        Some((sequence, pending.compressed))
    }

    fn poll(&mut self, now: Instant) {
        #[cfg(feature = "audit12")]
        self.audit.expire(now);
        self.pending_snapshots.retain(|_, pending| now.duration_since(pending.created) < SNAPSHOT_DEADLINE);
        self.send_updates(now);
        let mut buffer = [0u8; MAX_DATAGRAM + 1];
        let mut complete = None;
        for packet_index in 0..MAX_PACKETS_PER_POLL {
            let Some((length, address)) = self.link.recv(&mut buffer) else {
                break;
            };
            if packet_index + 1 == MAX_PACKETS_PER_POLL { self.monitor.saturated(now); }
            if address != self.host || length > MAX_DATAGRAM {
                continue;
            }
            self.flow.rx += length as u64;
            #[cfg(feature = "audit12")]
            if buffer[..length].starts_with(&replication_audit::KEY) && replication_audit::delta_enabled() {
                buffer[..4].copy_from_slice(&SNAPSHOT_MAGIC);
                if let Some((seq, data)) = self.receive_key_fragment(&buffer[..length], now) {
                    self.install_key(seq, data, &mut complete);
                }
                continue;
            }
            let bytes = &buffer[..length];
            if bytes.starts_with(&SNAPSHOT_MAGIC) {
                if let Some((sequence, data)) = self.receive_fragment(bytes, now) {
                    if complete.as_ref().is_none_or(|(prior, _)| newer_sequence(sequence, *prior)) {
                        complete = Some((sequence, data));
                    }
                }
            } else if let Ok(control) = serde_json::from_slice(bytes) {
                let old = self.credentials;
                self.receive_control(control, now);
                if old != self.credentials {
                    complete = None;
                }
            }
        }
        #[cfg(feature = "iroh-net")]
        {
            for _ in 0..super::iroh_link::BASELINE_RX_QUEUE {
                let Link::Iroh(link) = &mut self.link else { break; };
                let Some((address, data)) = link.recv_baseline() else { break; };
                let Some(credentials) = self.credentials else { continue; };
                if Address::Iroh(address) == self.host { self.flow.rx += data.len() as u64; }
                let Some((header, payload)) = data.split_at_checked(BASELINE_HEADER_LEN) else { continue; };
                #[cfg(feature = "audit12")]
                if replication_audit::delta_enabled() && header.starts_with(&replication_audit::KEY) {
                    let mut normalized = [0; BASELINE_HEADER_LEN];
                    normalized.copy_from_slice(header);
                    normalized[..4].copy_from_slice(&SNAPSHOT_MAGIC);
                    if Address::Iroh(address) == self.host && !self.recovering && credentials.matches_snapshot(&normalized) {
                        let seq = u32::from_be_bytes(header[24..28].try_into().unwrap());
                        self.install_key(seq, payload.to_vec(), &mut complete);
                    }
                    continue;
                }
                if Address::Iroh(address) != self.host || self.recovering || !credentials.matches_snapshot(header)
                {
                    continue;
                }
                let sequence = u32::from_be_bytes(header[24..28].try_into().unwrap());
                if self.last_sequence.is_none_or(|last| newer_sequence(sequence, last))
                    && complete.as_ref().is_none_or(|(prior, _)| newer_sequence(sequence, *prior))
                {
                    complete = Some((sequence, payload.to_vec()));
                }
            }
        }
        // Decode only the newest complete snapshot in this service pass.
        if let Some((sequence, data)) = complete {
            #[cfg(feature = "audit12")]
            if let Some((credentials, missing)) = self.credentials.zip(self.audit.missing(&data, now)) {
                self.flow.tx += send_control(&self.link, self.host, ControlPacket::NeedKey {credentials, sequence: missing});
            }
            let decoder = self.decoder.get_or_insert_with(SnapshotDecoder::default);
            #[cfg(feature = "audit12")]
            let decoded = self.audit.decode(decoder, &data);
            #[cfg(not(feature = "audit12"))]
            let decoded = decoder.decode(&data);
            if let Some(snapshot) = decoded {
                if snapshot.sequence == sequence
                    && snapshot.bosses.iter().any(|boss| Some(boss.id) == self.player_id)
                    && self.last_sequence.is_none_or(|last| newer_sequence(snapshot.sequence, last))
                {
                    self.pending_snapshots.retain(|&seq, _| newer_sequence(seq, sequence));
                    let distance = self.last_sequence.map_or(1, |last| sequence.wrapping_sub(last));
                    self.coverage_bits = self.coverage_bits.checked_shl(distance).unwrap_or(0) | 1;
                    self.coverage_span = (self.coverage_span + distance.min(COVERAGE_WINDOW)).min(COVERAGE_WINDOW);
                    self.last_sequence = Some(snapshot.sequence);
                    if std::mem::take(&mut self.awaiting_recovery_base) {
                        self.monitor.warn(now, "Связь восстановлена");
                    }
                    self.monitor.tick = Some(snapshot.simulation_tick);
                    self.last_snapshot_received = Some(now);
                    self.latest_snapshot = Some(snapshot);
                }
            }
        }
    }
}

enum SessionMode {
    Local(Vec<Command>),
    Host(Box<HostState>),
    Client(Box<ClientState>),
}

pub struct UdpDriver {
    mode: SessionMode,
    independent: bool,
}

impl UdpDriver {
    pub fn local() -> Self { Self { independent: false, mode: SessionMode::Local(Vec::new()) } }

    pub fn host(bind: &str) -> io::Result<Self> {
        let socket = UdpSocket::bind(bind)?;
        socket.set_nonblocking(true)?;
        println!("UDP host listening on {}", socket.local_addr()?);
        Self::new_host(Link::Udp(socket), None, None)
    }

    /// Reserve slot one for a Boss playing at the host computer, before any guest connects.
    pub fn reserve_primary_boss(&mut self) {
        if let SessionMode::Host(host) = &mut self.mode {
            if host.peers.is_empty() {
                host.primary_reserved = true;
            }
        }
    }

    pub fn host_iroh() -> io::Result<Self> {
        #[cfg(feature = "iroh-net")]
        {
            use super::iroh_link::{IrohLink, invitation, new_secret};
            let secret = new_secret()?;
            let invite_token = new_capability()?;
            let code = invitation(secret.public(), invite_token);
            let link = IrohLink::start(secret, None)?;
            Self::new_host(Link::Iroh(link), Some(invite_token), Some(code))
        }
        #[cfg(not(feature = "iroh-net"))]
        {
            Err(io::Error::new(io::ErrorKind::Unsupported, "Сборка без iroh (Cargo feature iroh-net)"))
        }
    }

    fn new_host(link: Link, invitation: Option<Capability>, invite_code: Option<String>) -> io::Result<Self> {
        Ok(Self { independent: false, mode: SessionMode::Host(Box::new(HostState {
            last_generation: 0,
            monitor: Monitor::default(),
            link,
            room: new_capability()?,
            epoch: 1,
            invitation,
            invite_code,
            primary_reserved: false,
            peers: Vec::with_capacity(MAX_BOSSES),
            inbox: Vec::new(),
            last_snapshot: session_now() - SNAPSHOT_INTERVAL,
            sequence: 0,
            snapshot_builder: SnapshotBuilder::default(),
            last_capture: None,
            outcome: None,
            encoder: None,
            adaptive_detail: true,
            #[cfg(test)]
            snapshot_parity: true,
        })) })
    }

    pub fn client(host: SocketAddr, name: String, skin: u8) -> io::Result<Self> {
        let bind = if host.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" };
        let socket = UdpSocket::bind(bind)?;
        socket.set_nonblocking(true)?;
        Self::new_client(Link::Udp(socket), Address::Udp(host), None, name, skin)
    }

    pub fn client_iroh(invite: &str, name: String, skin: u8) -> io::Result<Self> {
        #[cfg(feature = "iroh-net")]
        {
            use super::iroh_link::{IrohLink, new_secret, parse_invitation};
            let (target, invitation) = parse_invitation(invite)?;
            let address = Address::Iroh(target.id);
            let link = IrohLink::start(new_secret()?, Some(target))?;
            Self::new_client(Link::Iroh(link), address, Some(invitation), name, skin)
        }
        #[cfg(not(feature = "iroh-net"))]
        {
            let _ = (invite, name, skin);
            Err(io::Error::new(io::ErrorKind::Unsupported, "Сборка без iroh (Cargo feature iroh-net)"))
        }
    }

    fn new_client(link: Link, host: Address, invitation: Option<Capability>, name: String, skin: u8) -> io::Result<Self> {
        let now = session_now();
        Ok(Self { independent: false, mode: SessionMode::Client(Box::new(ClientState {
            #[cfg(feature = "audit12")]
            audit: Default::default(),
            transport_id: None,
            metric_join_started: super::wan_metrics_enabled().then_some(now),
            metric_recovery_started: None,
            metric_probe: WanGuestProbe::default(),
            recovering: false, awaiting_recovery_base: false,
            flow: Flow::default(), awaiting_echo: false, last_welcome: None,
            monitor: Monitor::default(),
            link, host, name: name.chars().take(32).collect(), skin: skin % 5,
            nonce: new_capability()?, invitation, credentials: None, retired_room: None, player_id: None,
            last_hello: now - Duration::from_secs(2), last_input: now, pending_input: None, input_seq: 0,
            next_action: 1, actions: VecDeque::new(), local_offer: None, pending_snapshots: HashMap::new(),
            latest_snapshot: None, last_sequence: None, last_snapshot_received: None,
            applied_sequence: None, confirmed_at: None,
            interpolation_ms: 0, notice: None, outcome: None,
            coverage_bits: 0, coverage_span: 0, decoder: None,
        })) })
    }

    pub fn invitation_code(&self) -> Option<&str> {
        if let SessionMode::Host(host) = &self.mode { host.invite_code.as_deref() } else { None }
    }

    pub(crate) fn host_local_addr(&self) -> Option<SocketAddr> {
        match &self.mode {
            SessionMode::Host(host) => match &host.link {
                Link::Udp(socket) => socket.local_addr().ok(),
                #[cfg(feature = "iroh-net")]
                Link::Iroh(_) => None,
            },
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GuestUpdate {
    Unchanged,
    Baseline,
    Snapshot,
}

impl UdpDriver {
    fn service_network(&mut self, now: Instant) {
        match &mut self.mode {
            SessionMode::Host(host) => {
                host.receive(now);
                host.publish_prepared(now);
            }
            SessionMode::Client(client) => client.poll(now),
            SessionMode::Local(_) => return,
        }
        self.record_diagnostics(now);
    }

    /// Service the connection and project its latest sample at the start of a guest frame.
    pub(crate) fn service_guest_frame(&mut self, view: &mut ClientProjection, batch: &mut Vec<Command>) -> GuestUpdate {
        self.poll_commands_into(batch);
        self.present_guest(view, session_now())
    }

    /// Apply the accepted sample before acknowledging it and before building the window's camera.
    pub(crate) fn present_guest(&mut self, view: &mut ClientProjection, now: Instant) -> GuestUpdate {
        let SessionMode::Client(client) = &mut self.mode else { return GuestUpdate::Unchanged; };
        let baseline = client.applied_sequence.is_none();
        if baseline && view.ready() {
            *view = ClientProjection::default();
        }
        if let Some(snapshot) = client.latest_snapshot.take() {
            let (Some(id), Some(received)) = (client.player_id, client.last_snapshot_received) else { return GuestUpdate::Unchanged; };
            let sequence = snapshot.sequence;
            if view.accept_at(snapshot, id, received, now) {
                let boss = view.bosses.row(0);
                client.local_offer = boss.level_up_options.as_ref().map(|_| boss.perk_offer_id);
                client.applied_sequence = Some(sequence);
                client.interpolation_ms = view.window_ms();
                if super::wan_probe_enabled() {
                    client.run_wan_probe(now);
                }
                if baseline {
                    if let Some(start) = client.metric_join_started.take() {
                        eprintln!("[wan11_3] event=initial_projection slot={id} elapsed_us={}",
                            now.saturating_duration_since(start).as_micros());
                    }
                    if let Some(start) = client.metric_recovery_started.take() {
                        eprintln!("[wan11_3] event=recovery_projection slot={id} elapsed_us={}",
                            now.saturating_duration_since(start).as_micros());
                    }
                    // The first visible arena frame must also show its current connection stage.
                    client.monitor.request_sample();
                    self.record_diagnostics(now);
                    return GuestUpdate::Baseline;
                }
                return GuestUpdate::Snapshot;
            }
        }
        view.advance(now);
        GuestUpdate::Unchanged
    }
}

impl NetworkDriver for UdpDriver {
    fn send_command(&mut self, command: Command) {
        match &mut self.mode {
            SessionMode::Local(inbox) => inbox.push(command),
            SessionMode::Host(host) => host.inbox.push(command),
            SessionMode::Client(client) if !self.independent || client.applied_sequence.is_some() => client.send(command),
            SessionMode::Client(_) => {},
        }
    }

    fn poll_commands_into(&mut self, batch: &mut Vec<Command>) {
        batch.clear();
        match &mut self.mode {
            SessionMode::Local(inbox) => std::mem::swap(inbox, batch),
            SessionMode::Host(host) if self.independent => host.drain_commands(batch),
            SessionMode::Client(_) if self.independent => {},
            SessionMode::Host(host) => host.poll_into(session_now(), batch),
            SessionMode::Client(client) => client.poll(session_now()),
        }
        self.record_diagnostics(session_now());
    }

    fn is_network_client(&self) -> bool { matches!(self.mode, SessionMode::Client(_)) }
    fn is_network_host(&self) -> bool { matches!(self.mode, SessionMode::Host(_)) }
    fn is_networked(&self) -> bool { !matches!(self.mode, SessionMode::Local(_)) }
    fn is_network_connected(&self) -> bool {
        match &self.mode {
            SessionMode::Client(client) => client.connected(session_now()),
            _ => true,
        }
    }
    fn assigned_player_id(&self) -> Option<PlayerId> {
        if let SessionMode::Client(client) = &self.mode { client.player_id } else { None }
    }

    #[cfg(test)]
    fn take_snapshot(&mut self) -> Option<WorldSnapshot> {
        let SessionMode::Client(client) = &mut self.mode else { return None; };
        let snapshot = client.latest_snapshot.take()?;
        client.local_offer = snapshot.bosses.iter().find(|boss| Some(boss.id) == client.player_id)
            .and_then(|boss| boss.level_up_options.as_ref().map(|_| boss.perk_offer_id));
        Some(snapshot)
    }

    #[cfg(test)]
    fn confirm_snapshot(&mut self, sequence: u32) {
        if let SessionMode::Client(client) = &mut self.mode {
            if client.last_sequence == Some(sequence) {
                client.applied_sequence = Some(sequence);
            }
        }
    }

    fn publish_snapshot(&mut self, frame: &ReplicationFrame<'_>) {
        if let SessionMode::Host(host) = &mut self.mode {
            let now = session_now();
            if !self.independent {
                host.publish(frame, now);
            } else if host.monitor.tick != Some(frame.simulation_tick)
                || host.last_capture.is_none_or(|last| now.duration_since(last) >= SNAPSHOT_INTERVAL)
                || host.peers.iter().any(|p| p.can_capture && !p.disconnected && p.prepared.is_none()) {
                host.capture(frame, now);
            }
        }
    }

    fn connection_notice(&self) -> Option<&str> {
        match &self.mode {
            SessionMode::Client(client) => client.notice.as_deref().or_else(|| {
                #[cfg(feature = "iroh-net")]
                if let Link::Iroh(link) = &client.link { return Some(link.status()); }
                None
            }),
            _ => None,
        }
    }

    fn authoritative_match_outcome(&self) -> Option<MatchOutcome> {
        if let SessionMode::Client(client) = &self.mode { client.outcome } else { None }
    }

    fn rejoin_commands(&self) -> Vec<Command> {
        if let SessionMode::Host(host) = &self.mode {
            host.peers.iter().filter(|peer| !peer.disconnected).map(Peer::join).collect()
        } else {
            Vec::new()
        }
    }

    fn begin_match(&mut self) {
        if let SessionMode::Host(host) = &mut self.mode {
            host.epoch = host.epoch.wrapping_add(1);
            host.sequence = 0;
            host.last_capture = None;
            host.inbox.clear();
            host.monitor.reset_match();
            host.last_snapshot = session_now() - SNAPSHOT_INTERVAL;
            for peer in &mut host.peers {
                peer.reset_input_and_actions();
                peer.require_baseline();
                peer.can_capture = !peer.disconnected;
                if !peer.disconnected {
                    peer.flow.tx += send_control(
                        &host.link, peer.address,
                        ControlPacket::Welcome {
                            echo: 0,
                            version: session_version(),
                            nonce: peer.nonce,
                            credentials: Credentials { generation: peer.generation, room: host.room, epoch: host.epoch, resume: peer.resume },
                            player_id: peer.id,
                        },
                    );
                }
            }
        }
    }

    fn finish_remote_action(&mut self, player_id: PlayerId, action_id: u64, accepted: bool) {
        if let SessionMode::Host(host) = &mut self.mode {
            if let Some(index) = host.peers.iter().position(|peer| peer.id == player_id && peer.in_flight == Some(action_id)) {
                let peer = &mut host.peers[index];
                peer.in_flight = None;
                peer.last_result = Some((action_id, accepted));
                host.result(index, action_id, accepted);
            }
        }
    }
}

#[cfg(test)]
#[path = "reconnect_tests.rs"]
mod reconnect_tests;

#[cfg(test)]
#[path = "queue_budget_tests.rs"]
mod queue_budget_tests;

#[cfg(test)]
#[path = "datagram_limit_tests.rs"]
mod datagram_limit_tests;

#[cfg(test)]
#[path = "acceptance.rs"]
mod acceptance;

#[cfg(test)]
#[path = "acceptance_v5.rs"]
mod acceptance_v5;

#[cfg(test)]
#[path = "frame_timing.rs"]
mod frame_timing;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::driver::NetworkDriver;

    pub(super) fn pair(overrides: impl FnOnce(&mut UdpDriver)) -> (UdpDriver, UdpDriver, PlayerId, World) {
        let mut host = UdpDriver::host("127.0.0.1:0").unwrap();
        overrides(&mut host);
        let mut client = UdpDriver::client(host.host_local_addr().unwrap(), "Guest".into(), 0).unwrap();
        let mut world = World::new();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(2) {
            client.poll_commands();
            for command in host.poll_commands() { crate::execute_command(&mut world, command); }
            host.publish_snapshot(&world.replication_frame());
            client.poll_commands();
            if let Some(snapshot) = client.take_snapshot() {
                let id = client.assigned_player_id().unwrap();
                client.confirm_snapshot(snapshot.sequence);
                client.poll_commands();
                let batch = host.poll_commands();
                assert!(batch.iter().any(|command| matches!(command,
                    Command::JoinBoss { player_id, ready: true, .. } if *player_id == id
                )));
                for command in batch { crate::execute_command(&mut world, command); }
                return (host, client, id, world);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("LAN guest did not reach the first authoritative snapshot");
    }

    #[test]
    fn lan_late_join_respects_boss_capacity_and_host_role() {
        use crate::render::main_menu::{GameRole, PlayerSettings};

        // Choosing another role in the menu creates another room.
        for boss_host in [false, true] {
            let mut host = UdpDriver::host("127.0.0.1:0").unwrap();
            if boss_host { host.reserve_primary_boss(); }
            let mut world = World::new();
            let role = if boss_host { GameRole::Boss } else { GameRole::Director };
            crate::apply_player_profile(&mut world, &PlayerSettings::default(), role);
            world.bosses.boss_health[0].current = 713.0;
            world.bosses.boss_inventory[0].current_xp = 19.0;
            world.simulation_tick = 40;
            world.game_time = crate::core::time::ticks_to_seconds(40);
            crate::content::structures::spawn_corner_obelisks(&mut world);
            let full_health = world.structures.health[0].max;

            let address = host.host_local_addr().unwrap();
            let guests = MAX_BOSSES - usize::from(boss_host);
            let mut clients: Vec<_> = (0..=guests)
                .map(|index| UdpDriver::client(address, format!("Guest {index}"), 0).unwrap())
                .collect();
            let start = Instant::now();
            for client in &mut clients {
                let SessionMode::Client(guest) = &mut client.mode else { unreachable!() };
                guest.poll(start);
                for command in host.poll_commands() {
                    crate::execute_command(&mut world, command);
                }
            }
            // An existing room must not give slot 1 to its host while guests are attached.
            host.reserve_primary_boss();
            let SessionMode::Host(server) = &mut host.mode else { unreachable!() };
            assert_eq!(server.primary_reserved, boss_host);
            for (index, client) in clients.iter_mut().enumerate() {
                let SessionMode::Client(guest) = &mut client.mode else { unreachable!() };
                guest.poll(start);
                if index == guests {
                    assert_eq!(guest.player_id, None);
                    assert_eq!(guest.notice.as_deref(), Some("В комнате нет свободных мест"));
                } else {
                    let slot = PRIMARY_BOSS_ID + u8::from(boss_host) + index as PlayerId;
                    assert_eq!(guest.player_id, Some(slot));
                    assert!(!guest.connected(start), "slot {slot}: waiting for baseline");
                    assert!(!world.boss_by_id(slot).unwrap().human_controlled, "slot {slot}: AI owns control");
                }
            }
            assert_eq!(world.bosses.human_controlled[0], boss_host);
            let mut assigned = 0;
            let mut refused = 0;
            for elapsed_ms in (0..=1000).step_by(10) {
                let now = start + Duration::from_millis(elapsed_ms);
                for client in &mut clients {
                    let SessionMode::Client(guest) = &mut client.mode else { unreachable!() };
                    guest.poll(now);
                }
                for command in server.poll(now) { crate::execute_command(&mut world, command); }
                server.publish(&world.replication_frame(), now);
                for client in &mut clients {
                    let SessionMode::Client(guest) = &mut client.mode else { unreachable!() };
                    guest.poll(now);
                    if let Some(snapshot) = client.take_snapshot() {
                        assert_eq!(snapshot.simulation_tick, 40);
                        client.confirm_snapshot(snapshot.sequence);
                    }
                }
                assigned = clients.iter().filter(|client| client.assigned_player_id().is_some()).count();
                refused = clients.iter().filter(|client| {
                    client.assigned_player_id().is_none() && client.connection_notice().is_some()
                }).count();
                if assigned == guests && refused == 1 && server.peers.iter().all(|peer| peer.ready) {
                    break;
                }
            }

            assert_eq!(assigned, guests);
            assert_eq!(refused, 1);
            assert_eq!(server.peers.len(), guests);
            assert!(server.peers.iter().all(|peer| peer.ready));
            assert_eq!(world.bosses.len(), MAX_BOSSES);
            let assigned_ids: Vec<_> = server.peers.iter().map(|peer| peer.id).collect();
            let expected_ids: Vec<_> = (PRIMARY_BOSS_ID + u8::from(boss_host)..=MAX_BOSSES as PlayerId).collect();
            assert_eq!(assigned_ids, expected_ids);
            assert!(world.bosses.iter().all(|boss| boss.human_controlled));
            for (slot, client) in expected_ids.into_iter().zip(&clients) {
                let SessionMode::Client(guest) = &client.mode else { unreachable!() };
                assert_eq!(guest.player_id, Some(slot));
                assert!(guest.last_snapshot_received.is_some(), "slot {slot}: guest received the baseline");
                assert_eq!(world.boss_by_id(slot).unwrap().boss_name, &guest.name, "slot {slot}: guest owns control");
            }
            assert_eq!(world.bosses.id[0], PRIMARY_BOSS_ID);
            assert_eq!(world.bosses.boss_health[0].current, 713.0);
            assert_eq!(world.bosses.boss_inventory[0].current_xp, 19.0);
            assert!((world.structures.health[0].max / full_health - MAX_BOSSES as f32).abs() < 1e-5);

            let retry = start + Duration::from_secs(2);
            let SessionMode::Client(denied) = &mut clients[guests].mode else { unreachable!() };
            denied.poll(retry);
            assert!(server.poll(retry).is_empty());
            denied.poll(retry);
            assert_eq!(denied.notice.as_deref(), Some("В комнате нет свободных мест"));
            assert!(denied.credentials.is_none() && denied.latest_snapshot.is_none());
            assert!(server.peers.iter().all(|peer| peer.ready));
        }
    }

    #[test]
    fn lan_slot_reservation_reentry_and_host_loss() {
        let (mut host, mut client, slot, mut world) = pair(UdpDriver::reserve_primary_boss);
        let address = host.host_local_addr().unwrap();
        let SessionMode::Host(server) = &mut host.mode else { unreachable!() };
        let SessionMode::Client(guest) = &mut client.mode else { unreachable!() };
        let apply = |world: &mut World, commands: Vec<Command>| {
            for command in commands {
                crate::execute_command(world, command);
            }
        };
        assert_eq!(slot, 2);
        assert_eq!(guest.player_id, Some(slot));
        assert!(guest.connected(Instant::now()) && world.boss_by_id(slot).unwrap().human_controlled);
        let original_resume = guest.credentials.unwrap().resume;
        let boss = world.boss_by_id_mut(slot).unwrap();
        boss.boss_health.current = 400.0;
        *boss.input_move_dir = macroquad::prelude::Vec2::X;
        *boss.input_dash_pressed = true;

        let last_seen = server.peers[0].last_seen;
        let timeout = last_seen + CLIENT_TIMEOUT + Duration::from_millis(1);
        apply(&mut world, server.poll(timeout));
        let peer = &server.peers[0];
        assert_eq!(peer.id, slot, "slot remains reserved during the outage");
        assert!(peer.disconnected && !peer.ready);
        assert_eq!(guest.player_id, Some(slot));
        assert!(!guest.connected(timeout), "guest is waiting to recover");
        let boss = world.boss_by_id(slot).unwrap();
        assert!(!boss.human_controlled, "AI takes over the reserved Boss");
        assert_eq!(boss.input_move_dir, macroquad::prelude::Vec2::ZERO);
        assert!(!boss.input_dash_pressed);

        let resume_at = timeout + Duration::from_secs(1);
        guest.poll(resume_at);
        apply(&mut world, server.poll(resume_at));
        guest.poll(resume_at);
        assert_eq!(server.peers[0].id, slot);
        assert!(!server.peers[0].disconnected && !server.peers[0].ready);
        assert_eq!(guest.player_id, Some(slot));
        assert_eq!(guest.credentials.unwrap().resume, original_resume);
        assert!(!guest.connected(resume_at), "Welcome alone does not recover the guest");
        assert!(!world.boss_by_id(slot).unwrap().human_controlled, "AI controls the Boss while the guest waits for the baseline");

        server.publish(&world.replication_frame(), resume_at);
        guest.poll(resume_at);
        assert!(guest.connected(resume_at) && !server.peers[0].ready);
        assert!(!world.boss_by_id(slot).unwrap().human_controlled, "AI retains control until confirmation");
        let baseline = client.take_snapshot().expect("fresh baseline");
        let restored = baseline.bosses.iter().find(|boss| boss.id == slot).unwrap();
        assert_eq!(restored.health.current, 400.0);
        client.confirm_snapshot(baseline.sequence);
        let confirmed_at = resume_at + Duration::from_millis(500);
        let SessionMode::Client(guest) = &mut client.mode else { unreachable!() };
        guest.poll(confirmed_at);
        apply(&mut world, server.poll(confirmed_at));
        assert_eq!(guest.player_id, Some(slot));
        assert!(guest.connected(confirmed_at) && server.peers[0].ready);
        assert!(world.boss_by_id(slot).unwrap().human_controlled, "the returning guest controls slot 2");

        let release_at = server.peers[0].last_seen + SLOT_RESERVATION;
        apply(&mut world, server.poll(release_at - Duration::from_millis(1)));
        assert_eq!(server.peers[0].id, slot, "reservation lasts until the deadline");
        assert!(server.peers[0].disconnected);
        assert!(!world.boss_by_id(slot).unwrap().human_controlled);
        assert_eq!(guest.player_id, Some(slot));
        client.record_diagnostics(release_at);
        assert!(client.network_label().contains("Связь с хостом потеряна"));

        let mut replacement = UdpDriver::client(address, "Replacement".into(), 0).unwrap();
        let SessionMode::Client(new_guest) = &mut replacement.mode else { unreachable!() };
        new_guest.poll(release_at);
        apply(&mut world, server.poll(release_at));
        new_guest.poll(release_at);
        assert_eq!(server.peers.len(), 1);
        assert_eq!(server.peers[0].id, slot);
        assert_eq!(new_guest.player_id, Some(slot));
        assert_ne!(new_guest.credentials.unwrap().resume, original_resume);
        assert!(!new_guest.connected(release_at));
        let boss = world.boss_by_id(slot).unwrap();
        assert!(!boss.human_controlled, "AI retains the reused Boss while the new guest waits");
        assert_eq!(boss.boss_health.current, 400.0);

        server.publish(&world.replication_frame(), release_at);
        new_guest.poll(release_at);
        let baseline = replacement.take_snapshot().expect("replacement baseline");
        replacement.confirm_snapshot(baseline.sequence);
        let SessionMode::Client(new_guest) = &mut replacement.mode else { unreachable!() };
        new_guest.poll(release_at + Duration::from_millis(1));
        apply(&mut world, server.poll(release_at + Duration::from_millis(1)));
        assert!(new_guest.connected(release_at));
        let boss = world.boss_by_id(slot).unwrap();
        assert!(boss.human_controlled && boss.boss_name == "Replacement", "replacement owns slot 2");

        // Closing the room leaves the last rendered state and no authoritative owner.
        drop(host);
        let outage_at = release_at + SNAPSHOT_STALE;
        new_guest.poll(outage_at);
        assert!(!new_guest.connected(outage_at));
        replacement.record_diagnostics(outage_at);
        assert!(replacement.network_label().contains("Нет свежего снимка"));
        let lost_at = release_at + CLIENT_TIMEOUT;
        let SessionMode::Client(new_guest) = &mut replacement.mode else { unreachable!() };
        new_guest.poll(lost_at);
        replacement.record_diagnostics(lost_at);
        assert_eq!(replacement.assigned_player_id(), Some(slot), "only the last known assignment remains");
        assert!(replacement.is_network_client(), "guest never assumes authority");
        assert!(replacement.take_snapshot().is_none());
        assert!(replacement.authoritative_match_outcome().is_none());
        assert!(replacement.network_label().contains("Связь с хостом потеряна"));
    }

    #[test]
    fn lan_rejects_old_session_versions_before_assigning_a_slot() {
        let mut host = UdpDriver::host("127.0.0.1:0").unwrap();
        let mut guest = UdpDriver::client(host.host_local_addr().unwrap(), "Old guest".into(), 0).unwrap();
        let SessionMode::Client(client) = &mut guest.mode else { unreachable!() };
        let SessionMode::Host(server) = &mut host.mode else { unreachable!() };
        let now = Instant::now();
        client.last_hello = now;
        let current = session_version();
        for version in [3, 4, 5, 6, if current == 7 { 8 } else { 7 }] {
            client.notice = None;
            send_control(&client.link, client.host, ControlPacket::Hello {
                version,
                probe: Probe::default(),
                generation: None,
                need_baseline: false,
                nonce: client.nonce,
                resume: None,
                invitation: None,
                name: client.name.clone(),
                skin: client.skin,
            });
            assert!(server.poll(now).is_empty());
            assert!(server.peers.is_empty());
            client.poll(now);
            assert_eq!(
                client.notice.as_deref(),
                Some(format!("Несовместимая версия сети. У хоста {current}, у игрока {current}.").as_str())
            );
            assert_eq!(client.player_id, None);
            assert!(client.credentials.is_none() && client.latest_snapshot.is_none());
        }
        let now = now + Duration::from_millis(500);
        client.poll(now);
        assert!(matches!(server.poll(now).as_slice(), [
            Command::JoinBoss { player_id: PRIMARY_BOSS_ID, ready: false, .. }
        ]));
        client.poll(now);
        assert_eq!(client.player_id, Some(PRIMARY_BOSS_ID));
        assert!(client.notice.is_none());
    }

    #[test]
    fn lan_new_epoch_replaces_projection_before_drawing_reused_ids() {
        use crate::ecs::world::MobEntity;
        use macroquad::prelude::{Vec2, WHITE};

        let (mut host, mut client, slot, mut world) = pair(|host| host.reserve_primary_boss());
        let mut view = ClientProjection::default();
        let start = Instant::now() + SNAPSHOT_INTERVAL;
        let project = |host: &mut UdpDriver, client: &mut UdpDriver, world: &World, view: &mut ClientProjection, now| {
            let SessionMode::Host(server) = &mut host.mode else { unreachable!() };
            let SessionMode::Client(guest) = &mut client.mode else { unreachable!() };
            server.publish(&world.replication_frame(), now);
            guest.poll(now);
            client.present_guest(view, now)
        };
        let origin = Vec2::new(1000.0, 1000.0);
        world.simulation_tick = 2;
        *world.boss_by_id_mut(slot).unwrap().boss_pos = origin;
        world.mobs.push(MobEntity::new_test(77, origin, 1));
        let ray = (origin, origin + Vec2::X * 450.0, 0.28);
        *world.boss_by_id_mut(slot).unwrap().death_ray_active = Some(ray);
        world.replace_replicated_arcs([(origin, origin + Vec2::X * 30.0, 0.22)]);
        project(&mut host, &mut client, &world, &mut view, start);
        assert!(view.bosses.death_ray_active[0].is_some());
        assert_eq!(view.render_frame().effects.lightning_arcs.len(), 1);
        world.boss_by_id_mut(slot).unwrap().death_ray_active.as_mut().unwrap().2 -= 0.1;
        world.replace_replicated_arcs([(origin, origin + Vec2::X * 30.0, 0.12)]);
        world.boss_by_id_mut(slot).unwrap().boss_pos.x += 60.0;
        world.mobs.positions_mut()[0].x += 60.0;
        world.simulation_tick += 2;
        project(&mut host, &mut client, &world, &mut view, start + SNAPSHOT_INTERVAL);
        assert_eq!(view.bosses.boss_pos[0], origin);
        assert_eq!(view.window_ms(), 100);
        view.bosses.waypoints[0].push_back(origin);
        view.effects.add_floating_text(origin, "old".into(), WHITE, 1.0);

        host.begin_match();
        let now = start + 2 * SNAPSHOT_INTERVAL;
        let SessionMode::Client(guest) = &mut client.mode else { unreachable!() };
        guest.poll(now);
        assert_eq!(client.present_guest(&mut view, now), GuestUpdate::Unchanged);
        assert!(!view.ready());
        assert!(view.mobs.is_empty());
        assert!(view.render_frame().effects.lightning_arcs.is_empty());
        assert!(view.bosses.death_ray_active[0].is_none());

        // Even at the same tick and within smoothing distance, this is a fresh baseline.
        let destination = origin + Vec2::X * 80.0;
        *world.boss_by_id_mut(slot).unwrap().boss_pos = destination;
        *world.boss_by_id_mut(slot).unwrap().death_ray_active = Some(ray);
        world.replace_replicated_arcs([]);
        world.mobs.positions_mut()[0] = destination;
        assert_eq!(project(&mut host, &mut client, &world, &mut view, now), GuestUpdate::Baseline);
        assert!(client.network_label().contains("В игре"));
        assert_eq!(view.window_ms(), 0);
        assert_eq!((view.bosses.id[0], view.bosses.boss_pos[0]), (slot, destination));
        assert_eq!((view.mobs.row(0).id, view.mobs.row(0).pos), (77, destination));
        assert!(view.bosses.waypoints[0].is_empty());
        assert!(view.render_frame().effects.floating_texts.is_empty());
        assert!(view.render_frame().effects.lightning_arcs.is_empty());
        assert_eq!(view.bosses.death_ray_active[0], Some(ray));
        assert!(view.spatial_grid.covers_slice(view.mobs.positions(), |&pos| pos));
        let SessionMode::Client(guest) = &client.mode else { unreachable!() };
        assert_eq!(guest.applied_sequence, Some(1));

        // A fresh datagram at a paused tick still carries the original timer.
        world.is_network_paused = true;
        let repeated_at = now + 3 * SNAPSHOT_INTERVAL;
        assert_eq!(project(&mut host, &mut client, &world, &mut view, repeated_at), GuestUpdate::Snapshot);
        assert!(view.is_network_paused);
        assert!(view.bosses.death_ray_active[0].is_none());
    }

    #[test]
    fn lan_v1_projects_equipment_and_accepts_the_displayed_perk_choice() {
        use crate::ecs::components::inventory::{PassiveSlot, PassiveType, PerkChoice, WeaponType};

        let (mut host, mut guest, slot, mut world) = pair(|_| {});
        let mut player = world.boss_by_id_mut(slot).unwrap();
        player.boss_health.current = 713.0;
        *player.boss_dash_cooldown = 0.75;
        *player.pending_level_ups = 2;
        *player.pending_relic_choices = 1;
        *player.perk_offer_id = 300;
        let choices = vec![
            PerkChoice::UpgradeWeapon(WeaponType::WindBlade),
            PerkChoice::UpgradePassive(PassiveType::PrismaticFocus),
        ];
        *player.level_up_options = Some(choices.clone());
        let inventory = &mut player.boss_inventory;
        inventory.level = 9;
        inventory.current_xp = 11.0;
        inventory.xp_to_next_level = 90.0;
        inventory.astral_cloak_charges = 2;
        inventory.weapons.push(crate::content::weapons::get_weapon_def(WeaponType::BladeSquall).initial_slot());
        let weapon = &mut inventory.weapons[1];
        weapon.damage = 77.0;
        weapon.base_cooldown = 1.5;
        weapon.cooldown_timer = 0.25;
        weapon.limit_break_level = 4;
        weapon.bonus_projectiles = 2;
        inventory.passives.push(PassiveSlot { kind: PassiveType::PrismaticFocus, level: 2 });

        let now = Instant::now() + SNAPSHOT_INTERVAL;
        let SessionMode::Host(server) = &mut host.mode else { unreachable!() };
        let SessionMode::Client(client) = &mut guest.mode else { unreachable!() };
        server.publish(&world.replication_frame(), now);
        client.poll(now);
        let mut view = ClientProjection::default();
        assert_eq!(guest.present_guest(&mut view, now), GuestUpdate::Snapshot);
        let player = view.bosses.row(0);
        assert_eq!((player.id, player.boss_health.current, player.boss_dash_cooldown), (slot, 713.0, 0.75));
        assert_eq!((player.pending_level_ups, player.pending_relic_choices, player.perk_offer_id), (2, 1, 300));
        assert_eq!(player.level_up_options.as_ref(), Some(&choices));
        let inventory = &player.boss_inventory;
        assert_eq!((inventory.level, inventory.current_xp, inventory.xp_to_next_level, inventory.astral_cloak_charges), (9, 11.0, 90.0, 2));
        let weapon = &inventory.weapons[1];
        assert_eq!((weapon.kind, weapon.is_evolved, weapon.damage, weapon.base_cooldown, weapon.cooldown_timer, weapon.limit_break_level, weapon.bonus_projectiles),
                   (WeaponType::BladeSquall, true, 77.0, 1.5, 0.25, 4, 2));
        assert_eq!(inventory.get_passive_level(PassiveType::PrismaticFocus), 2);

        guest.send_command(Command::SelectPerk { player_id: slot, choice_index: 1 });
        let SessionMode::Client(client) = &mut guest.mode else { unreachable!() };
        client.poll(now);
        let mut paused = false;
        crate::apply_pending_frame_commands(&mut world, &mut host, &mut paused, &mut Vec::new());
        let player = world.boss_by_id(slot).unwrap();
        assert_eq!(player.boss_inventory.get_passive_level(PassiveType::PrismaticFocus), 3);
        assert_eq!((player.pending_level_ups, player.pending_relic_choices), (2, 0));

        // Do not read the Result yet: deliver a normal retry of this displayed offer.
        let SessionMode::Client(client) = &mut guest.mode else { unreachable!() };
        let action = client.actions.front().expect("result still unread");
        assert_eq!(action.action, PlayerAction::SelectPerk { choice_index: 1, offer: 300 });
        let action_id = action.id;
        let retry_at = action.sent.unwrap() + ACTION_RETRY * 2;
        client.send_updates(retry_at);
        assert_eq!(client.actions.front().map(|a| (a.id, a.sent)), Some((action_id, Some(retry_at))));

        let SessionMode::Host(server) = &mut host.mode else { unreachable!() };
        let sent_before = server.peers[0].flow.tx;
        let commands = server.poll(retry_at);
        assert!(commands.iter().all(|command| !matches!(command, Command::RemoteAction { .. })));
        assert_eq!(server.peers[0].last_result, Some((action_id, true)));
        assert!(server.peers[0].flow.tx > sent_before, "host resends the result for the retry");
        for command in commands { crate::execute_command(&mut world, command); }
        client.poll(retry_at);
        assert!(client.actions.is_empty());
        let player = world.boss_by_id(slot).unwrap();
        assert_eq!(player.boss_inventory.get_passive_level(PassiveType::PrismaticFocus), 3);
        assert_eq!((player.pending_level_ups, player.pending_relic_choices), (2, 0));
    }

    #[test]
    fn invalid_snapshot_preserves_guest_state_until_the_next_valid_update() {
        use macroquad::prelude::Vec2;

        let (mut host, mut client, slot, mut world) = pair(|_| {});
        let (SessionMode::Host(server), SessionMode::Client(guest)) = (&mut host.mode, &mut client.mode)
        else { unreachable!() };
        let slot_pos = world.bosses.boss_pos[0];
        let valid_at = Instant::now() + SNAPSHOT_INTERVAL;
        let mob = crate::ecs::world::MobEntity::new_test(55, slot_pos + Vec2::X * 40.0, 1);
        world.mobs.push(mob.clone());
        world.simulation_tick = 20;
        server.publish(&world.replication_frame(), valid_at);
        guest.poll(valid_at);
        let first_sequence = guest.last_sequence.unwrap();
        let mut view = ClientProjection::default();
        assert!(view.accept(guest.latest_snapshot.take().unwrap(), slot, valid_at));
        guest.applied_sequence = Some(first_sequence);
        assert_eq!(view.mobs.len(), 1);

        // A complete packet with a duplicate entity ID must not refresh the replica.
        world.mobs.push(mob);
        world.simulation_tick = 21;
        let invalid_at = valid_at + SNAPSHOT_INTERVAL;
        server.publish(&world.replication_frame(), invalid_at);
        guest.poll(invalid_at);
        assert!(guest.latest_snapshot.is_none());
        assert_eq!(guest.last_sequence, Some(first_sequence));
        assert_eq!(guest.applied_sequence, Some(first_sequence));
        assert_eq!(guest.last_snapshot_received, Some(valid_at));
        assert_eq!(guest.monitor.tick, Some(20));
        view.advance(invalid_at);
        assert_eq!(view.simulation_tick, 20);
        assert_eq!(view.mobs.len(), 1);

        world.mobs.truncate(1);
        world.mobs.positions_mut()[0] += Vec2::X * 20.0;
        world.simulation_tick = 22;
        let recovered_at = invalid_at + SNAPSHOT_INTERVAL;
        server.publish(&world.replication_frame(), recovered_at);
        guest.poll(recovered_at);
        let snapshot = guest.latest_snapshot.take().expect("next valid update");
        assert_eq!(snapshot.sequence, first_sequence + 2);
        assert!(view.accept(snapshot, slot, recovered_at));
        view.advance(recovered_at + SNAPSHOT_INTERVAL);
        assert_eq!(view.simulation_tick, 22);
        assert_eq!(view.mobs.row(0).pos, world.mobs.row(0).pos);
    }

    #[test]
    fn bounded_decode_and_snapshot_tick() {
        use crate::network::snapshot_codec::MAX_DECOMPRESSED_SNAPSHOT_BYTES;
        use flate2::{Compression, write::ZlibEncoder};
        use std::io::{Read, Write};

        let mut decoder = SnapshotDecoder::default();
        let oversized = vec![b'A'; MAX_DECOMPRESSED_SNAPSHOT_BYTES + 4096];
        let mut encoder = ZlibEncoder::new(b"AVSS\x00\x01".to_vec(), Compression::fast());
        encoder.write_all(&oversized).unwrap();
        assert!(decoder.decode(&encoder.finish().unwrap()).is_none());

        let mut snapshot = WorldSnapshot::from_frame(&World::new().replication_frame(), 23);
        let mut unversioned = ZlibEncoder::new(Vec::new(), Compression::fast());
        postcard::to_io(&snapshot, &mut unversioned).unwrap();
        assert!(decoder.decode(&unversioned.finish().unwrap()).is_none());
        let mut encoder = SnapshotEncoder::default();
        let compressed = encoder.encode(&snapshot).unwrap();
        let mut raw = Vec::new();
        flate2::read::ZlibDecoder::new(&compressed[6..]).read_to_end(&mut raw).unwrap();
        assert_eq!(postcard::from_bytes::<WorldSnapshot>(&raw).unwrap().sequence, 23);
        assert!(decoder.decode(&compressed[..compressed.len() - 1]).is_none());
        assert_eq!(decoder.decode(compressed).unwrap().sequence, 23);
        snapshot.bosses[0].pos.x = f32::NAN;
        assert!(decoder.decode(encoder.encode(&snapshot).unwrap()).is_none());
    }

    #[test]
    fn lan_discrete_actions_wait_for_application_and_ack() {
        let (mut host, mut client, id, _) = pair(UdpDriver::reserve_primary_boss);
        assert_eq!(id, 2);
        client.send_command(Command::TogglePause { player_id: 1, paused: true });
        client.send_command(Command::SpawnSquad { director_id: 1, tier: 1 });
        client.send_command(Command::TogglePause { player_id: id, paused: true });
        client.send_command(Command::TogglePause { player_id: id, paused: false });

        let t = Instant::now();
        let (SessionMode::Host(server), SessionMode::Client(guest)) = (&mut host.mode, &mut client.mode)
        else { panic!("expected host and guest"); };
        for time in [t, t + ACTION_RETRY * 2, t + ACTION_RETRY * 3] {
            guest.poll(time);
            let commands = server.poll(time);
            if time == t {
                assert!(matches!(commands.as_slice(), [Command::RemoteAction { player_id: 2, action_id: 1, action: PlayerAction::Pause { paused: true } }]));
            } else {
                assert!(commands.is_empty(), "Retries may not redeliver an in-flight action");
            }
        }
        host.finish_remote_action(id, 1, true);
        let (SessionMode::Host(server), SessionMode::Client(guest)) = (&mut host.mode, &mut client.mode)
        else { panic!("expected host and guest"); };
        guest.poll(t + ACTION_RETRY * 4); // retries first action, receives host confirmation
        assert!(server.poll(t + ACTION_RETRY * 4).is_empty());
        guest.poll(t + ACTION_RETRY * 5);
        assert!(matches!(server.poll(t + ACTION_RETRY * 5).as_slice(), [
            Command::RemoteAction { player_id: 2, action_id: 2, action: PlayerAction::Pause { paused: false } }
        ]));
    }

    #[test]
    fn lan_reattaches_a_slot_and_resets_actions_on_new_match() {
        let (mut host, mut client, id, mut world) = pair(|_| {});
        assert_eq!(id, 1);
        world.bosses.boss_health[0].current = 400.0;
        world.bosses.boss_inventory[0].current_xp = 31.0;
        world.bosses.input_move_dir[0] = macroquad::prelude::Vec2::X;
        world.bosses.input_dash_pressed[0] = true;
        let SessionMode::Client(guest) = &mut client.mode else { panic!("expected guest"); };
        let old_credentials = guest.credentials.unwrap();
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        guest.link = Link::Udp(socket);
        guest.last_hello = Instant::now() - Duration::from_secs(3);
        client.poll_commands();
        for command in host.poll_commands() { crate::execute_command(&mut world, command); }
        client.poll_commands();
        assert_eq!(client.assigned_player_id(), Some(id));
        assert_eq!(host.rejoin_commands().len(), 1);
        assert_eq!(world.bosses.id[0], id);
        assert_eq!(world.bosses.boss_health[0].current, 400.0);
        assert_eq!(world.bosses.boss_inventory[0].current_xp, 31.0);
        assert!(!world.bosses.human_controlled[0], "reconnecting waits for the new baseline");
        assert!(!world.bosses.input_dash_pressed[0]);
        assert_eq!(world.bosses.input_move_dir[0], macroquad::prelude::Vec2::ZERO);

        client.send_command(Command::TogglePause { player_id: id, paused: true });
        host.begin_match();
        world.simulation_tick = world.match_rules.cap_ticks();
        host.publish_snapshot(&world.replication_frame());
        client.poll_commands();
        assert_eq!(client.authoritative_match_outcome(), Some(MatchOutcome::BossTeamWon));
        let SessionMode::Client(guest) = &client.mode else { panic!("expected guest"); };
        let new_credentials = guest.credentials.unwrap();
        assert_eq!(old_credentials.resume, new_credentials.resume);
        assert_ne!(old_credentials.epoch, new_credentials.epoch);
        assert!(guest.actions.is_empty());
    }

    #[test]
    fn lan_ignores_duplicate_and_late_input_and_neutralizes_a_stalled_peer() {
        let (mut host, mut client, id, _) = pair(|_| {});
        let (SessionMode::Host(server), SessionMode::Client(guest)) = (&mut host.mode, &mut client.mode)
        else { panic!("expected host and guest"); };
        let t = Instant::now();
        for seq in [20, 18, 20, 19] {
            send_control(&guest.link, guest.host, ControlPacket::Input {
                credentials: guest.credentials.unwrap(), seq,
                move_dir: NetVec2 { x: (seq - 18) as f32 * 0.5, y: 0.0 }, aim_dir: ZERO,
            });
        }
        assert!(matches!(server.poll(t).as_slice(), [Command::BossInput { player_id, move_dir, .. }]
            if *player_id == id && move_dir.x == 1.0));
        assert!(matches!(server.poll(t + INPUT_TIMEOUT + INPUT_INTERVAL).as_slice(),
            [Command::BossInput { player_id, move_dir, .. }] if *player_id == id && move_dir.x == 0.0));
        assert!(server.poll(t + INPUT_TIMEOUT + INPUT_INTERVAL * 2).is_empty());
    }

    #[test]
    fn snapshot_reassembly_recovers_after_loss_with_reordering_and_duplicates() {
        let (_, mut client, _, _) = pair(|_| {});
        let SessionMode::Client(guest) = &mut client.mode else { panic!("expected guest"); };
        let credentials = guest.credentials.unwrap();
        let now = Instant::now();
        let datagram = |sequence: u32, index: u16, payload: &[u8]| {
            let mut packet = Vec::with_capacity(HEADER_LEN + payload.len());
            packet.extend_from_slice(&SNAPSHOT_MAGIC);
            packet.extend_from_slice(&credentials.room);
            packet.extend_from_slice(&credentials.epoch.to_be_bytes());
            packet.extend_from_slice(&sequence.to_be_bytes());
            packet.extend_from_slice(&credentials.generation.to_be_bytes());
            packet.extend_from_slice(&index.to_be_bytes());
            packet.extend_from_slice(&3u16.to_be_bytes());
            packet.extend_from_slice(payload);
            packet
        };
        let first = [b'a'; SNAPSHOT_CHUNK_PAYLOAD];
        let second = [b'b'; SNAPSHOT_CHUNK_PAYLOAD];
        assert!(guest.receive_fragment(&datagram(10, 0, &first), now).is_none());
        assert!(guest.receive_fragment(&datagram(10, 2, b"old"), now).is_none());
        // The middle chunk of 10 never arrives. Interleaved newer snapshots can still finish.
        assert!(guest.receive_fragment(&datagram(11, 2, b"tail"), now).is_none());
        assert!(guest.receive_fragment(&datagram(11, 2, b"tail"), now).is_none());
        assert!(guest.receive_fragment(&datagram(11, 0, &first), now).is_none());
        let (sequence, data) = guest.receive_fragment(&datagram(11, 1, &second), now).unwrap();
        assert_eq!(sequence, 11);
        assert_eq!(data, [&first[..], &second, b"tail"].concat());
        guest.poll(now + SNAPSHOT_DEADLINE + INPUT_INTERVAL);
        assert!(guest.pending_snapshots.is_empty());
    }

    #[test]
    fn snapshot_parity_recovers_one_missing_data_chunk_including_short_tail() {
        let (_, mut client, _, _) = pair(|_| {});
        let SessionMode::Client(guest) = &mut client.mode else { panic!("expected guest"); };
        let credentials = guest.credentials.unwrap();
        let now = Instant::now();
        let first = [0x19; SNAPSHOT_CHUNK_PAYLOAD];
        let second = [0x2a; SNAPSHOT_CHUNK_PAYLOAD];
        let tail = b"short last chunk";
        let parts: [&[u8]; 3] = [&first, &second, tail];
        let expected = parts.concat();
        let mut parity = [0; SNAPSHOT_CHUNK_PAYLOAD];
        for part in parts {
            xor_fragment(&mut parity, part);
        }
        let datagram = |sequence: u32, index: usize, body: &[u8]| {
            let mut bytes = Vec::with_capacity(HEADER_LEN + body.len());
            bytes.extend_from_slice(&SNAPSHOT_MAGIC);
            bytes.extend_from_slice(&credentials.room);
            bytes.extend_from_slice(&credentials.epoch.to_be_bytes());
            bytes.extend_from_slice(&sequence.to_be_bytes());
            bytes.extend_from_slice(&credentials.generation.to_be_bytes());
            bytes.extend_from_slice(&(index as u16).to_be_bytes());
            bytes.extend_from_slice(&(parts.len() as u16).to_be_bytes());
            bytes.extend_from_slice(body);
            bytes
        };
        let parity_index = parts.len() + tail.len() - 1;
        for missing in 0..parts.len() {
            let sequence = 100 + missing as u32;
            let parity = datagram(sequence, parity_index, &parity);
            assert!(guest.receive_fragment(&parity, now).is_none());
            let mut data = (0..parts.len()).rev().filter(|&index| index != missing);
            let first_index = data.next().unwrap();
            let first = datagram(sequence, first_index, parts[first_index]);
            assert!(guest.receive_fragment(&first, now).is_none());
            assert!(guest.receive_fragment(&first, now).is_none());
            let last_index = data.next().unwrap();
            let last = datagram(sequence, last_index, parts[last_index]);
            assert_eq!(guest.receive_fragment(&last, now), Some((sequence, expected.clone())));
        }
        let bad_index = parts.len() + SNAPSHOT_CHUNK_PAYLOAD;
        assert!(guest.receive_fragment(&datagram(103, bad_index, &parity), now).is_none());
        assert!(!guest.pending_snapshots.contains_key(&103));
    }

    #[cfg(feature = "iroh-net")]
    #[test]
    fn shared_session_and_snapshot_roundtrip_over_direct_iroh() {
        check_iroh_session(false, Duration::from_secs(5));
    }

    #[cfg(feature = "iroh-net")]
    #[test]
    #[ignore = "requires access to the public iroh relay"]
    fn shared_session_and_snapshot_roundtrip_over_public_relay() {
        check_iroh_session(true, Duration::from_secs(16));
    }

    #[cfg(feature = "iroh-net")]
    #[test]
    #[ignore = "requires public iroh discovery services"]
    fn iroh_invitation_discovers_host_by_public_endpoint_id() {
        let host = UdpDriver::host_iroh().unwrap();
        let invite = host.invitation_code().unwrap();
        let client = UdpDriver::client_iroh(invite, "Guest".into(), 0).unwrap();
        wait_for_iroh_match(host, client, None, Duration::from_secs(20));
    }

    #[cfg(feature = "iroh-net")]
    fn check_iroh_session(relay_only: bool, timeout: Duration) {
        let (host_link, client_link, host_id) = super::super::iroh_link::IrohLink::local_pair(relay_only).unwrap();
        let token = [1; 16];
        let host = UdpDriver::new_host(Link::Iroh(host_link), Some(token), None).unwrap();
        let client = UdpDriver::new_client(Link::Iroh(client_link), Address::Iroh(host_id), Some(token), "Guest".into(), 0).unwrap();
        wait_for_iroh_match(host, client, Some(if relay_only { "relay" } else { "direct" }), timeout);
    }

    #[cfg(feature = "iroh-net")]
    fn wait_for_iroh_match(host: UdpDriver, client: UdpDriver, expected_route: Option<&str>, timeout: Duration) {
        let host = WindowNetwork::start(host).unwrap();
        let client = WindowNetwork::start(client).unwrap();
        let world = World::new();
        let mut view = ClientProjection::default();
        let start = Instant::now();
        let mut prepared = false;
        let mut ready = false;
        let mut baseline_sequence = None;
        while start.elapsed() < timeout {
            for command in host.lock().poll_commands() {
                match command {
                    Command::JoinBoss { player_id: 1, ready: false, .. } => prepared = true,
                    Command::JoinBoss { player_id: 1, ready: true, .. } => ready = true,
                    _ => {}
                }
            }
            host.lock().publish_snapshot(&world.replication_frame());
            let mut client = client.lock();
            if client.present_guest(&mut view, Instant::now()) != GuestUpdate::Unchanged {
                assert!(prepared);
                assert_eq!(view.render_frame().state.bosses.id[0], 1);
                assert_eq!(client.assigned_player_id(), Some(1));
                let SessionMode::Client(guest) = &client.mode else { unreachable!() };
                let sequence = guest.applied_sequence.expect("projected iroh snapshot");
                let baseline = *baseline_sequence.get_or_insert(sequence);
                if ready && newer_sequence(sequence, baseline) {
                    if expected_route.is_none_or(|route| client.network_label().contains(route) && host.lock().network_label().contains(route)) {
                        return;
                    }
                }
            }
            drop(client);
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("iroh guest did not reach the first authoritative snapshot");
    }
}
