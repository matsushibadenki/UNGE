//! Shared storage framing. Only the physical representation changes: checkpoints
//! continue to identify the exact original JSON payload, sequence and predecessor.
use crate::{AcxError, Result, hash_bytes};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use flate2::{Compression, Decompress, FlushDecompress, Status, write::ZlibEncoder};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, Read, Write};

/// Trusted host policy for new records. Both modes read mixed logs.
/// Plain bounds decoded bytes by max_bytes. Zlib allows up to four times that
/// much replay data, while keeping the original physical and per-frame caps.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LogEncoding {
    #[default]
    Plain,
    Zlib,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Frame {
    pub sequence: u64,
    pub previous: String,
    pub payload: String,
    pub hash: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Packed<'a> {
    zlib_v1: &'a str,
    decoded_bytes: usize,
}

pub(crate) fn digest(sequence: u64, previous: &str, payload: &str) -> String {
    hash_bytes(format!("{sequence}:{previous}:{payload}").as_bytes())
}

fn corrupt(error: impl ToString) -> AcxError {
    AcxError::new("storage_corrupt", error)
}
fn storage(error: impl ToString) -> AcxError {
    AcxError::new("storage_unavailable", error)
}
fn full() -> AcxError {
    AcxError::new("storage_full", "stored or decoded log capacity exhausted")
}

#[derive(Clone, Copy)]
pub(crate) struct LogBudget {
    pub bytes: u64,
    pub max_bytes: u64,
    pub decoded_bytes: u64,
    pub max_decoded_bytes: u64,
    encoding: LogEncoding,
    frame_limit: usize,
}

impl LogBudget {
    pub fn new(max_bytes: u64, frame_limit: usize, encoding: LogEncoding) -> Self {
        Self {
            bytes: 0,
            max_bytes,
            decoded_bytes: 0,
            max_decoded_bytes: match encoding {
                LogEncoding::Plain => max_bytes,
                LogEncoding::Zlib => max_bytes.saturating_mul(4),
            },
            encoding,
            frame_limit,
        }
    }

    fn checked_next(mut self, stored: usize, decoded: usize, reserved: u64) -> Result<Self> {
        self.bytes = self.bytes.checked_add(stored as u64).ok_or_else(full)?;
        self.decoded_bytes = self
            .decoded_bytes
            .checked_add(decoded as u64)
            .ok_or_else(full)?;
        if self.bytes > self.max_bytes.checked_sub(reserved).ok_or_else(full)?
            || self.decoded_bytes
                > self
                    .max_decoded_bytes
                    .checked_sub(reserved)
                    .ok_or_else(full)?
        {
            return Err(full());
        }
        Ok(self)
    }

    // Publish the returned counters only after write_all and sync_all succeed.
    pub fn prepare(self, frame: &Frame, reserved: u64) -> Result<(Vec<u8>, Self)> {
        let mut line = serde_json::to_vec(frame).map_err(storage)?;
        line.push(b'\n');
        let decoded = line.len();
        if decoded > self.frame_limit {
            return Err(full());
        }
        if self.encoding == LogEncoding::Zlib && decoded >= 512 {
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
            encoder.write_all(&line).map_err(storage)?;
            let data = encoder.finish().map_err(storage)?;
            if data.len() < decoded {
                let mut packed = serde_json::to_vec(&Packed {
                    zlib_v1: &STANDARD.encode(data),
                    decoded_bytes: decoded,
                })
                .map_err(storage)?;
                packed.push(b'\n');
                if packed.len() < decoded {
                    line = packed;
                }
            }
        }
        let next = self.checked_next(line.len(), decoded, reserved)?;
        Ok((line, next))
    }

    pub fn read(
        &mut self,
        reader: &mut impl BufRead,
        sequence: u64,
        previous: &str,
    ) -> Result<Option<Frame>> {
        let mut line = Vec::new();
        let stored = reader
            .take(self.frame_limit as u64 + 1)
            .read_until(b'\n', &mut line)
            .map_err(storage)?;
        if stored == 0 {
            return Ok(None);
        }
        if stored > self.frame_limit || line.last() != Some(&b'\n') {
            return Err(corrupt("oversized or incomplete log frame"));
        }
        let (frame, next) = match serde_json::from_slice::<Frame>(&line) {
            Ok(frame) => (frame, self.checked_next(stored, stored, 0)?),
            Err(_) => {
                let packed: Packed<'_> = serde_json::from_slice(&line).map_err(corrupt)?;
                let size = packed.decoded_bytes;
                if size > self.frame_limit || size <= stored {
                    return Err(corrupt("invalid compressed frame size"));
                }
                let next = self.checked_next(stored, size, 0)?;
                let bytes = STANDARD.decode(packed.zlib_v1).map_err(corrupt)?;
                // One extra byte distinguishes excess output from a full buffer.
                let mut raw = vec![0; size + 1];
                let mut decoder = Decompress::new(true);
                let status = decoder
                    .decompress(&bytes, &mut raw, FlushDecompress::Finish)
                    .map_err(corrupt)?;
                if status != Status::StreamEnd
                    || decoder.total_in() != bytes.len() as u64
                    || decoder.total_out() != size as u64
                    || raw[size - 1] != b'\n'
                {
                    return Err(corrupt("invalid or incomplete zlib frame"));
                }
                (serde_json::from_slice(&raw[..size]).map_err(corrupt)?, next)
            }
        };
        if frame.sequence != sequence
            || frame.previous != previous
            || frame.hash != digest(sequence, previous, &frame.payload)
        {
            return Err(corrupt("log chain mismatch"));
        }
        *self = next;
        Ok(Some(frame))
    }
}
