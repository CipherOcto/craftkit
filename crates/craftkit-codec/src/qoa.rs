//! The **QOA** codec: a whole file, read and written.
//!
//! A QOA file is an eight-byte header — the magic `qoaf` and the
//! number of samples a channel holds — and then **frames** of up to
//! 5120 samples a channel. A frame says how many channels it has, how
//! fast they are played, how many samples it holds and how long it is,
//! and then it holds the state of one four-tap predictor a channel and
//! the samples themselves, twenty at a time in a sixty-four-bit slice:
//! a four-bit scale factor and twenty three-bit residuals.

use crate::Error;

/// The most **channels** a file may have.
pub const MAX_QOA_CHANNELS: usize = 8;

/// The most **samples** a frame may hold.
pub const MAX_QOA_FRAME_SAMPLES: usize = 5120;

/// The samples of one **slice**.
const SLICE_SAMPLES: usize = 20;

/// How many taps the **predictor** has.
const LMS_LEN: usize = 4;

/// The magic at the front of a file.
const MAGIC: &[u8; 4] = b"qoaf";

/// The **dequantised** value of a residual, by the scale factor and
/// the residual itself.
const DEQUANT: [[i32; 8]; 16] = [
    [1, -1, 3, -3, 5, -5, 7, -7],
    [5, -5, 18, -18, 32, -32, 49, -49],
    [16, -16, 53, -53, 95, -95, 147, -147],
    [34, -34, 113, -113, 203, -203, 315, -315],
    [63, -63, 210, -210, 378, -378, 588, -588],
    [104, -104, 345, -345, 621, -621, 966, -966],
    [158, -158, 528, -528, 950, -950, 1477, -1477],
    [228, -228, 760, -760, 1368, -1368, 2128, -2128],
    [316, -316, 1053, -1053, 1895, -1895, 2947, -2947],
    [422, -422, 1405, -1405, 2529, -2529, 3934, -3934],
    [548, -548, 1828, -1828, 3290, -3290, 5117, -5117],
    [696, -696, 2320, -2320, 4176, -4176, 6496, -6496],
    [868, -868, 2893, -2893, 5207, -5207, 8099, -8099],
    [1064, -1064, 3548, -3548, 6386, -6386, 9933, -9933],
    [1286, -1286, 4288, -4288, 7718, -7718, 12005, -12005],
    [1536, -1536, 5120, -5120, 9216, -9216, 14336, -14336],
];

/// A **QOA file**: the samples, a list a channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Qoa {
    /// How fast the sound is played, in samples a second.
    pub sample_rate: u32,
    /// The samples, one list a channel, all the same length.
    pub channels: Vec<Vec<i16>>,
}

/// The **predictor**: the last four samples, and four weights.
#[derive(Clone, Copy)]
struct Lms {
    history: [i32; LMS_LEN],
    weights: [i32; LMS_LEN],
}

impl Lms {
    /// A predictor that has seen nothing.
    fn new() -> Lms {
        Lms { history: [0; LMS_LEN], weights: [0, 0, -(1 << 13), 1 << 14] }
    }

    /// What the predictor says the next sample is.
    fn predict(&self) -> i32 {
        let mut prediction = 0i32;
        for index in 0..LMS_LEN {
            prediction = prediction.wrapping_add(self.weights[index].wrapping_mul(self.history[index]));
        }
        prediction >> 13
    }

    /// The predictor, taught by a sample and the residual that made it.
    fn update(&mut self, sample: i32, residual: i32) {
        let delta = residual >> 4;
        for index in 0..LMS_LEN {
            self.weights[index] += if self.history[index] < 0 { -delta } else { delta };
        }
        self.history.copy_within(1.., 0);
        self.history[LMS_LEN - 1] = sample;
    }
}

/// A sample, inside the range of sixteen bits.
fn clamp16(value: i32) -> i32 {
    value.clamp(-32768, 32767)
}

