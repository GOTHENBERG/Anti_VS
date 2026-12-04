//! Optional wire experiment for the step 12 acceptance build.
use super::*;
use flate2::{Compression, write::ZlibEncoder};
use std::{io::Write, sync::OnceLock};

pub(super) const KEY: [u8; 4] = *b"AVK6";
const DELTA: &[u8] = b"AVDX\x00\x01";

pub(super) fn delta_enabled() -> bool {
    static MODE: OnceLock<bool> = OnceLock::new();
    *MODE.get_or_init(|| std::env::var("ANTI_VS_AUDIT12_MODE").as_deref() == Ok("delta"))
}

pub(super) struct Key {
    pub(super) sequence: u32,
    pub(super) full: Vec<u8>,
    raw: Vec<u8>,
    sent: Option<Instant>,
    confirmed: Option<Instant>,
}

#[derive(Default)]
pub(super) struct HostBase {
    key: Option<Key>,
    pub(super) deltas: usize,
    pub(super) retries: usize,
}

fn wire_size(bytes: usize, parity: bool) -> usize {
    let count = bytes.div_ceil(SNAPSHOT_CHUNK_PAYLOAD);
    bytes
        + count * HEADER_LEN
        + if parity && (2..=MAX_PARITY_DATA_CHUNKS).contains(&count) {
            SNAPSHOT_DATAGRAM
        } else {
            0
        }
}

pub(crate) fn difference(base: &[u8], sequence: u32, mut raw: Vec<u8>) -> Option<Vec<u8>> {
    for (byte, old) in raw.iter_mut().zip(base) {
        *byte ^= old;
    }
    let mut prefix = DELTA.to_vec();
    prefix.extend(sequence.to_be_bytes());
    let mut encoder = ZlibEncoder::new(prefix, Compression::fast());
    encoder.write_all(&raw).ok()?;
    let packet = encoder.finish().ok()?;
    (packet.len() <= MAX_SNAPSHOT_BYTES).then_some(packet)
}

impl HostBase {
    pub(super) fn request(&mut self, seq: u32) {
        if self
            .key
            .as_ref()
            .is_some_and(|k| k.sequence == seq && k.confirmed.is_some())
        {
            self.key = None;
        }
    }
    pub(super) fn ack(&mut self, sequence: u32, now: Instant) {
        if let Some(key) = self.key.as_mut().filter(|k| k.sequence == sequence) {
            key.confirmed.get_or_insert(now);
        }
    }
    pub(super) fn prepare(
        &mut self,
        now: Instant,
        snapshot: &WorldSnapshot,
        full: &[u8],
        parity: bool,
    ) -> Option<Vec<u8>> {
        if self.key.as_ref().is_none_or(|k| {
            k.confirmed
                .is_some_and(|t| now.duration_since(t) >= Duration::from_secs(2))
        }) {
            self.key = Some(Key {
                sequence: snapshot.sequence,
                full: full.to_vec(),
                raw: postcard::to_stdvec(snapshot).ok()?,
                sent: None,
                confirmed: None,
            });
            return None;
        }
        let key = self.key.as_ref()?;
        key.confirmed?;
        let packet = difference(&key.raw, key.sequence, postcard::to_stdvec(snapshot).ok()?)?;
        if wire_size(packet.len(), parity) < wire_size(full.len(), parity) {
            self.deltas += 1;
            Some(packet)
        } else {
            None
        }
    }
    pub(super) fn key_to_send(&mut self, now: Instant) -> Option<&Key> {
        let key = self.key.as_mut()?;
        if key.confirmed.is_some()
            || key
                .sent
                .is_some_and(|t| now.duration_since(t) < Duration::from_millis(750))
        {
            return None;
        }
        self.retries += usize::from(key.sent.is_some());
        key.sent = Some(now);
        Some(key)
    }
}

#[derive(Default)]
pub(crate) struct GuestBase {
    pub(crate) key: Option<(u32, Vec<u8>)>,
    pub(super) pending: HashMap<u32, PendingSnapshot>,
    pub(super) applied_deltas: usize,
    last_request: Option<Instant>,
}

