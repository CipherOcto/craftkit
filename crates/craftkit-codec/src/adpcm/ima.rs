//! **IMA** ADPCM: the WAV blocks of format tag `0x0011`.
//!
//! A block is, a channel, a four-byte header — the first sample as a
//! little-endian sixteen-bit number, the step index as a byte, and a
//! byte of nothing — and then groups of four bytes a channel, in
//! channel order, each byte holding two four-bit codes, the low nibble
//! first. A block of `block_align` bytes holds
//! `(block_align - 4 * channels) * 2 / channels + 1` samples a channel.

use crate::Error;
use crate::adpcm::{MAX_ADPCM_CHANNELS, clip16, invalid, malformed, step_at};

/// How the step index moves with the code's magnitude.
const INDEX_ADJUST: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

/// The state of one channel's decoder.
#[derive(Clone, Copy)]
struct State {
    predictor: i32,
    index: i32,
}

impl State {
    /// The sample after the code.
    fn step(&mut self, code: u8) -> i16 {
        let step = step_at(self.index);
        let mut difference = step >> 3;
        if code & 1 != 0 {
            difference += step >> 2;
        }
        if code & 2 != 0 {
            difference += step >> 1;
        }
        if code & 4 != 0 {
            difference += step;
        }
        if code & 8 != 0 {
            difference = -difference;
        }
        self.predictor = clip16(self.predictor + difference);
        let adjust = INDEX_ADJUST.get(usize::from(code & 7)).copied().unwrap_or(0);
        self.index = (self.index + adjust).clamp(0, 88);
        self.predictor as i16
    }

    /// The code that brings the predictor closest to the sample, and the
    /// state it leaves behind.
    fn encode(&mut self, sample: i16) -> u8 {
        let step = step_at(self.index);
        let mut difference = i32::from(sample) - self.predictor;
        let mut code = 0u8;
        if difference < 0 {
            code = 8;
            difference = -difference;
        }
        let mut scale = step;
        for bit in [4u8, 2, 1] {
            if difference >= scale {
                code |= bit;
                difference -= scale;
            }
            scale >>= 1;
        }
        self.step(code);
        code
    }
}

/// How many samples a channel holds in a block of that many bytes.
///
/// Nothing, when the layout is impossible: a block must hold the
/// headers and whole groups of eight samples, and there must be one to
/// eight channels.
pub fn samples_per_block(block_align: usize, channels: usize) -> Option<usize> {
    if channels == 0 || channels > MAX_ADPCM_CHANNELS {
        return None;
    }
    let header = 4 * channels;
    let body = block_align.checked_sub(header)?;
    if body == 0 || !body.is_multiple_of(4 * channels) {
        return None;
    }
    let per = (body / channels).checked_mul(2)?.checked_add(1)?;
    per.checked_mul(channels)?;
    Some(per)
}

/// Read one block, and put its samples in `out`, interleaved by
/// channel.
pub fn decode_block(block: &[u8], channels: usize, out: &mut Vec<i16>) -> Result<(), Error> {
    let per = samples_per_block(block.len(), channels)
        .ok_or_else(|| malformed("the block size does not fit the channel count"))?;
    let mut states: Vec<State> = Vec::with_capacity(channels);
    for channel in 0..channels {
        let header = block
            .get(4 * channel..4 * channel + 4)
            .ok_or_else(|| malformed("the block header is cut short"))?;
        let index = i32::from(header[2]);
        if index > 88 {
            return Err(malformed("the step index is above 88"));
        }
        let predictor = i32::from(i16::from_le_bytes([header[0], header[1]]));
        states.push(State { predictor, index });
    }
    let start = out.len();
    out.resize(start + per * channels, 0);
    let Some(samples) = out.get_mut(start..) else { return Err(malformed("the output is too small")) };
    for (channel, state) in states.iter().enumerate() {
        if let Some(sample) = samples.get_mut(channel) {
            *sample = state.predictor as i16;
        }
    }
    let body = block.get(4 * channels..).ok_or_else(|| malformed("the block is cut short"))?;
    for (group, chunk) in body.chunks_exact(4 * channels).enumerate() {
        for (channel, bytes) in chunk.as_chunks::<4>().0.iter().enumerate() {
            let Some(state) = states.get_mut(channel) else { continue };
            for (index, byte) in bytes.iter().enumerate() {
                for half in 0..2 {
                    let code = if half == 0 { byte & 0xF } else { byte >> 4 };
                    let at = 1 + group * 8 + index * 2 + half;
                    if let Some(sample) = samples.get_mut(at * channels + channel) {
                        *sample = state.step(code);
                    }
                }
            }
        }
    }
    Ok(())
}