/// Read a QOA file.
///
/// The declared length is checked against the bytes before anything is
/// allocated: a slice of eight bytes holds at most twenty samples, so a
/// file cannot declare more samples than that.
pub fn decode_qoa(bytes: &[u8]) -> Result<Qoa, Error> {
    if bytes.len() < 8 || &bytes[..4] != MAGIC {
        return Err(Error::Malformed("the file has no qoaf magic".to_string()));
    }
    let total = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    if total == 0 {
        return Err(Error::Unsupported("a streaming file, whose length is not known".to_string()));
    }
    if bytes.len() < 16 {
        return Err(Error::Malformed("the frame header is cut short".to_string()));
    }
    let channels = usize::from(bytes[8]);
    let sample_rate = u32::from_be_bytes([0, bytes[9], bytes[10], bytes[11]]);
    if channels == 0 || channels > MAX_QOA_CHANNELS || sample_rate == 0 {
        return Err(Error::Malformed("the channel count or the sample rate is not one".to_string()));
    }
    // Eight bytes a channel is the very least a slice takes.
    let room = (bytes.len() - 8) / (8 * channels) * SLICE_SAMPLES;
    if total > room {
        return Err(Error::Malformed("the file is too short for the length it says".to_string()));
    }
    let mut out: Vec<Vec<i16>> = Vec::with_capacity(channels);
    for _ in 0..channels {
        out.push(Vec::with_capacity(total));
    }
    let mut at = 8usize;
    let mut done = 0usize;
    while done < total {
        let Some(head) = bytes.get(at..at + 8) else {
            return Err(Error::Malformed("the frame header is cut short".to_string()));
        };
        let rate = u32::from_be_bytes([0, head[1], head[2], head[3]]);
        if usize::from(head[0]) != channels || rate != sample_rate {
            return Err(Error::Malformed(
                "the channel count or the sample rate changes between frames".to_string(),
            ));
        }
        let samples = usize::from(u16::from_be_bytes([head[4], head[5]]));
        let size = usize::from(u16::from_be_bytes([head[6], head[7]]));
        let slices = samples.div_ceil(SLICE_SAMPLES);
        if samples == 0 || samples > MAX_QOA_FRAME_SAMPLES || samples > total - done {
            return Err(Error::Malformed("the frame's sample count is not one".to_string()));
        }
        if size != 8 + 16 * channels + 8 * slices * channels {
            return Err(Error::Malformed("the frame's size does not match its samples".to_string()));
        }
        let Some(frame) = bytes.get(at..at + size) else {
            return Err(Error::Malformed("the frame is cut short".to_string()));
        };
        let mut states = [Lms::new(); MAX_QOA_CHANNELS];
        for (index, state) in states.iter_mut().take(channels).enumerate() {
            let at = 8 + index * 16;
            for tap in 0..LMS_LEN {
                state.history[tap] = i32::from(be16(frame, at + 2 * tap) as i16);
                state.weights[tap] = i32::from(be16(frame, at + 8 + 2 * tap) as i16);
            }
        }
        let mut slice_at = 8 + 16 * channels;
        for slice_index in 0..slices {
            let count = (samples - slice_index * SLICE_SAMPLES).min(SLICE_SAMPLES);
            for (index, state) in states.iter_mut().take(channels).enumerate() {
                let Some(part) = frame.get(slice_at..slice_at + 8) else {
                    return Err(Error::Malformed("the frame is cut short".to_string()));
                };
                slice_at += 8;
                let mut slice = u64::from_be_bytes([
                    part[0], part[1], part[2], part[3], part[4], part[5], part[6], part[7],
                ]);
                let table = &DEQUANT[((slice >> 60) as usize) & 15];
                for _ in 0..count {
                    let dequantised = table[((slice >> 57) as usize) & 7];
                    slice <<= 3;
                    let sample = clamp16(state.predict() + dequantised);
                    if let Some(channel) = out.get_mut(index) {
                        channel.push(sample as i16);
                    }
                    state.update(sample, dequantised);
                }
            }
        }
        at += size;
        done += samples;
    }
    Ok(Qoa { sample_rate, channels: out })
}

