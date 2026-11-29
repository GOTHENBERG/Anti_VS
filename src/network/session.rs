use std::collections::{HashMap, VecDeque};
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::ecs::world::{MAX_BOSSES, PRIMARY_BOSS_ID, PlayerId, ReplicationFrame, World, valid_boss_id};
use crate::network::snapshot::{SnapshotBuilder, SnapshotDetail, SnapshotInterpolation, WorldSnapshot};
use crate::network::snapshot_codec::{MAX_SNAPSHOT_BYTES, SnapshotDecoder, SnapshotEncoder};
use crate::protocol::commands::{Command, MatchOutcome, NetVec2, PlayerAction};

const PROTOCOL_VERSION: u16 = 2;
const SNAPSHOT_INTERVAL: Duration = Duration::from_millis(100);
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
pub(crate) const SNAPSHOT_CHUNK_PAYLOAD: usize = 1100;
pub(crate) const SNAPSHOT_HEADER_LEN: usize = 32;
const HEADER_LEN: usize = SNAPSHOT_HEADER_LEN;
const MAX_DATAGRAM: usize = HEADER_LEN + SNAPSHOT_CHUNK_PAYLOAD;
pub(super) const SNAPSHOT_MAGIC: [u8; 4] = *b"AVS2";
#[cfg(feature = "iroh-net")]
pub(super) const MAX_BASELINE_PACKET: usize = BASELINE_HEADER_LEN + MAX_SNAPSHOT_BYTES;
#[cfg(feature = "iroh-net")]
const BASELINE_HEADER_LEN: usize = 28;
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

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Credentials {
    room: Capability,
    epoch: u32,
    resume: Capability,
}

#[derive(Serialize, Deserialize)]
enum ControlPacket {
    Hello {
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

fn send_control(link: &Link, to: Address, packet: ControlPacket) {
    if let Ok(bytes) = serde_json::to_vec(&packet) {
        if bytes.len() <= MAX_DATAGRAM {
            link.send(to, &bytes);
        }
    }
}

fn newer_sequence(candidate: u32, previous: u32) -> bool {
    let distance = candidate.wrapping_sub(previous);
    distance > 0 && distance <= u32::MAX / 2
}

#[derive(Clone, Copy)]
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
    action_to_deliver: Option<(u64, PlayerAction)>,
    in_flight: Option<u64>,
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
        self.ready = false;
        self.first_baseline = None;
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
    encoder: Option<SnapshotEncoder>,
    adaptive_detail: bool,
    #[cfg(test)]
    snapshot_parity: bool,
}

impl HostState {
    fn result(&self, to: Address, id: u64, accepted: bool) {
        send_control(
            &self.link,
            to,
            ControlPacket::Result {
                room: self.room,
                epoch: self.epoch,
                id,
                accepted,
            },
        );
    }

    fn credentials_match(&self, address: Address, credentials: Credentials) -> Option<usize> {
        if credentials.room != self.room || credentials.epoch != self.epoch {
            return None;
        }
        self.peers.iter().position(|peer| {
            peer.address == address && peer.resume == credentials.resume && !peer.disconnected
        })
    }

