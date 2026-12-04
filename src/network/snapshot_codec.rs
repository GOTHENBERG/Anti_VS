use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};

use super::snapshot::WorldSnapshot;
use super::snapshot_v1;

pub(super) const MAX_SNAPSHOT_BYTES: usize = 2_000_000;
pub(super) const MAX_DECOMPRESSED_SNAPSHOT_BYTES: usize = 8_000_000;
const OUTPUT_BLOCK: usize = 8192;

#[cfg(test)]
#[path = "replication_delta_tests.rs"]
mod replication_delta_tests;

pub(crate) struct SnapshotEncoder {
    raw: Vec<u8>,
    compressed: Vec<u8>,
    zlib: Compress,
}

impl Default for SnapshotEncoder {
    fn default() -> Self {
        Self {
            raw: Vec::new(),
            compressed: Vec::new(),
            zlib: Compress::new(Compression::fast(), true),
        }
    }
}

impl SnapshotEncoder {
    pub(crate) fn encode(&mut self, snapshot: &WorldSnapshot) -> Option<&[u8]> {
        self.raw.clear();
        postcard::to_io(snapshot, &mut self.raw).ok()?;
        if self.raw.len() > MAX_DECOMPRESSED_SNAPSHOT_BYTES {
            return None;
        }
        self.zlib.reset();
        self.compressed.clear();
        self.compressed.extend_from_slice(&snapshot_v1::MAGIC);
        self.compressed
            .extend_from_slice(&snapshot_v1::VERSION.to_be_bytes());
        let mut output = [0; OUTPUT_BLOCK];
        loop {
            let input_offset = self.zlib.total_in() as usize;
            let output_offset = self.zlib.total_out() as usize;
            let status = self
                .zlib
                .compress(
                    &self.raw[input_offset..],
                    &mut output,
                    FlushCompress::Finish,
                )
                .ok()?;
            let written = self.zlib.total_out() as usize - output_offset;
            if self.compressed.len() + written > MAX_SNAPSHOT_BYTES {
                return None;
            }
            self.compressed.extend_from_slice(&output[..written]);
            let consumed = self.zlib.total_in() as usize;
            if status == Status::StreamEnd {
                return (consumed == self.raw.len()).then_some(self.compressed.as_slice());
            }
            if written == 0 && consumed == input_offset {
                return None;
            }
        }
    }

    pub(crate) fn raw_len(&self) -> usize {
        self.raw.len()
    }
}

pub(crate) struct SnapshotDecoder {
    raw: Vec<u8>,
    zlib: Decompress,
}

impl Default for SnapshotDecoder {
    fn default() -> Self {
        Self {
            raw: Vec::new(),
            zlib: Decompress::new(true),
        }
    }
}

impl SnapshotDecoder {
    #[cfg(feature = "audit12")]
    pub(super) fn raw_body(&self) -> &[u8] { &self.raw }

    pub(crate) fn decode(&mut self, compressed: &[u8]) -> Option<WorldSnapshot> {
        self.decode_v1(compressed).ok()
    }

    pub(crate) fn decode_v1(&mut self, packet: &[u8]) -> Result<snapshot_v1::World, SnapshotError> {
        let version_and_body = packet
            .strip_prefix(&snapshot_v1::MAGIC)
            .ok_or(SnapshotError::Malformed)?;
        let (version, compressed) = version_and_body
            .split_first_chunk::<2>()
            .ok_or(SnapshotError::Malformed)?;
        let version = u16::from_be_bytes(*version);
        if version != snapshot_v1::VERSION {
            return Err(SnapshotError::UnsupportedVersion(version));
        }
        let raw = self
            .inflate(compressed, packet.len() - compressed.len())
            .ok_or(SnapshotError::Malformed)?;
        let (snapshot, trailing): (WorldSnapshot, _) =
            postcard::take_from_bytes(raw).map_err(|_| SnapshotError::Malformed)?;
        if !trailing.is_empty() {
            return Err(SnapshotError::Malformed);
        }
        if !snapshot.is_valid() {
            return Err(SnapshotError::InvalidSnapshot);
        }
        Ok(snapshot)
    }

    pub(super) fn inflate(&mut self, compressed: &[u8], prefix_len: usize) -> Option<&[u8]> {
        if compressed.len() > MAX_SNAPSHOT_BYTES - prefix_len {
            return None;
        }
        self.zlib.reset(true);
        self.raw.clear();
        let mut output = [0; OUTPUT_BLOCK];
        loop {
            let input_offset = self.zlib.total_in() as usize;
            let output_offset = self.zlib.total_out() as usize;
            let status = self
                .zlib
                .decompress(
                    &compressed[input_offset..],
                    &mut output,
                    FlushDecompress::None,
                )
                .ok()?;
            let written = self.zlib.total_out() as usize - output_offset;
            if output_offset + written > MAX_DECOMPRESSED_SNAPSHOT_BYTES {
                return None;
            }
            self.raw.extend_from_slice(&output[..written]);
            let consumed = self.zlib.total_in() as usize;
            if status == Status::StreamEnd {
                if consumed != compressed.len() {
                    return None;
                }
                return Some(&self.raw);
            }
            if written == 0 && consumed == input_offset {
                return None;
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SnapshotError {
    UnsupportedVersion(u16),
    Malformed,
    InvalidSnapshot,
}
