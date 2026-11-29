use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};

use super::snapshot::WorldSnapshot;

pub(super) const MAX_SNAPSHOT_BYTES: usize = 2_000_000;
pub(super) const MAX_DECOMPRESSED_SNAPSHOT_BYTES: usize = 8_000_000;
const OUTPUT_BLOCK: usize = 8192;

pub(crate) struct SnapshotEncoder {
    raw: Vec<u8>,
    compressed: Vec<u8>,
    zlib: Compress,
}

impl Default for SnapshotEncoder {
    fn default() -> Self {
        Self { raw: Vec::new(), compressed: Vec::new(), zlib: Compress::new(Compression::fast(), true) }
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
        let mut output = [0; OUTPUT_BLOCK];
        loop {
            let input_offset = self.zlib.total_in() as usize;
            let output_offset = self.zlib.total_out() as usize;
            let status = self.zlib.compress(&self.raw[input_offset..], &mut output, FlushCompress::Finish).ok()?;
            let written = self.zlib.total_out() as usize - output_offset;
            if output_offset + written > MAX_SNAPSHOT_BYTES {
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
        Self { raw: Vec::new(), zlib: Decompress::new(true) }
    }
}

impl SnapshotDecoder {
    pub(crate) fn decode(&mut self, compressed: &[u8]) -> Option<WorldSnapshot> {
        if compressed.len() > MAX_SNAPSHOT_BYTES {
            return None;
        }
        self.zlib.reset(true);
        self.raw.clear();
        let mut output = [0; OUTPUT_BLOCK];
        loop {
            let input_offset = self.zlib.total_in() as usize;
            let output_offset = self.zlib.total_out() as usize;
            let status = self.zlib.decompress(&compressed[input_offset..], &mut output, FlushDecompress::None).ok()?;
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
                let (snapshot, trailing) = postcard::take_from_bytes::<WorldSnapshot>(&self.raw).ok()?;
                return (trailing.is_empty() && snapshot.has_valid_replication_bounds()).then_some(snapshot);
            }
            if written == 0 && consumed == input_offset {
                return None;
            }
        }
    }
}