    fn hello(
        &mut self,
        address: Address,
        nonce: Capability,
        resume: Option<Capability>,
        name: String,
        skin: u8,
        now: Instant,
    ) {
        let index = self.peers.iter().position(|peer| {
            Some(peer.resume) == resume
                || (peer.address == address && peer.nonce == nonce)
        });
        let index = if let Some(index) = index {
            // A signed transport connection or the session capability allows an address change.
            let peer = &mut self.peers[index];
            let needs_baseline = peer.disconnected || peer.address != address;
            peer.address = address;
            peer.nonce = nonce;
            peer.last_seen = now;
            if needs_baseline {
                peer.disconnected = false;
                peer.require_baseline();
                peer.next_input = None;
                peer.last_input = None;
                self.inbox.push(peer.join());
            }
            index
        } else {
            let first_slot = PRIMARY_BOSS_ID + u8::from(self.primary_reserved);
            let Some(id) = (first_slot..=MAX_BOSSES as PlayerId).find(|id| self.peers.iter().all(|peer| peer.id != *id)) else {
                send_control(&self.link, address, ControlPacket::RejectJoin { nonce, room_full: true });
                return;
            };
            let Ok(resume) = new_capability() else { return; };
            let peer = Peer {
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
            self.inbox.push(peer.join());
            let index = self.peers.partition_point(|peer| peer.id < id);
            self.peers.insert(index, peer);
            index
        };
        let peer = &self.peers[index];
        send_control(
            &self.link,
            address,
            ControlPacket::Welcome {
                version: PROTOCOL_VERSION,
                nonce,
                credentials: Credentials {
                    room: self.room,
                    epoch: self.epoch,
                    resume: peer.resume,
                },
                player_id: peer.id,
            },
        );
    }

    fn poll_into(&mut self, now: Instant, batch: &mut Vec<Command>) {
        for peer in &self.peers {
            if !peer.disconnected && now.duration_since(peer.last_seen) >= SLOT_RESERVATION {
                self.inbox.push(Command::DisconnectBoss { player_id: peer.id });
            }
        }
        self.peers
            .retain(|peer| now.duration_since(peer.last_seen) < SLOT_RESERVATION);

        let mut buffer = [0u8; MAX_DATAGRAM + 1];
        for _ in 0..MAX_PACKETS_PER_POLL {
            let Some((length, address)) = self.link.recv(&mut buffer) else {
                break;
            };
            if length > MAX_DATAGRAM {
                continue;
            }
            let Ok(control) = serde_json::from_slice::<ControlPacket>(&buffer[..length]) else {
                continue;
            };
            match control {
                ControlPacket::Hello {
                    version, nonce, resume, invitation, name, skin,
                } => {
                    if version != PROTOCOL_VERSION {
                        send_control(
                            &self.link,
                            address,
                            ControlPacket::RejectVersion { supported: PROTOCOL_VERSION, nonce },
                        );
                    } else if self.invitation == invitation {
                        self.hello(address, nonce, resume, name, skin, now);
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
                    if !peer.ready {
                        continue;
                    }
                    peer.last_seen = now;
                    if let Some((previous, accepted)) = peer.last_result {
                        if id == previous {
                            self.result(address, id, accepted);
                            continue;
                        }
                    }
                    let expected = peer.last_result.map_or(1, |(previous, _)| previous.saturating_add(1));
                    if id == expected && peer.in_flight.is_none() && peer.action_to_deliver.is_none() {
                        peer.action_to_deliver = Some((id, action));
                    }
                }
                ControlPacket::ConfirmSnapshot { credentials, sequence, coverage } => {
                    let Some(index) = self.credentials_match(address, credentials) else { continue; };
                    let peer = &mut self.peers[index];
                    if newer_sequence(sequence, self.sequence) {
                        continue;
                    }
                    if !peer.ready
                        && peer.first_baseline.is_some_and(|base| sequence == base || newer_sequence(sequence, base))
                    {
                        peer.ready = true;
                        self.inbox.push(peer.join());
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
            if !peer.disconnected && now.duration_since(peer.last_seen) > CLIENT_TIMEOUT {
                peer.disconnected = true;
                peer.require_baseline();
                peer.next_input = None;
                peer.last_input = None;
                peer.action_to_deliver = None;
                self.inbox.push(Command::DisconnectBoss { player_id: peer.id });
                continue;
            }
            if let Some(input) = peer.next_input.take() {
                self.inbox.push(input.command(peer.id));
            } else if peer.last_input.is_some_and(|last| now.duration_since(last) > INPUT_TIMEOUT) {
                peer.last_input = None;
                self.inbox.push(Input { move_dir: ZERO, aim_dir: ZERO }.command(peer.id));
            }
            if let Some((id, action)) = peer.action_to_deliver.take() {
                peer.in_flight = Some(id);
                self.inbox.push(Command::RemoteAction { player_id: peer.id, action_id: id, action });
            }
        }
        std::mem::swap(&mut self.inbox, batch);
    }

    #[cfg(test)]
    fn poll(&mut self, now: Instant) -> Vec<Command> {
        let mut batch = Vec::new();
        self.poll_into(now, &mut batch);
        batch
    }

    fn publish(&mut self, frame: &ReplicationFrame<'_>, now: Instant) {
        if now.duration_since(self.last_snapshot) < SNAPSHOT_INTERVAL
            || !self.peers.iter().any(|peer| !peer.disconnected)
        {
            return;
        }
        self.last_snapshot = now;
        self.sequence = self.sequence.wrapping_add(1);
        let mut packet = [0; MAX_DATAGRAM];
        packet[..4].copy_from_slice(&SNAPSHOT_MAGIC);
        packet[4..20].copy_from_slice(&self.room);
        packet[20..24].copy_from_slice(&self.epoch.to_be_bytes());
        packet[24..28].copy_from_slice(&self.sequence.to_be_bytes());
        let outcome = if !frame.state().bosses.iter().any(|boss| boss.boss_health.is_alive()) {
            Some(MatchOutcome::DirectorWon)
        } else if frame.simulation_tick >= frame.match_rules.cap_ticks() {
            Some(MatchOutcome::BossTeamWon)
        } else {
            None
        };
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
        let recipient_count = self.peers.iter().filter(|peer| snapshot_due(peer)).count();
        for peer in self.peers.iter_mut().filter(|peer| !peer.disconnected) {
            if let Some(outcome) = outcome {
                send_control(&self.link, peer.address, ControlPacket::MatchFinished {
                    room: self.room, epoch: self.epoch, outcome,
                });
            }
            if !snapshot_due(peer) {
                continue;
            }
            let snapshot = self.snapshot_builder.build(frame, self.sequence, Some(peer.id), peer.detail, recipient_count);
            let Some(compressed) = self.encoder.get_or_insert_with(SnapshotEncoder::default).encode(snapshot)
            else { continue; };
            if !peer.ready {
                peer.first_baseline.get_or_insert(self.sequence);
                #[cfg(feature = "iroh-net")]
                if let (Link::Iroh(link), Address::Iroh(address)) = (&self.link, peer.address) {
                    peer.last_baseline_sent = Some(now);
                    link.send_baseline(address, &packet[..BASELINE_HEADER_LEN], compressed);
                    continue;
                }
            }
            let count = compressed.len().div_ceil(SNAPSHOT_CHUNK_PAYLOAD);
            let send_parity = parity_enabled && peer.ready && peer.detail != SnapshotDetail::Full
                && (2..=MAX_PARITY_DATA_CHUNKS).contains(&count);
            let mut parity = [0; SNAPSHOT_CHUNK_PAYLOAD];
            for (index, bytes) in compressed.chunks(SNAPSHOT_CHUNK_PAYLOAD).enumerate() {
                packet[28..30].copy_from_slice(&(index as u16).to_be_bytes());
                packet[30..32].copy_from_slice(&(count as u16).to_be_bytes());
                packet[HEADER_LEN..HEADER_LEN + bytes.len()].copy_from_slice(bytes);
                self.link.send(peer.address, &packet[..HEADER_LEN + bytes.len()]);
                if send_parity {
                    xor_fragment(&mut parity, bytes);
                }
            }
            if send_parity {
                // The index range above count stores the final data chunk length minus one.
                // Clients with the previous wire reader simply discard this optional datagram.
                let last_chunk_len = compressed.len() - (count - 1) * SNAPSHOT_CHUNK_PAYLOAD;
                let parity_index = (count + last_chunk_len - 1) as u16;
                packet[28..30].copy_from_slice(&parity_index.to_be_bytes());
                packet[HEADER_LEN..].copy_from_slice(&parity);
                self.link.send(peer.address, &packet);
            }
        }
    }
}

struct PendingAction {
    id: u64,
    action: PlayerAction,
    sent: Option<Instant>,
}

struct ClientState {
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
    pending_input: Option<Input>,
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
    interpolation: SnapshotInterpolation,
    notice: Option<String>,
    outcome: Option<MatchOutcome>,
    coverage_bits: u16,
    coverage_span: u32,
    decoder: Option<SnapshotDecoder>,
}

impl ClientState {
    fn connected(&self, now: Instant) -> bool {
        self.player_id.is_some()
            && self.last_snapshot_received.is_some_and(|received| now.duration_since(received) < SNAPSHOT_STALE)
    }

    fn reset_epoch(&mut self) {
        self.input_seq = 0;
        self.pending_input = None;
        self.next_action = 1;
        self.actions.clear();
        self.local_offer = None;
        self.pending_snapshots.clear();
        self.latest_snapshot = None;
        self.last_sequence = None;
        self.last_snapshot_received = None;
        self.applied_sequence = None;
        self.confirmed_at = None;
        self.interpolation = SnapshotInterpolation::default();
        self.outcome = None;
        self.coverage_bits = 0;
        self.coverage_span = 0;
    }

    fn enqueue_action(&mut self, action: PlayerAction) {
        if self.actions.len() >= MAX_PENDING_ACTIONS {
            self.notice = Some("Очередь действий заполнена, дождитесь связи с хостом".into());
            return;
        }
        self.actions.push_back(PendingAction { id: self.next_action, action, sent: None });
        self.next_action += 1;
    }

    fn send(&mut self, command: Command) {
        match command {
            Command::BossInput { player_id, move_dir, aim_dir, dash_pressed }
                if Some(player_id) == self.player_id && move_dir.is_finite() && aim_dir.is_finite() =>
            {
                self.pending_input = Some(Input { move_dir, aim_dir });
                if dash_pressed && self.connected(Instant::now()) {
                    self.enqueue_action(PlayerAction::Dash);
                }
            }
            Command::TogglePause { player_id, paused } if Some(player_id) == self.player_id => {
                if self.connected(Instant::now()) {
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
        let is_connected = self.connected(now);
        let hello_interval = if is_connected { Duration::from_secs(2) } else { Duration::from_millis(500) };
        if now.duration_since(self.last_hello) >= hello_interval {
            self.last_hello = now;
            send_control(
                &self.link,
                self.host,
                ControlPacket::Hello {
                    version: PROTOCOL_VERSION,
                    nonce: self.nonce,
                    resume: self.credentials.map(|credentials| credentials.resume),
                    invitation: self.invitation,
                    name: self.name.clone(),
                    skin: self.skin,
                },
            );
        }

        let Some(credentials) = self.credentials else { return; };
        if let Some(sequence) = self.applied_sequence {
            if self.confirmed_at.is_none_or(|time| now.duration_since(time) >= Duration::from_millis(500)) {
                self.confirmed_at = Some(now);
                let coverage = (self.coverage_span == COVERAGE_WINDOW)
                    .then(|| (self.coverage_bits.count_ones() * 100 / COVERAGE_WINDOW) as u8);
                send_control(&self.link, self.host, ControlPacket::ConfirmSnapshot { credentials, sequence, coverage });
            }
        }
        if now.duration_since(self.last_input) >= INPUT_INTERVAL {
            self.last_input = now;
            if let Some(input) = self.pending_input.take() {
                self.input_seq = self.input_seq.wrapping_add(1);
                send_control(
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
                send_control(
                    &self.link,
                    self.host,
                    ControlPacket::Action { credentials, id: action.id, action: action.action },
                );
            }
        }
    }

    fn receive_control(&mut self, control: ControlPacket, now: Instant) {
        match control {
            ControlPacket::Welcome { version, nonce, credentials, player_id }
                if version == PROTOCOL_VERSION && nonce == self.nonce && valid_boss_id(player_id) =>
            {
                if let Some(previous) = self.credentials {
                    if previous.room != credentials.room {
                        if Some(credentials.room) == self.retired_room || self.connected(now) {
                            return;
                        }
                        self.retired_room = Some(previous.room);
                        self.reset_epoch();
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
                    }
                }
                self.credentials = Some(credentials);
                self.player_id = Some(player_id);
                self.notice = None;
            }
            ControlPacket::RejectVersion { supported, nonce } if nonce == self.nonce => {
                self.notice = Some(format!(
                    "Несовместимая версия сети. У хоста {supported}, у игрока {PROTOCOL_VERSION}."
                ));
            }
            ControlPacket::RejectJoin { nonce, room_full } if nonce == self.nonce => {
                self.notice = Some(if room_full { "В комнате нет свободных мест" } else { "Приглашение не принято хостом" }.into());
            }
            ControlPacket::Result { room, epoch, id, accepted } => {
                let current_matches = self.credentials.is_some_and(|c| c.room == room && c.epoch == epoch);
                if current_matches && self.actions.front().is_some_and(|action| action.id == id) {
                    self.actions.pop_front();
                    if !accepted {
                        self.notice = Some("Хост отклонил действие".into());
                    }
                }
            }
            ControlPacket::MatchFinished { room, epoch, outcome }
                if self.credentials.is_some_and(|credentials| credentials.room == room && credentials.epoch == epoch) =>
            {
                self.outcome.get_or_insert(outcome);
            }
            _ => {}
        }
    }

    fn receive_fragment(&mut self, bytes: &[u8], now: Instant) -> Option<(u32, Vec<u8>)> {
        let credentials = self.credentials?;
        let (header, body) = bytes.split_at_checked(HEADER_LEN)?;
        if header[4..20] != credentials.room
            || u32::from_be_bytes(header[20..24].try_into().ok()?) != credentials.epoch
            || body.is_empty()
            || body.len() > SNAPSHOT_CHUNK_PAYLOAD
        {
            return None;
        }
        let sequence = u32::from_be_bytes(header[24..28].try_into().ok()?);
        if self.last_sequence.is_some_and(|last| !newer_sequence(sequence, last)) {
            return None;
        }
        let index = u16::from_be_bytes(header[28..30].try_into().ok()?);
        let count = u16::from_be_bytes(header[30..32].try_into().ok()?);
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
        if !self.pending_snapshots.contains_key(&sequence)
            && self.pending_snapshots.len() >= MAX_PENDING_SNAPSHOTS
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
        self.pending_snapshots.retain(|_, pending| now.duration_since(pending.created) < SNAPSHOT_DEADLINE);
        self.send_updates(now);
        let mut buffer = [0u8; MAX_DATAGRAM + 1];
        let mut complete = None;
        for _ in 0..MAX_PACKETS_PER_POLL {
            let Some((length, address)) = self.link.recv(&mut buffer) else {
                break;
            };
            if address != self.host || length > MAX_DATAGRAM {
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
                let old = self.credentials.map(|c| (c.room, c.epoch, c.resume));
                self.receive_control(control, now);
                if old != self.credentials.map(|c| (c.room, c.epoch, c.resume)) {
                    complete = None;
                }
            }
        }
        #[cfg(feature = "iroh-net")]
        if let Link::Iroh(link) = &mut self.link {
            for _ in 0..2 {
                let Some((address, data)) = link.recv_baseline() else { break; };
                let Some(credentials) = self.credentials else { continue; };
                let Some((header, payload)) = data.split_at_checked(BASELINE_HEADER_LEN) else { continue; };
                if Address::Iroh(address) != self.host || !header.starts_with(&SNAPSHOT_MAGIC)
                    || header[4..20] != credentials.room
                    || header[20..24] != credentials.epoch.to_be_bytes()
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
        // Decode at most one snapshot in each rendered frame and discard older assemblies.
        if let Some((sequence, data)) = complete {
            if let Some(snapshot) = self.decoder.get_or_insert_with(SnapshotDecoder::default).decode(&data) {
                if snapshot.sequence == sequence
                    && snapshot.bosses.iter().any(|boss| Some(boss.id) == self.player_id)
                    && self.last_sequence.is_none_or(|last| newer_sequence(snapshot.sequence, last))
                {
                    self.pending_snapshots.retain(|&seq, _| newer_sequence(seq, sequence));
                    let distance = self.last_sequence.map_or(1, |last| sequence.wrapping_sub(last));
                    self.coverage_bits = self.coverage_bits.checked_shl(distance).unwrap_or(0) | 1;
                    self.coverage_span = (self.coverage_span + distance.min(COVERAGE_WINDOW)).min(COVERAGE_WINDOW);
                    self.last_sequence = Some(snapshot.sequence);
                    self.last_snapshot_received = Some(now);
                    self.interpolation.push(&snapshot, now);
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
}

impl UdpDriver {
    pub fn local() -> Self { Self { mode: SessionMode::Local(Vec::new()) } }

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
        Ok(Self { mode: SessionMode::Host(Box::new(HostState {
            link,
            room: new_capability()?,
            epoch: 1,
            invitation,
            invite_code,
            primary_reserved: false,
            peers: Vec::with_capacity(MAX_BOSSES),
            inbox: Vec::new(),
            last_snapshot: Instant::now() - SNAPSHOT_INTERVAL,
            sequence: 0,
            snapshot_builder: SnapshotBuilder::default(),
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
        let now = Instant::now();
        Ok(Self { mode: SessionMode::Client(Box::new(ClientState {
            link, host, name: name.chars().take(32).collect(), skin: skin % 5,
            nonce: new_capability()?, invitation, credentials: None, retired_room: None, player_id: None,
            last_hello: now - Duration::from_secs(2), last_input: now, pending_input: None, input_seq: 0,
            next_action: 1, actions: VecDeque::new(), local_offer: None, pending_snapshots: HashMap::new(),
            latest_snapshot: None, last_sequence: None, last_snapshot_received: None,
            applied_sequence: None, confirmed_at: None,
            interpolation: SnapshotInterpolation::default(), notice: None, outcome: None,
            coverage_bits: 0, coverage_span: 0, decoder: None,
        })) })
    }

    pub fn invitation_code(&self) -> Option<&str> {
        if let SessionMode::Host(host) = &self.mode { host.invite_code.as_deref() } else { None }
    }

    #[cfg(test)]
    fn host_local_addr(&self) -> Option<SocketAddr> {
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

impl super::driver::NetworkDriver for UdpDriver {
    fn send_command(&mut self, command: Command) {
        match &mut self.mode {
            SessionMode::Local(inbox) => inbox.push(command),
            SessionMode::Host(host) => host.inbox.push(command),
            SessionMode::Client(client) => client.send(command),
        }
    }

    fn poll_commands_into(&mut self, batch: &mut Vec<Command>) {
        batch.clear();
        match &mut self.mode {
            SessionMode::Local(inbox) => std::mem::swap(inbox, batch),
            SessionMode::Host(host) => host.poll_into(Instant::now(), batch),
            SessionMode::Client(client) => client.poll(Instant::now()),
        }
    }

    fn is_network_client(&self) -> bool { matches!(self.mode, SessionMode::Client(_)) }
    fn is_network_host(&self) -> bool { matches!(self.mode, SessionMode::Host(_)) }
    fn is_networked(&self) -> bool { !matches!(self.mode, SessionMode::Local(_)) }
    fn is_network_connected(&self) -> bool {
        match &self.mode {
            SessionMode::Client(client) => client.connected(Instant::now()),
            _ => true,
        }
    }
    fn assigned_player_id(&self) -> Option<PlayerId> {
        if let SessionMode::Client(client) = &self.mode { client.player_id } else { None }
    }

    fn take_snapshot(&mut self) -> Option<WorldSnapshot> {
        let SessionMode::Client(client) = &mut self.mode else { return None; };
        let snapshot = client.latest_snapshot.take()?;
        client.local_offer = snapshot.bosses.iter().find(|boss| Some(boss.id) == client.player_id)
            .and_then(|boss| boss.level_up_options.as_ref().map(|_| boss.perk_offer_id));
        Some(snapshot)
    }

    fn confirm_snapshot(&mut self, sequence: u32) {
        if let SessionMode::Client(client) = &mut self.mode {
            if client.last_sequence == Some(sequence) {
                client.applied_sequence = Some(sequence);
            }
        }
    }

    fn publish_snapshot(&mut self, frame: &ReplicationFrame<'_>) {
        if let SessionMode::Host(host) = &mut self.mode {
            host.publish(frame, Instant::now());
        }
    }

    fn advance_presentation(&mut self, world: &mut World) {
        if let SessionMode::Client(client) = &mut self.mode {
            client.interpolation.apply(world, Instant::now());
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
            host.last_snapshot = Instant::now() - SNAPSHOT_INTERVAL;
            for peer in &mut host.peers {
                peer.reset_input_and_actions();
                peer.require_baseline();
                if !peer.disconnected {
                    send_control(
                        &host.link, peer.address,
                        ControlPacket::Welcome {
                            version: PROTOCOL_VERSION,
                            nonce: peer.nonce,
                            credentials: Credentials { room: host.room, epoch: host.epoch, resume: peer.resume },
                            player_id: peer.id,
                        },
                    );
                }
            }
        }
    }

    fn finish_remote_action(&mut self, player_id: PlayerId, action_id: u64, accepted: bool) {
        if let SessionMode::Host(host) = &mut self.mode {
            if let Some(peer) = host.peers.iter_mut().find(|peer| peer.id == player_id && peer.in_flight == Some(action_id)) {
                peer.in_flight = None;
                peer.last_result = Some((action_id, accepted));
                let address = peer.address;
                host.result(address, action_id, accepted);
            }
        }
    }
}

#[cfg(test)]
#[path = "acceptance.rs"]
mod acceptance;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::driver::NetworkDriver;

    fn pair(overrides: impl FnOnce(&mut UdpDriver)) -> (UdpDriver, UdpDriver, PlayerId, World) {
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
        for boss_host in [false, true] {
            let mut host = UdpDriver::host("127.0.0.1:0").unwrap();
            if boss_host { host.reserve_primary_boss(); }
            let mut world = World::new();
            world.bosses[0].human_controlled = boss_host;
            world.bosses[0].boss_health.current = 713.0;
            world.bosses[0].boss_inventory.current_xp = 19.0;
            world.simulation_tick = 40;
            world.game_time = crate::core::time::ticks_to_seconds(40);
            crate::content::structures::spawn_corner_obelisks(&mut world);
            let full_health = world.structures[0].health.max;

            let address = host.host_local_addr().unwrap();
            let guests = MAX_BOSSES - usize::from(boss_host);
            let mut clients: Vec<_> = (0..=guests)
                .map(|index| UdpDriver::client(address, format!("Guest {index}"), 0).unwrap())
                .collect();
            let start = Instant::now();
            let SessionMode::Host(server) = &mut host.mode else { unreachable!() };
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
            assert_eq!(world.bosses[0].id, PRIMARY_BOSS_ID);
            assert_eq!(world.bosses[0].boss_health.current, 713.0);
            assert_eq!(world.bosses[0].boss_inventory.current_xp, 19.0);
            assert!((world.structures[0].health.max / full_health - MAX_BOSSES as f32).abs() < 1e-5);
        }
    }

    #[test]
    fn bounded_decode_and_snapshot_tick() {
        use crate::network::snapshot_codec::MAX_DECOMPRESSED_SNAPSHOT_BYTES;
        use flate2::{Compression, write::ZlibEncoder};
        use std::io::{Read, Write};

        let mut decoder = SnapshotDecoder::default();
        let oversized = vec![b'A'; MAX_DECOMPRESSED_SNAPSHOT_BYTES + 4096];
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&oversized).unwrap();
        assert!(decoder.decode(&encoder.finish().unwrap()).is_none());

        let mut snapshot = WorldSnapshot::from_frame(&World::new().replication_frame(), 23);
        let mut old_encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
        postcard::to_io(&snapshot, &mut old_encoder).unwrap();
        assert_eq!(decoder.decode(&old_encoder.finish().unwrap()).unwrap().sequence, 23);
        let mut encoder = SnapshotEncoder::default();
        let compressed = encoder.encode(&snapshot).unwrap();
        let mut raw = Vec::new();
        flate2::read::ZlibDecoder::new(compressed).read_to_end(&mut raw).unwrap();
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
    fn lan_dash_is_accepted_between_ticks_and_applied_once_on_the_next_tick() {
        let (mut host, mut client, id, mut world) = pair(|_| {});
        assert_eq!(id, 1);
        assert!(world.bosses[0].human_controlled);
        world.is_headless = true;
        world.simulation_tick = 40;
        world.game_time = crate::core::time::ticks_to_seconds(40);
        let start = world.bosses[0].boss_pos;
        let mut paused = false;
        client.send_command(Command::BossInput {
            player_id: id, move_dir: NetVec2 { x: 1.0, y: 0.0 }, aim_dir: ZERO, dash_pressed: true,
        });
        let SessionMode::Client(guest) = &mut client.mode else { panic!("expected guest"); };
        guest.last_input = Instant::now() - INPUT_INTERVAL;
        client.poll_commands();
        crate::apply_pending_frame_commands(&mut world, &mut host, &mut paused, &mut Vec::new());
        assert_eq!(world.simulation_tick, 40);
        assert_eq!(world.bosses[0].boss_pos, start);
        assert!(world.bosses[0].input_dash_pressed);
        client.poll_commands();
        let SessionMode::Client(guest) = &client.mode else { panic!("expected guest"); };
        assert!(guest.actions.is_empty(), "host acknowledges acceptance before physics");

        use crate::ecs::systems::tick::step_match;
        assert_eq!(step_match(&mut world, None, |_| {}).unwrap().dashes, 1);
        assert_eq!(world.simulation_tick, 41);
        assert!(world.bosses[0].boss_pos.x > start.x);
        assert_eq!(step_match(&mut world, None, |_| {}).unwrap().dashes, 0);
    }

    #[test]
    fn lan_reattaches_a_slot_and_resets_actions_on_new_match() {
        let (mut host, mut client, id, mut world) = pair(|_| {});
        assert_eq!(id, 1);
        world.bosses[0].boss_health.current = 400.0;
        world.bosses[0].boss_inventory.current_xp = 31.0;
        world.bosses[0].input_move_dir = macroquad::prelude::Vec2::X;
        world.bosses[0].input_dash_pressed = true;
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
        assert_eq!(world.bosses[0].id, id);
        assert_eq!(world.bosses[0].boss_health.current, 400.0);
        assert_eq!(world.bosses[0].boss_inventory.current_xp, 31.0);
        assert!(!world.bosses[0].human_controlled, "reconnecting waits for the new baseline");
        assert!(!world.bosses[0].input_dash_pressed);
        assert_eq!(world.bosses[0].input_move_dir, macroquad::prelude::Vec2::ZERO);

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
        wait_for_iroh_match(host, client, false, Duration::from_secs(20));
    }

    #[cfg(feature = "iroh-net")]
    fn check_iroh_session(relay_only: bool, timeout: Duration) {
        let (host_link, client_link, host_id) = super::super::iroh_link::IrohLink::local_pair(relay_only).unwrap();
        let token = [1; 16];
        let host = UdpDriver::new_host(Link::Iroh(host_link), Some(token), None).unwrap();
        let client = UdpDriver::new_client(Link::Iroh(client_link), Address::Iroh(host_id), Some(token), "Guest".into(), 0).unwrap();
        wait_for_iroh_match(host, client, relay_only, timeout);
    }

    #[cfg(feature = "iroh-net")]
    fn wait_for_iroh_match(mut host: UdpDriver, mut client: UdpDriver, relay_only: bool, timeout: Duration) {
        let world = World::new();
        let start = Instant::now();
        let mut prepared = false;
        let mut ready = false;
        let mut baseline_sequence = None;
        while start.elapsed() < timeout {
            client.poll_commands();
            for command in host.poll_commands() {
                match command {
                    Command::JoinBoss { player_id: 1, ready: false, .. } => prepared = true,
                    Command::JoinBoss { player_id: 1, ready: true, .. } => ready = true,
                    _ => {}
                }
            }
            host.publish_snapshot(&world.replication_frame());
            client.poll_commands();
            if let Some(snapshot) = client.take_snapshot() {
                assert!(prepared);
                assert_eq!(snapshot.bosses[0].id, 1);
                assert_eq!(client.assigned_player_id(), Some(1));
                client.confirm_snapshot(snapshot.sequence);
                let baseline = *baseline_sequence.get_or_insert(snapshot.sequence);
                if ready && newer_sequence(snapshot.sequence, baseline) {
                    if !relay_only || client.connection_notice().is_some_and(|state| state.contains("relay")) {
                        return;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("iroh guest did not reach the first authoritative snapshot");
    }
}
