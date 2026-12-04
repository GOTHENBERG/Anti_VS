//! Executable contract for the 12.1 experiment. The v5 session never sends these messages.
use super::*;
use crate::ecs::world::World;
use crate::network::session::newer_sequence;
use flate2::write::ZlibEncoder;
use std::io::Write;

const DELTA_V1: &[u8; 6] = b"AVDX\x00\x01";
const BASE_HEADER: usize = DELTA_V1.len() + 4;

#[derive(Debug, PartialEq)]
enum HostBase {
    AwaitingAck(u32),
    Confirmed(u32),
}

impl HostBase {
    fn acknowledge(&mut self, sequence: u32) {
        if *self == Self::AwaitingAck(sequence) {
            *self = Self::Confirmed(sequence);
        }
    }
}

fn delta(base_seq: u32, base: &[u8], target: &[u8]) -> Vec<u8> {
    let mut header = DELTA_V1.to_vec();
    header.extend_from_slice(&base_seq.to_be_bytes());
    let mut mask = target.to_vec();
    for (byte, source) in mask.iter_mut().zip(base) {
        *byte ^= source;
    }
    let mut stream = ZlibEncoder::new(header, Compression::fast());
    stream.write_all(&mask).unwrap();
    stream.finish().unwrap()
}

// One guest in one admitted (room, epoch, generation, slot). Full live samples can
// overtake a keyframe retry. The retained base and the presented sequence are independent.
#[derive(Default)]
struct Guest {
    key: Option<(u32, Vec<u8>)>,
    presented: Option<u32>,
    decoder: SnapshotDecoder,
}

impl Guest {
    fn present(&mut self, sequence: u32) {
        if self
            .presented
            .is_none_or(|last| newer_sequence(sequence, last))
        {
            self.presented = Some(sequence);
        }
    }

    fn full(&mut self, sequence: u32, packet: &[u8], keyframe: bool) -> Option<u32> {
        let snapshot = self.decoder.decode_v1(packet).ok()?;
        if snapshot.sequence != sequence || !snapshot.bosses.iter().any(|b| b.id == 1) {
            return None;
        }
        if keyframe {
            if let Some((installed, bytes)) = &self.key {
                if sequence == *installed {
                    return (bytes == &self.decoder.raw).then_some(sequence);
                }
                if !newer_sequence(sequence, *installed) {
                    return None;
                }
            }
            self.key = Some((sequence, self.decoder.raw.clone()));
        }
        self.present(sequence);
        keyframe.then_some(sequence)
    }

    fn apply_delta(&mut self, sequence: u32, packet: &[u8]) -> Option<Vec<u8>> {
        let (key_id, body) = packet.strip_prefix(DELTA_V1)?.split_first_chunk::<4>()?;
        let (installed, base) = self.key.as_ref()?;
        if *installed != u32::from_be_bytes(*key_id)
            || !newer_sequence(sequence, *installed)
            || self
                .presented
                .is_some_and(|last| !newer_sequence(sequence, last))
        {
            return None;
        }
        let mut raw = self.decoder.inflate(body, BASE_HEADER)?.to_vec();
        for (byte, source) in raw.iter_mut().zip(base) {
            *byte ^= source;
        }
        let (snapshot, trailing): (WorldSnapshot, _) = postcard::take_from_bytes(&raw).ok()?;
        if !trailing.is_empty()
            || snapshot.sequence != sequence
            || !snapshot.is_valid()
            || !snapshot.bosses.iter().any(|b| b.id == 1)
        {
            return None;
        }
        self.present(sequence);
        Some(raw)
    }
}

fn full_packet(snapshot: &WorldSnapshot) -> Vec<u8> {
    SnapshotEncoder::default()
        .encode(snapshot)
        .unwrap()
        .to_vec()
}

fn sample(sequence: u32) -> WorldSnapshot {
    WorldSnapshot::from_frame(&World::new().replication_frame(), sequence)
}

