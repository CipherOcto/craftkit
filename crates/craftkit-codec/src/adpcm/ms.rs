//! **Microsoft** ADPCM: the WAV blocks of format tag `0x0002`.
//!
//! A block starts, for all the channels in turn, with one predictor
//! index — a byte, zero to six — then one initial step (`delta`), then
//! each channel's second-last sample and last sample before the block.
//! The block's first two samples a channel are those two samples, the
//! second one first. The rest is four-bit two's-complement codes, the
//! first channel in the high nibble. A block of `block_align` bytes
//! holds `(block_align - 7 * channels) * 2 / channels + 2` samples a
//! channel.

use crate::Error;
use crate::adpcm::{MAX_ADPCM_CHANNELS, clip16, invalid, malformed};

/// The seven coefficient pairs every Microsoft ADPCM stream uses.
pub const COEFFICIENTS: [(i32, i32); 7] =
    [(256, 0), (512, -256), (0, 0), (192, 64), (240, 0), (460, -208), (392, -232)];

/// The largest step the decoder keeps.
const MAX_DELTA: i32 = 1 << 24;

/// How the step moves with the code's unsigned value.
const ADAPT: [i32; 16] = [230, 230, 230, 230, 307, 409, 512, 614, 768, 614, 512, 409, 307, 230, 230, 230];

/// The state of one channel's decoder.
#[derive(Clone, Copy)]
struct State {
    c1: i32,
    c2: i32,
    delta: i32,
    s1: i32,
    s2: i32,
}

impl State {
    /// The sample after the code.
    fn step(&mut self, code: u8) -> i16 {
        let signed = i32::from(code) - if code & 8 != 0 { 16 } else { 0 };
        let predicted = (self.s1 * self.c1 + self.s2 * self.c2) / 256;
        let sample = clip16(predicted + signed * self.delta);
        self.s2 = self.s1;
        self.s1 = sample;
        let adapt = i64::from(ADAPT.get(usize::from(code)).copied().unwrap_or(256));
        let delta = (adapt * i64::from(self.delta)) >> 8;
        self.delta = (delta.min(i64::from(MAX_DELTA)) as i32).max(16);
        sample as i16
    }

    /// The code that brings the output closest to the sample, and the
    /// state it leaves behind.
    fn encode(&mut self, sample: i16) -> u8 {
        let predicted = (self.s1 * self.c1 + self.s2 * self.c2) / 256;
        let error = i32::from(sample) - predicted;
        // The nearest multiple of the step.
        let quotient = if error >= 0 {
            (error + self.delta / 2) / self.delta
        } else {
            -((-error + self.delta / 2) / self.delta)
        };
        let code = (quotient.clamp(-8, 7) & 0xF) as u8;
        self.step(code);
        code
    }
}

/// How many samples a channel holds in a block of that many bytes.
///
/// Nothing, when the layout is impossible: there must be one or two
/// channels, and room for the header and at least one code byte.
pub fn samples_per_block(block_align: usize, channels: usize) -> Option<usize> {
    if channels == 0 || channels > 2 || channels > MAX_ADPCM_CHANNELS {
        return None;
    }
    let body = block_align.checked_sub(7 * channels).filter(|body| *body > 0)?;
    // The codes pair up across the channels.
    let per = (body.checked_mul(2)? / channels).checked_add(2)?;
    per.checked_mul(channels)?;
    Some(per)
}

/// Read one block, and put its samples in `out`, interleaved by
/// channel.
pub fn decode_block(block: &[u8], channels: usize, out: &mut Vec<i16>) -> Result<(), Error> {
    let per = samples_per_block(block.len(), channels)
        .ok_or_else(|| malformed("the block size does not fit the channel count"))?;
    let header = block.get(..7 * channels).ok_or_else(|| malformed("the block header is cut short"))?;
    let mut states: Vec<State> = Vec::with_capacity(channels);
    for channel in 0..channels {
        let predictor = usize::from(header.get(channel).copied().unwrap_or(0));
        let Some(&(c1, c2)) = COEFFICIENTS.get(predictor) else {
            return Err(malformed("the predictor index is above 6"));
        };
        states.push(State {
            c1,
            c2,
            delta: word(header, channels + 2 * channel),
            s1: word(header, 3 * channels + 2 * channel),
            s2: word(header, 5 * channels + 2 * channel),
        });
    }
    let start = out.len();
    out.resize(start + per * channels, 0);
    let Some(samples) = out.get_mut(start..) else { return Err(malformed("the output is too small")) };
    for (channel, state) in states.iter().enumerate() {
        if let Some(sample) = samples.get_mut(channel) {
            *sample = state.s2 as i16;
        }
        if let Some(sample) = samples.get_mut(channels + channel) {
            *sample = state.s1 as i16;
        }
    }
    let codes = block.get(7 * channels..).ok_or_else(|| malformed("the block is cut short"))?;
    let mut at = 2 * channels;
    for byte in codes {
        for code in [byte >> 4, byte & 0xF] {
            let channel = at % channels;
            if let (Some(slot), Some(state)) = (samples.get_mut(at), states.get_mut(channel)) {
                *slot = state.step(code);
            }
            at += 1;
        }
    }
    Ok(())
}