/// Read a stream of blocks of that many bytes.
///
/// A last block that is short is read as far as it holds whole groups.
pub fn decode(data: &[u8], channels: usize, block_align: usize) -> Result<Vec<i16>, Error> {
    samples_per_block(block_align, channels)
        .ok_or_else(|| malformed("the block size does not fit the channel count"))?;
    let mut out: Vec<i16> = Vec::new();
    for block in data.chunks(block_align) {
        if block.len() == block_align {
            decode_block(block, channels, &mut out)?;
        } else {
            let header = 4 * channels;
            let whole = block.len().saturating_sub(header) / (4 * channels) * (4 * channels);
            if whole > 0 {
                let Some(part) = block.get(..header + whole) else { break };
                decode_block(part, channels, &mut out)?;
            }
        }
    }
    Ok(out)
}

/// The starting step index of a channel: the one whose first codes
/// follow the samples most closely.
fn start_index(first: i16, samples: &[i16]) -> i32 {
    let mut best = (i64::MAX, 0i32);
    for index in 0..=88 {
        let mut state = State { predictor: i32::from(first), index };
        let mut error = 0i64;
        for sample in samples.iter().take(16) {
            state.encode(*sample);
            error += (i64::from(*sample) - i64::from(state.predictor)).pow(2);
        }
        if error < best.0 {
            best = (error, index);
        }
    }
    best.1
}

/// Write one block, from exactly the samples the block holds.
pub fn encode_block(samples: &[i16], channels: usize, block_align: usize) -> Result<Vec<u8>, Error> {
    let per = samples_per_block(block_align, channels)
        .ok_or_else(|| invalid("the block size does not fit the channel count"))?;
    if samples.len() != per * channels {
        return Err(invalid("a block needs exactly the samples of a block"));
    }
    let mut block = vec![0u8; block_align];
    let mut states: Vec<State> = Vec::with_capacity(channels);
    for channel in 0..channels {
        let column: Vec<i16> = samples.iter().skip(channel).step_by(channels).copied().collect();
        let first = column.first().copied().unwrap_or(0);
        let state =
            State { predictor: i32::from(first), index: start_index(first, column.get(1..).unwrap_or(&[])) };
        if let Some(header) = block.get_mut(4 * channel..4 * channel + 4) {
            header[..2].copy_from_slice(&first.to_le_bytes());
            header[2] = state.index as u8;
        }
        states.push(state);
    }
    let groups = (block_align - 4 * channels) / (4 * channels);
    for group in 0..groups {
        for channel in 0..channels {
            let Some(state) = states.get_mut(channel) else { continue };
            for index in 0..4 {
                let mut byte = 0u8;
                for half in 0..2 {
                    let at = 1 + group * 8 + index * 2 + half;
                    let sample = samples.get(at * channels + channel).copied().unwrap_or(0);
                    byte |= state.encode(sample) << (4 * half);
                }
                if let Some(slot) = block.get_mut(4 * channels + group * 4 * channels + channel * 4 + index) {
                    *slot = byte;
                }
            }
        }
    }
    Ok(block)
}

/// Write the samples as blocks of that many bytes.
///
/// The last block is padded with copies of the last frame, so a reader
/// gives back up to one block more than it was given.
pub fn encode(samples: &[i16], channels: usize, block_align: usize) -> Result<Vec<u8>, Error> {
    let per = samples_per_block(block_align, channels)
        .ok_or_else(|| invalid("the block size does not fit the channel count"))?;
    if !samples.len().is_multiple_of(channels) {
        return Err(invalid("the sample count is not a multiple of the channel count"));
    }
    let mut out: Vec<u8> = Vec::new();
    for chunk in samples.chunks(per * channels) {
        if chunk.len() == per * channels {
            out.extend(encode_block(chunk, channels, block_align)?);
        } else {
            let mut padded = chunk.to_vec();
            let last: Vec<i16> = chunk.get(chunk.len().saturating_sub(channels)..).unwrap_or(&[]).to_vec();
            while padded.len() < per * channels {
                padded.extend(last.iter().copied().chain(std::iter::repeat(0)).take(channels));
            }
            out.extend(encode_block(&padded, channels, block_align)?);
        }
    }
    Ok(out)
}