impl GuestBase {
    pub(super) fn missing(&mut self, data: &[u8], now: Instant) -> Option<u32> {
        let (id, _) = data.strip_prefix(DELTA)?.split_first_chunk::<4>()?;
        let seq = u32::from_be_bytes(*id);
        if self.key.as_ref().is_some_and(|(old, _)| *old == seq)
            || self
                .last_request
                .is_some_and(|t| now.duration_since(t) < Duration::from_millis(750))
        {
            return None;
        }
        self.last_request = Some(now);
        Some(seq)
    }
    pub(super) fn expire(&mut self, now: Instant) {
        self.pending
            .retain(|_, p| now.duration_since(p.created) < SNAPSHOT_DEADLINE);
    }
    pub(crate) fn decode(
        &mut self,
        decoder: &mut SnapshotDecoder,
        data: &[u8],
    ) -> Option<WorldSnapshot> {
        if !data.starts_with(DELTA) {
            return decoder.decode(data);
        }
        let (number, body) = data.strip_prefix(DELTA)?.split_first_chunk::<4>()?;
        let (seq, base) = self.key.as_ref()?;
        if *seq != u32::from_be_bytes(*number) {
            return None;
        }
        let mut raw = decoder.inflate(body, 10)?.to_vec();
        for (byte, old) in raw.iter_mut().zip(base) {
            *byte ^= old;
        }
        let (snapshot, tail): (WorldSnapshot, _) = postcard::take_from_bytes(&raw).ok()?;
        if !tail.is_empty() || !snapshot.is_valid() || !newer_sequence(snapshot.sequence, *seq) {
            return None;
        }
        self.applied_deltas += 1;
        Some(snapshot)
    }
}

impl ClientState {
    pub(super) fn receive_key_fragment(
        &mut self,
        packet: &[u8],
        now: Instant,
    ) -> Option<(u32, Vec<u8>)> {
        let sequence = u32::from_be_bytes(packet.get(24..28)?.try_into().ok()?);
        if !self.credentials?.matches_snapshot(packet) || self.recovering {
            return None;
        }
        self.audit.pending.retain(|&s, p| {
            now.duration_since(p.created) < SNAPSHOT_DEADLINE && !newer_sequence(sequence, s)
        });
        if self.audit.pending.keys().any(|&s| s != sequence) {
            return None;
        }
        if self.pending_snapshots.len() == MAX_PENDING_SNAPSHOTS {
            let oldest = *self
                .pending_snapshots
                .iter()
                .min_by_key(|(_, p)| p.created)?
                .0;
            self.pending_snapshots.remove(&oldest);
        }
        std::mem::swap(&mut self.audit.pending, &mut self.pending_snapshots);
        let last = self.last_sequence.take();
        let message = self.receive_fragment(packet, now);
        self.last_sequence = last;
        std::mem::swap(&mut self.audit.pending, &mut self.pending_snapshots);
        message
    }
    pub(super) fn install_key(
        &mut self,
        sequence: u32,
        data: Vec<u8>,
        complete: &mut Option<(u32, Vec<u8>)>,
    ) {
        let Some(credentials) = self.credentials else {
            return;
        };
        let decoder = self.decoder.get_or_insert_with(Default::default);
        let Some(s) = decoder.decode(&data) else {
            return;
        };
        if s.sequence != sequence || !s.bosses.iter().any(|b| Some(b.id) == self.player_id) {
            return;
        }
        if let Some((old, bytes)) = &self.audit.key {
            if *old == sequence && bytes != decoder.raw_body()
                || *old != sequence && !newer_sequence(sequence, *old)
            {
                return;
            }
        }
        self.audit.key = Some((sequence, decoder.raw_body().to_vec()));
        self.flow.tx += send_control(
            &self.link,
            self.host,
            ControlPacket::KeyAck {
                credentials,
                sequence,
            },
        );
        if self
            .last_sequence
            .is_none_or(|old| newer_sequence(sequence, old))
            && complete
                .as_ref()
                .is_none_or(|(old, _)| newer_sequence(sequence, *old))
        {
            *complete = Some((sequence, data));
        }
    }
}

impl UdpDriver {
    pub(crate) fn audit12_counts(&self) -> (u64, usize, usize, usize) {
        match &self.mode {
            SessionMode::Host(h) => (
                h.peers.iter().map(|p| p.flow.tx).sum(),
                h.peers.iter().map(|p| p.audit.deltas).sum(),
                h.peers.iter().map(|p| p.audit.retries).sum(),
                h.peers
                    .iter()
                    .filter_map(|p| p.audit.key.as_ref())
                    .map(|k| k.raw.len() + k.full.len())
                    .sum(),
            ),
            _ => (0, 0, 0, 0),
        }
    }
}