#[test]
fn delta_v1_freezes_the_header_and_uncompressed_mask() {
    let packet = delta(0x0102_0304, &[0xff, 0x31], &[0xf0, 0x31, 0xaa]);
    let (header, compressed) = packet.split_at(10);
    assert_eq!(header, b"AVDX\x00\x01\x01\x02\x03\x04");
    let mut decoder = SnapshotDecoder::default();
    assert_eq!(decoder.inflate(compressed, 10).unwrap(), &[0x0f, 0, 0xaa]);
}

#[test]
fn missed_delta_preserves_the_exact_next_v1_body() {
    let mut guest = Guest::default();
    let mut world = sample(u32::MAX - 1);
    world.gems.clear();
    let key = world.sequence;
    let base = postcard::to_stdvec(&world).unwrap();
    assert_eq!(guest.full(key, &full_packet(&world), true), Some(key));

    world.sequence = u32::MAX;
    world.gems.push(snapshot_v1::Gem {
        id: 7,
        pos: world.bosses[0].pos,
        xp_value: 2.0,
        is_magnet: false,
    });
    let missed = delta(key, &base, &postcard::to_stdvec(&world).unwrap());
    world.sequence = 0;
    world.gems[0].pos.x += 25.0;
    world.bosses[0].name = "Игрок с длинным именем".into();
    let longer = postcard::to_stdvec(&world).unwrap();
    assert!(longer.len() > base.len());
    let next = delta(key, &base, &longer);
    assert_eq!(guest.apply_delta(0, &next), Some(longer));
    assert!(guest.apply_delta(u32::MAX, &missed).is_none());
    assert!(guest.apply_delta(0, &next).is_none());

    world.sequence = 1;
    world.gems.clear();
    world.bosses[0].name.clear();
    let shorter = postcard::to_stdvec(&world).unwrap();
    assert!(shorter.len() < base.len());
    let next = delta(key, &base, &shorter);
    assert_eq!(guest.apply_delta(1, &next), Some(shorter));
    assert_eq!(guest.key, Some((key, base)));
}

#[test]
fn refresh_survives_a_lost_key_and_ack_without_rewinding_the_view() {
    let mut guest = Guest::default();
    let old = sample(10);
    let new = sample(20);
    let pending = full_packet(&new);
    let mut host = HostBase::AwaitingAck(10);
    host.acknowledge(guest.full(10, &full_packet(&old), true).unwrap());
    assert_eq!(host, HostBase::Confirmed(10));

    // The first key 20 was lost. The host continues sending ordinary full samples.
    host = HostBase::AwaitingAck(20);
    guest.full(21, &full_packet(&sample(21)), false);
    let target = postcard::to_stdvec(&sample(22)).unwrap();
    let new_base = postcard::to_stdvec(&new).unwrap();
    let update = delta(20, &new_base, &target);
    assert!(guest.apply_delta(22, &update).is_none());
    assert_eq!(guest.presented, Some(21));
    assert_eq!(guest.full(20, &pending, true), Some(20)); // This ACK is lost.
    host.acknowledge(10); // A delayed ACK for the old key.
    host.acknowledge(21); // A newer applied sample cannot confirm the key either.
    assert_eq!(host, HostBase::AwaitingAck(20));
    host.acknowledge(guest.full(20, &pending, true).unwrap());
    assert_eq!(host, HostBase::Confirmed(20));
    assert_eq!(guest.presented, Some(21));
    let mut conflicting = new.clone();
    conflicting.bosses[0].name.push('!');
    assert!(guest.full(20, &full_packet(&conflicting), true).is_none());
    assert!(guest.full(10, &full_packet(&old), true).is_none());
    assert!(
        guest
            .apply_delta(22, &delta(10, &postcard::to_stdvec(&old).unwrap(), &target))
            .is_none()
    );

    let mut invalid = sample(22);
    invalid.bosses[0].health.current = f32::NAN;
    assert!(
        guest
            .apply_delta(
                22,
                &delta(20, &new_base, &postcard::to_stdvec(&invalid).unwrap())
            )
            .is_none()
    );
    assert!(guest.apply_delta(23, &update).is_none()); // Mismatched outer sequence.
    assert_eq!(guest.presented, Some(21));
    assert_eq!(guest.apply_delta(22, &update), Some(target));
    assert!(Guest::default().apply_delta(22, &update).is_none()); // Fresh generation.
}