/// Read a stream of blocks of that many bytes.
///
/// A last block that is short is read in full when it holds a header
/// and a code byte.
pub fn decode(data: &[u8], channels: usize, block_align: usize) -> Result<Vec<i16>, Error> {
    samples_per_block(block_align, channels)
        .ok_or_else(|| malformed("the block size does not fit the channel count"))?;
    let mut out: Vec<i16> = Vec::new();
    for block in data.chunks(block_align) {
        if block.len() == block_align || samples_per_block(block.len(), channels).is_some() {
            decode_block(block, channels, &mut out)?;
        }
    }
    Ok(out)
}

/// The squared error of coding one channel from a state.
fn trial(mut state: State, column: &[i16]) -> i64 {
    let mut error = 0i64;
    for sample in column {
        state.encode(*sample);
        error += (i64::from(*sample) - i64::from(state.s1)).pow(2);
    }
    error
}

/// Write one block, from exactly the samples the block holds.
///
/// Each channel gets the coefficient pair and the initial step that
/// code it with the least error.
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
        let second = column.get(1).copied().unwrap_or(0);
        let rest = column.get(2..).unwrap_or(&[]);
        let mut best: Option<(i64, usize, i32)> = None;
        for (predictor, &(c1, c2)) in COEFFICIENTS.iter().enumerate() {
            for delta in [16, 64, 256, 1024] {
                let state = State { c1, c2, delta, s1: i32::from(second), s2: i32::from(first) };
                let error = trial(state, rest);
                if best.is_none_or(|(best_error, _, _)| error < best_error) {
                    best = Some((error, predictor, delta));
                }
            }
        }
        let (_, predictor, delta) = best.unwrap_or((0, 0, 16));
        let Some(&(c1, c2)) = COEFFICIENTS.get(predictor) else {
            return Err(invalid("the predictor index is not one"));
        };
        states.push(State { c1, c2, delta, s1: i32::from(second), s2: i32::from(first) });
        if let Some(slot) = block.get_mut(channel) {
            *slot = predictor as u8;
        }
        put_word(&mut block, channels + 2 * channel, delta as i16);
        put_word(&mut block, 3 * channels + 2 * channel, second);
        put_word(&mut block, 5 * channels + 2 * channel, first);
    }
    let mut at = 2 * channels;
    for byte in block.iter_mut().skip(7 * channels) {
        let mut value = 0u8;
        for half in 0..2 {
            let channel = at % channels;
            let sample = samples.get(at).copied().unwrap_or(0);
            let code = match states.get_mut(channel) {
                Some(state) => state.encode(sample),
                None => 0,
            };
            value |= code << (4 * (1 - half));
            at += 1;
        }
        *byte = value;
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
        let mut padded = chunk.to_vec();
        let last: Vec<i16> = chunk.get(chunk.len().saturating_sub(channels)..).unwrap_or(&[]).to_vec();
        while padded.len() < per * channels {
            padded.extend(last.iter().copied().chain(std::iter::repeat(0)).take(channels));
        }
        out.extend(encode_block(&padded, channels, block_align)?);
    }
    Ok(out)
}

/// A number of two bytes, little-endian.
fn word(bytes: &[u8], at: usize) -> i32 {
    match bytes.get(at..at + 2) {
        Some(pair) => i32::from(i16::from_le_bytes([pair[0], pair[1]])),
        None => 0,
    }
}

/// A number of two bytes, little-endian, put in a place.
fn put_word(bytes: &mut [u8], at: usize, value: i16) {
    if let Some(slot) = bytes.get_mut(at..at + 2) {
        slot.copy_from_slice(&value.to_le_bytes());
    }
}