/// Write a QOA file.
///
/// The samples are the samples of each channel, and the channels must
/// be the same length: a file holds one number of samples a channel.
pub fn encode_qoa(sample_rate: u32, channels: &[Vec<i16>]) -> Result<Vec<u8>, Error> {
    let count = channels.len();
    if count == 0 || count > MAX_QOA_CHANNELS {
        return Err(Error::InvalidInput("a QOA file holds one to eight channels".to_string()));
    }
    if sample_rate == 0 || sample_rate > 0x00ff_ffff {
        return Err(Error::InvalidInput("the sample rate must be 1 to 16777215".to_string()));
    }
    let total = channels.first().map(|channel| channel.len()).unwrap_or(0);
    if channels.iter().any(|channel| channel.len() != total) {
        return Err(Error::InvalidInput("the channels differ in length".to_string()));
    }
    if total == 0 {
        return Err(Error::InvalidInput("a QOA file cannot be empty".to_string()));
    }
    let Ok(total32) = u32::try_from(total) else {
        return Err(Error::InvalidInput("the file holds too many samples".to_string()));
    };
    let mut out: Vec<u8> = Vec::with_capacity(8 + total * count / 2);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&total32.to_be_bytes());
    let mut states = [Lms::new(); MAX_QOA_CHANNELS];
    let mut start = 0usize;
    while start < total {
        let length = (total - start).min(MAX_QOA_FRAME_SAMPLES);
        let slices = length.div_ceil(SLICE_SAMPLES);
        let size = 8 + 16 * count + 8 * slices * count;
        out.push(count as u8);
        out.extend_from_slice(&sample_rate.to_be_bytes()[1..]);
        out.extend_from_slice(&(length as u16).to_be_bytes());
        out.extend_from_slice(&(size as u16).to_be_bytes());
        // The state a frame starts from is written as sixteen-bit
        // values, so that the predictor continues from exactly what a
        // decoder reads.
        for state in states.iter_mut().take(count) {
            for value in state.history.iter_mut().chain(state.weights.iter_mut()) {
                *value = i32::from(*value as i16);
                out.extend_from_slice(&(*value as i16).to_be_bytes());
            }
        }
        for slice_index in 0..slices {
            let from = start + slice_index * SLICE_SAMPLES;
            let to = (from + SLICE_SAMPLES).min(start + length);
            for (index, state) in states.iter_mut().take(count).enumerate() {
                let empty: &[i16] = &[];
                let samples = channels.get(index).map(|channel| &channel[from..to]).unwrap_or(empty);
                let encoded = encode_slice(state, samples);
                out.extend_from_slice(&encoded.to_be_bytes());
            }
        }
        start += length;
    }
    Ok(out)
}

/// The residual whose dequantised value is nearest the one wanted.
fn quantise(table: &[i32; 8], residual: i32) -> usize {
    let mut best = 0usize;
    let mut best_error = i64::MAX;
    for (index, value) in table.iter().enumerate() {
        let error = i64::from(residual - value).pow(2);
        if error < best_error {
            best = index;
            best_error = error;
        }
    }
    best
}

/// One **slice** of one channel: the scale factor with the least error,
/// and the residuals that go with it.
fn encode_slice(state: &mut Lms, samples: &[i16]) -> u64 {
    let mut best: Option<(i64, u64, Lms)> = None;
    for (scale, table) in DEQUANT.iter().enumerate() {
        let mut trial = *state;
        let mut slice = scale as u64;
        let mut error = 0i64;
        for index in 0..SLICE_SAMPLES {
            let mut code = 0usize;
            if let Some(wanted) = samples.get(index) {
                let predicted = trial.predict();
                code = quantise(table, i32::from(*wanted) - predicted);
                let sample = clamp16(predicted + table[code]);
                error += i64::from(i32::from(*wanted) - sample).pow(2);
                trial.update(sample, table[code]);
            }
            slice = slice << 3 | code as u64;
        }
        // Four bits and sixty bits are in the slice; the scale factor
        // belongs on top of it.
        let slice = slice & ((1 << 60) - 1) | (scale as u64) << 60;
        if best.as_ref().is_none_or(|best| error < best.0) {
            best = Some((error, slice, trial));
        }
    }
    match best {
        Some((_, slice, chosen)) => {
            *state = chosen;
            slice
        }
        None => 0,
    }
}

/// A number of two bytes, big-endian.
fn be16(bytes: &[u8], at: usize) -> u16 {
    match bytes.get(at..at + 2) {
        Some(pair) => u16::from_be_bytes([pair[0], pair[1]]),
        None => 0,
    }
}
