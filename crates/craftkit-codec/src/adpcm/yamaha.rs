//! **Yamaha** ADPCM: the four-bit stream of the sound chips.
//!
//! A raw stream of four-bit codes, with no header at all. Each channel
//! starts at a predictor of zero and a step of 127. A code is a sign
//! bit and three magnitude bits; the sample moves by
//! `step * (2m + 1) / 8` — negative when the sign is set — and the step
//! is multiplied by the scale of the magnitude over 256, kept between
//! 127 and 24576. One channel: the low nibble of a byte is the first
//! sample. Two channels: the low nibble is the left channel and the
//! high nibble the right one of the same frame.

use crate::Error;
use crate::adpcm::{clip16, invalid, malformed};

/// How the step moves with the magnitude.
const SCALE: [i32; 8] = [230, 230, 230, 230, 307, 409, 512, 614];

/// The state of one channel's decoder.
#[derive(Clone, Copy)]
struct State {
    predictor: i32,
    step: i32,
}

impl State {
    /// A decoder that has seen nothing.
    fn new() -> State {
        State { predictor: 0, step: 127 }
    }

    /// The sample after the code.
    fn apply(&mut self, code: u8) -> i16 {
        let magnitude = usize::from(code & 7);
        let difference = self.step * (2 * magnitude as i32 + 1) / 8;
        self.predictor = clip16(self.predictor + if code & 8 != 0 { -difference } else { difference });
        let scale = SCALE.get(magnitude).copied().unwrap_or(256);
        self.step = ((self.step * scale) >> 8).clamp(127, 24_576);
        self.predictor as i16
    }

    /// The code that brings the predictor closest to the sample, and the
    /// state it leaves behind.
    fn encode(&mut self, sample: i16) -> u8 {
        let error = i32::from(sample) - self.predictor;
        let magnitude = (error.abs() * 8 / self.step / 2).clamp(0, 7);
        // The magnitude whose reconstruction is nearest.
        let mut best = (i32::MAX, 0u8);
        for candidate in [magnitude - 1, magnitude, magnitude + 1] {
            let candidate = candidate.clamp(0, 7);
            let reconstruction = self.step * (2 * candidate + 1) / 8;
            let error = (error.abs() - reconstruction).abs();
            if error < best.0 {
                best = (error, candidate as u8);
            }
        }
        let code = best.1 | if error < 0 { 8 } else { 0 };
        self.apply(code);
        code
    }
}

/// Read a stream of one or two interleaved channels.
pub fn decode(data: &[u8], channels: usize) -> Result<Vec<i16>, Error> {
    if channels == 0 || channels > 2 {
        return Err(malformed("Yamaha ADPCM has one or two channels"));
    }
    let mut states = vec![State::new(); channels];
    let mut out: Vec<i16> = Vec::with_capacity(data.len() * 2);
    let mut at = 0usize;
    for byte in data {
        for code in [byte & 0xF, byte >> 4] {
            if let Some(state) = states.get_mut(at % channels) {
                out.push(state.apply(code));
            }
            at += 1;
        }
    }
    Ok(out)
}

/// Write the samples as a raw stream of four-bit codes.
///
/// With one channel an odd count is padded with a copy of the last
/// sample, so a reader gives back one sample more than it was given.
pub fn encode(samples: &[i16], channels: usize) -> Result<Vec<u8>, Error> {
    if channels == 0 || channels > 2 {
        return Err(invalid("Yamaha ADPCM has one or two channels"));
    }
    if !samples.len().is_multiple_of(channels) {
        return Err(invalid("the sample count is not a multiple of the channel count"));
    }
    let mut states = vec![State::new(); channels];
    let mut out: Vec<u8> = Vec::with_capacity(samples.len().div_ceil(2));
    let mut padded = samples.to_vec();
    if !padded.len().is_multiple_of(2) {
        padded.push(padded.last().copied().unwrap_or(0));
    }
    let mut at = 0usize;
    for pair in padded.chunks(2) {
        let mut byte = 0u8;
        for (half, sample) in pair.iter().enumerate() {
            let code = match states.get_mut(at % channels) {
                Some(state) => state.encode(*sample),
                None => 0,
            };
            byte |= code << (4 * half);
            at += 1;
        }
        out.push(byte);
    }
    Ok(out)
}
