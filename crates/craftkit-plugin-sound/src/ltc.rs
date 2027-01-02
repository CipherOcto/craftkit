//! **Linear timecode** (SMPTE 12M) as an audio signal.
//!
//! LTC is a biphase-mark signal of eighty bits a frame: four bits of units
//! and two of tens for the frame, the same for the seconds and the minutes,
//! four and two for the hours, a drop-frame flag, a parity bit and the
//! sixteen-bit sync word `0xBFFC`. This module encodes a timecode at a frame
//! rate into samples and decodes samples back, forward or backwards, at normal
//! or slowed or sped-up playback.
//!
//! # What the port found
//!
//! - **A level out of range is refused**, where the upstream pulls it into
//!   minus sixty to zero decibels: a number from outside is an error and not
//!   a quietly changed level.
//! - **The samples are a file**, written as the tree's WAV and read back from
//!   one: a command in this tree hands back a path, not a stream of numbers in
//!   its answer.
//! - **A timecode says the frame it is**: a frame number at or past the rate's
//!   nominal count, and a dropped label in a minute that keeps it, are refused
//!   when encoding and when reading.
//! - **The decoder's speed is refused out of range** (a quarter to four times)
//!   rather than clamped, and its input file is bounded by bytes and frames.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Number, Outcome, Text};

use crate::session_of;

/// Bits in one LTC frame.
pub(crate) const BITS_PER_FRAME: usize = 80;
/// The 16-bit sync word at the end of a forward frame.
const SYNC_WORD: u16 = 0xBFFC;
/// The default output level, in decibels.
const DEFAULT_LEVEL_DB: f64 = -20.0;
/// The level bounds, in decibels: outside them is refused.
const MIN_LEVEL_DB: f64 = -60.0;
const MAX_LEVEL_DB: f64 = 0.0;
const HIGH_PASS_HZ: f32 = 10.0;
const ENVELOPE_RELEASE_SECS: f32 = 0.5;
const MIN_THRESHOLD: f32 = 1e-5;
const HALF_GAIN: f64 = 0.05;
const SILENCE_RESET_SECS: f64 = 0.05;
const LOCK_TIMEOUT_FRAMES: f64 = 3.0;
/// The most frames one encode writes.
const MAX_ENCODE_FRAMES: i64 = 10_000;
/// The most samples one encode writes.
const MAX_ENCODE_SAMPLES: i64 = 8_000_000;
/// The sample-rate bounds, in samples a second.
const MIN_SAMPLE_RATE: i64 = 8_000;
const MAX_SAMPLE_RATE: i64 = 384_000;
/// The most bytes one decode reads.
const MAX_READ_BYTES: u64 = 64 << 20;
/// The most frames one decode reads.
const MAX_DECODE_FRAMES: u64 = 8_000_000;
/// The most frame entries one decode answers.
const MAX_FRAME_ENTRIES: i64 = 65_536;

/// The frame rates LTC supports, with the label the session uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LtcRate {
    Fps23_976,
    Fps24,
    Fps25,
    Fps29_97,
    Fps29_97Drop,
    Fps30,
}

const SUPPORTED_RATES: [LtcRate; 6] = [
    LtcRate::Fps23_976,
    LtcRate::Fps24,
    LtcRate::Fps25,
    LtcRate::Fps29_97,
    LtcRate::Fps29_97Drop,
    LtcRate::Fps30,
];

impl LtcRate {
    /// The label the session uses for this rate.
    fn label(self) -> &'static str {
        match self {
            LtcRate::Fps23_976 => "23.976",
            LtcRate::Fps24 => "24",
            LtcRate::Fps25 => "25",
            LtcRate::Fps29_97 => "29.97",
            LtcRate::Fps29_97Drop => "29.97 Drop",
            LtcRate::Fps30 => "30",
        }
    }

    /// The rate of a session label, when LTC supports it.
    fn from_label(label: &str) -> Option<LtcRate> {
        SUPPORTED_RATES.iter().copied().find(|rate| rate.label().eq_ignore_ascii_case(label.trim()))
    }

    /// Real frames a second, as a rational.
    fn rational(self) -> (i64, i64) {
        match self {
            LtcRate::Fps23_976 => (24_000, 1001),
            LtcRate::Fps24 => (24, 1),
            LtcRate::Fps25 => (25, 1),
            LtcRate::Fps29_97 | LtcRate::Fps29_97Drop => (30_000, 1001),
            LtcRate::Fps30 => (30, 1),
        }
    }

    /// Real frames a second.
    fn fps(self) -> f64 {
        let (numerator, denominator) = self.rational();
        numerator as f64 / denominator as f64
    }

    /// Frames a labelled second.
    fn nominal(self) -> i64 {
        let (numerator, denominator) = self.rational();
        (numerator + denominator / 2) / denominator
    }

    /// Whether the rate counts drop-frame.
    fn is_drop(self) -> bool {
        matches!(self, LtcRate::Fps29_97Drop)
    }
}

/// The labels LTC supports, in the answer's wording.
fn supported_labels() -> Vec<&'static str> {
    SUPPORTED_RATES.iter().map(|rate| rate.label()).collect()
}

/// A timecode label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Timecode {
    hours: i64,
    minutes: i64,
    seconds: i64,
    frames: i64,
}

impl Timecode {
    /// The label for an absolute frame count.
    fn from_frames(frames: i64, rate: LtcRate) -> Timecode {
        let mut count = frames.max(0);
        let base = rate.nominal().max(1);
        if rate.is_drop() {
            // Two labels are dropped each minute except every tenth.
            let drop = 2_i64;
            let per_10min = base * 600 - drop * 9;
            let per_min = base * 60 - drop;
            let tens = count / per_10min;
            let rest = count % per_10min;
            let extra = if rest > drop {
                drop * 9 * tens + drop * ((rest - drop) / per_min)
            } else {
                drop * 9 * tens
            };
            count = count.saturating_add(extra);
        }
        let frames = count % base;
        let total_seconds = count / base;
        Timecode {
            hours: (total_seconds / 3600) % 24,
            minutes: (total_seconds / 60) % 60,
            seconds: total_seconds % 60,
            frames,
        }
    }

    /// The absolute frame count of this label.
    fn to_frames(self, rate: LtcRate) -> i64 {
        let base = rate.nominal().max(1);
        let total_min = self.hours.saturating_mul(60).saturating_add(self.minutes);
        let mut count = total_min
            .saturating_mul(60)
            .saturating_add(self.seconds)
            .saturating_mul(base)
            .saturating_add(self.frames);
        if rate.is_drop() {
            count = count.saturating_sub(2 * (total_min - total_min / 10));
        }
        count.max(0)
    }

    /// The label as it is written: `HH:MM:SS:FF`, with a semicolon before
    /// the frames in a drop-frame rate.
    fn format(self, rate: LtcRate) -> String {
        let separator = if rate.is_drop() { ';' } else { ':' };
        format!("{:02}:{:02}:{:02}{separator}{:02}", self.hours, self.minutes, self.seconds, self.frames)
    }

    /// Check that the label is one this rate can say.
    fn validate(self, rate: LtcRate) -> Result<(), String> {
        if !(0..24).contains(&self.hours)
            || !(0..60).contains(&self.minutes)
            || !(0..60).contains(&self.seconds)
            || self.frames < 0
            || self.frames >= rate.nominal().max(1)
        {
            return Err(format!(
                "`{}` is not a timecode at {} fps: the frames are from 0 to {}",
                self.format(rate),
                rate.label(),
                rate.nominal() - 1
            ));
        }
        if rate.is_drop() && self.minutes % 10 != 0 && self.seconds == 0 && self.frames < 2 {
            return Err(format!("`{}` is a dropped label at {} fps", self.format(rate), rate.label()));
        }
        Ok(())
    }

    /// Read a label written `HH:MM:SS:FF`, accepting `;` and `.` separators
    /// and fewer fields, right-aligned.
    fn parse(text: &str) -> Result<Timecode, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("a timecode cannot be empty".to_string());
        }
        if text.len() > 80 {
            return Err("a timecode is too long".to_string());
        }
        if text.starts_with('-') {
            return Err("a timecode is not negative".to_string());
        }
        if text.bytes().filter(|byte| matches!(byte, b':' | b';' | b'.')).count() > 3 {
            return Err(format!("`{text}` is not a timecode"));
        }
        let parts: Vec<&str> = text.split([':', ';', '.']).collect();
        if parts.is_empty() || parts.len() > 4 {
            return Err(format!("`{text}` is not a timecode"));
        }
        let mut numbers = [0_i64; 4];
        let offset = 4 - parts.len();
        for (index, part) in parts.iter().enumerate() {
            let value: i64 = part.trim().parse().map_err(|_| format!("`{text}` is not a timecode"))?;
            if value < 0 {
                return Err(format!("`{text}` is not a timecode"));
            }
            if let Some(slot) = numbers.get_mut(offset + index) {
                *slot = value;
            }
        }
        let timecode =
            Timecode { hours: numbers[0], minutes: numbers[1], seconds: numbers[2], frames: numbers[3] };
        Ok(timecode)
    }
}

/// A decoded frame.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Frame {
    timecode: Timecode,
    rate: LtcRate,
    direction: Direction,
    /// Sample index of the first bit of the frame in playback order.
    sample: u64,
    parity_ok: bool,
    level: f32,
    measured_fps: f64,
}

/// Whether a frame was played forward or backward.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    Forward,
    Reverse,
}

impl Direction {
    fn as_str(self) -> &'static str {
        match self {
            Direction::Forward => "forward",
            Direction::Reverse => "reverse",
        }
    }
}

/// The decoder's state, as the answer reports it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Status {
    locked: bool,
    signal: bool,
    level: f32,
    rate: Option<LtcRate>,
    measured_fps: Option<f64>,
    direction: Option<Direction>,
    last: Option<Timecode>,
    frames: u64,
    errors: u64,
    parity_errors: u64,
}

/// The amplitude of a level in decibels.
fn amplitude_of(level_db: f64) -> f32 {
    10_f64.powf(level_db / 20.0) as f32
}

/// The bit index of the parity bit: 59 at 25 fps and 27 at the rest.
fn parity_index(rate: LtcRate) -> usize {
    if rate == LtcRate::Fps25 { 59 } else { 27 }
}

/// Write a binary-coded decimal value into the bits.
fn put_bcd(bits: &mut [bool; BITS_PER_FRAME], offset: usize, width: usize, value: usize) {
    for bit in 0..width {
        if let Some(slot) = bits.get_mut(offset.saturating_add(bit)) {
            *slot = (value >> bit) & 1 != 0;
        }
    }
}

/// The eighty bits of a frame for a timecode.
fn build_frame(timecode: Timecode, rate: LtcRate) -> [bool; BITS_PER_FRAME] {
    let mut bits = [false; BITS_PER_FRAME];
    let nominal = rate.nominal().max(1);
    let frames = timecode.frames.rem_euclid(nominal) as usize;
    let seconds = timecode.seconds.rem_euclid(60) as usize;
    let minutes = timecode.minutes.rem_euclid(60) as usize;
    let hours = timecode.hours.rem_euclid(24) as usize;

    put_bcd(&mut bits, 0, 4, frames % 10);
    put_bcd(&mut bits, 8, 2, frames / 10);
    if let Some(slot) = bits.get_mut(10) {
        *slot = rate.is_drop();
    }
    put_bcd(&mut bits, 16, 4, seconds % 10);
    put_bcd(&mut bits, 24, 3, seconds / 10);
    put_bcd(&mut bits, 32, 4, minutes % 10);
    put_bcd(&mut bits, 40, 3, minutes / 10);
    put_bcd(&mut bits, 48, 4, hours % 10);
    put_bcd(&mut bits, 56, 2, hours / 10);

    for index in 0..16 {
        if let Some(slot) = bits.get_mut(64 + index) {
            *slot = (SYNC_WORD >> index) & 1 != 0;
        }
    }
    let parity = parity_index(rate);
    let zeros = bits.iter().enumerate().filter(|(index, bit)| *index != parity && !**bit).count();
    if let Some(slot) = bits.get_mut(parity) {
        *slot = zeros % 2 == 0;
    }
    bits
}

/// Read a binary-coded decimal value from the bits, or `None` when a digit
/// is not a decimal digit.
fn bcd(bits: &[bool], offset: usize, width: usize) -> i64 {
    let mut value = 0_i64;
    for bit in 0..width {
        if bits.get(offset.saturating_add(bit)).copied().unwrap_or(false) {
            value |= 1_i64 << bit;
        }
    }
    value
}

/// Read the sixty-four data bits of a frame, or `None` when a digit is out
/// of range.
fn parse_timecode(data: &[bool]) -> Option<Timecode> {
    let frame_units = bcd(data, 0, 4);
    let frame_tens = bcd(data, 8, 2);
    if !(0..=9).contains(&frame_units) || !(0..=2).contains(&frame_tens) {
        return None;
    }
    let frames = frame_units + 10 * frame_tens;
    let second_units = bcd(data, 16, 4);
    let second_tens = bcd(data, 24, 3);
    if !(0..=9).contains(&second_units) || !(0..=5).contains(&second_tens) {
        return None;
    }
    let seconds = second_units + 10 * second_tens;
    let minute_units = bcd(data, 32, 4);
    let minute_tens = bcd(data, 40, 3);
    if !(0..=9).contains(&minute_units) || !(0..=5).contains(&minute_tens) {
        return None;
    }
    let minutes = minute_units + 10 * minute_tens;
    let hour_units = bcd(data, 48, 4);
    let hour_tens = bcd(data, 56, 2);
    if !(0..=9).contains(&hour_units) || !(0..=2).contains(&hour_tens) {
        return None;
    }
    let hours = hour_units + 10 * hour_tens;
    if seconds >= 60 || minutes >= 60 || hours >= 24 {
        return None;
    }
    Some(Timecode { hours, minutes, seconds, frames })
}

/// Whether a decoded timecode fits its rate and its drop-frame flag.
fn timecode_fits_rate(timecode: Timecode, rate: LtcRate, drop: bool) -> bool {
    if timecode.frames >= rate.nominal().max(1) {
        return false;
    }
    if drop && timecode.minutes % 10 != 0 && timecode.seconds == 0 && timecode.frames < 2 {
        return false;
    }
    true
}

/// Whether a frame's parity bit is what its bits say it should be.
fn parity_ok(frame: &[bool], hint: LtcRate) -> bool {
    let parity = parity_index(hint);
    let zeros = frame.iter().enumerate().filter(|(index, bit)| *index != parity && !**bit).count();
    let expected = zeros % 2 == 0;
    frame.get(parity).copied().unwrap_or(false) == expected
}

/// A streaming LTC encoder.
struct Encoder {
    rate: LtcRate,
    amplitude: f32,
    bits: [bool; BITS_PER_FRAME],
    frame: i64,
    bit: usize,
    second_half: bool,
    level: bool,
    remaining: f64,
    samples_per_half: f64,
    started: bool,
}

impl Encoder {
    /// An encoder for `rate` at `sample_rate`, with a level already checked.
    fn new(sample_rate: i64, rate: LtcRate, level_db: f64) -> Result<Encoder, String> {
        let samples_per_half = sample_rate as f64 / (rate.fps() * (BITS_PER_FRAME as f64 * 2.0));
        if !samples_per_half.is_finite() || samples_per_half <= 0.0 {
            return Err(format!(
                "{sample_rate} samples a second cannot carry {rate} fps LTC",
                rate = rate.label()
            ));
        }
        Ok(Encoder {
            rate,
            amplitude: amplitude_of(level_db),
            bits: [false; BITS_PER_FRAME],
            frame: 0,
            bit: 0,
            second_half: false,
            level: false,
            remaining: 0.0,
            samples_per_half,
            started: false,
        })
    }

    /// Start at `timecode` on the next sample.
    fn start(&mut self, timecode: Timecode) {
        self.frame = timecode.to_frames(self.rate);
        self.bits = build_frame(timecode, self.rate);
        self.bit = 0;
        self.second_half = false;
        self.level = false;
        self.remaining = 0.0;
        self.started = false;
    }

    /// Samples in one frame at the encoder's sample rate.
    fn frame_samples(&self) -> f64 {
        self.samples_per_half * (BITS_PER_FRAME as f64 * 2.0)
    }

    /// Fill `out` with the next samples.
    fn fill(&mut self, out: &mut [f32]) {
        for sample in out {
            if !self.started {
                self.level = !self.level;
                self.started = true;
                self.remaining += self.samples_per_half;
            } else if self.remaining <= 0.0 {
                self.advance();
            }
            *sample = if self.level { self.amplitude } else { -self.amplitude };
            self.remaining -= 1.0;
        }
    }

    fn advance(&mut self) {
        if !self.second_half {
            self.second_half = true;
            if self.bits.get(self.bit).copied().unwrap_or(false) {
                self.level = !self.level;
            }
        } else {
            self.second_half = false;
            self.bit += 1;
            if self.bit >= BITS_PER_FRAME {
                self.bit = 0;
                self.frame = self.frame.saturating_add(1);
                let timecode = Timecode::from_frames(self.frame, self.rate);
                self.bits = build_frame(timecode, self.rate);
            }
            self.level = !self.level;
        }
        self.remaining += self.samples_per_half;
    }
}

/// The nearest supported rate to a measured frame rate, keeping the hint
/// when the measurement is not clearly another rate.
fn nearest_rate(measured: f64, hint: LtcRate, drop: bool) -> LtcRate {
    let mut best = hint;
    let mut best_error = f64::INFINITY;
    for rate in [LtcRate::Fps23_976, LtcRate::Fps24, LtcRate::Fps25, LtcRate::Fps29_97, LtcRate::Fps30] {
        let fps = rate.fps();
        let error = ((measured - fps) / fps).abs();
        if error < best_error {
            best_error = error;
            best = rate;
        }
    }
    let mut numeric = if best_error > 0.002 { hint } else { best };
    if best_error <= 0.002 {
        let hint_error = ((measured - hint.fps()) / hint.fps()).abs();
        if hint_error <= best_error + 0.0005 {
            numeric = hint;
        }
    }
    match (numeric, drop) {
        (LtcRate::Fps29_97 | LtcRate::Fps29_97Drop | LtcRate::Fps30, true) => LtcRate::Fps29_97Drop,
        (LtcRate::Fps29_97Drop, false) => LtcRate::Fps29_97,
        _ => numeric,
    }
}

/// A streaming LTC decoder.
struct Decoder {
    sample_rate: f64,
    hint: LtcRate,
    speed: f64,
    nominal_half: f64,
    half: f64,
    hp_coeff: f32,
    env_decay: f32,
    hp_in: f32,
    hp_out: f32,
    envelope: f32,
    high: bool,
    last_edge: Option<u64>,
    expect_mid: bool,
    bits: [bool; BITS_PER_FRAME],
    times: [u64; BITS_PER_FRAME],
    len: usize,
    total: u64,
    last_frame_start: Option<u64>,
    last_frame_at: Option<u64>,
    interval_ema: Option<f64>,
    measured_fps: f64,
    silence: u64,
    status: Status,
}

impl Decoder {
    fn new(sample_rate: f64, hint: LtcRate) -> Decoder {
        let nominal_half = sample_rate / (hint.fps() * (BITS_PER_FRAME as f64 * 2.0));
        let hp_coeff = (-2.0 * std::f32::consts::PI * HIGH_PASS_HZ / sample_rate as f32).exp();
        let env_decay = (-1.0 / (sample_rate as f32 * ENVELOPE_RELEASE_SECS)).exp();
        Decoder {
            sample_rate,
            hint,
            speed: 1.0,
            nominal_half,
            half: nominal_half,
            hp_coeff,
            env_decay,
            hp_in: 0.0,
            hp_out: 0.0,
            envelope: 0.0,
            high: false,
            last_edge: None,
            expect_mid: false,
            bits: [false; BITS_PER_FRAME],
            times: [0; BITS_PER_FRAME],
            len: 0,
            total: 0,
            last_frame_start: None,
            last_frame_at: None,
            interval_ema: None,
            measured_fps: hint.fps(),
            silence: 0,
            status: Status::default(),
        }
    }

    /// The playback speed the decoder expects.
    fn set_speed(&mut self, speed: f64) {
        self.speed = speed;
        self.half = self.nominal_half / speed;
        self.last_edge = None;
        self.expect_mid = false;
        self.len = 0;
        self.last_frame_start = None;
        self.last_frame_at = None;
        self.interval_ema = None;
        self.measured_fps = self.hint.fps();
        self.status.locked = false;
        self.status.measured_fps = None;
    }

    /// Decode `samples`, calling `on_frame` for every complete frame.
    fn push(&mut self, samples: &[f32], mut on_frame: impl FnMut(Frame)) {
        for &raw in samples {
            let value = if raw.is_finite() { raw } else { 0.0 };
            let hp = value - self.hp_in + self.hp_coeff * self.hp_out;
            self.hp_in = value;
            self.hp_out = hp;
            let magnitude = hp.abs();
            if magnitude > self.envelope {
                self.envelope = magnitude;
            } else {
                self.envelope *= self.env_decay;
            }
            self.status.level = self.envelope;
            let threshold = (self.envelope * 0.25).max(MIN_THRESHOLD);
            if magnitude < threshold {
                self.silence = self.silence.saturating_add(1);
                if self.silence as f64 > self.sample_rate * SILENCE_RESET_SECS {
                    // The gap is not a frame interval: time the next frames from
                    // the resumed stream.
                    self.status.signal = false;
                    self.status.locked = false;
                    self.high = false;
                    self.last_edge = None;
                    self.expect_mid = false;
                    self.len = 0;
                    self.last_frame_start = None;
                    self.last_frame_at = None;
                    self.interval_ema = None;
                    self.measured_fps = self.hint.fps();
                    self.status.measured_fps = None;
                }
            } else {
                self.status.signal = true;
                self.silence = 0;
                if !self.high && hp > threshold {
                    self.high = true;
                    self.edge(self.total, &mut on_frame);
                } else if self.high && hp < -threshold {
                    self.high = false;
                    self.edge(self.total, &mut on_frame);
                }
            }
            self.total = self.total.saturating_add(1);
            if self.status.locked
                && let Some(last_frame) = self.last_frame_at
            {
                let limit = self.half * (BITS_PER_FRAME as f64 * 2.0) * LOCK_TIMEOUT_FRAMES;
                if self.total.saturating_sub(last_frame) as f64 > limit {
                    self.status.locked = false;
                }
            }
        }
    }

    fn edge(&mut self, now: u64, on_frame: &mut impl FnMut(Frame)) {
        let Some(last) = self.last_edge else {
            self.last_edge = Some(now);
            return;
        };
        self.last_edge = Some(now);
        if now <= last {
            return;
        }
        let dt = (now - last) as f64;
        if dt < self.half * 0.25 {
            self.status.errors = self.status.errors.saturating_add(1);
            return;
        }
        let short = dt <= self.half * 1.45;
        let long = dt <= self.half * 2.45;
        if !short && !long {
            self.status.errors = self.status.errors.saturating_add(1);
            self.expect_mid = false;
            self.len = 0;
            return;
        }
        let target = if short { dt } else { dt / 2.0 };
        self.half += HALF_GAIN * (target - self.half);
        self.half = self.half.clamp(self.nominal_half * 0.1, self.nominal_half * 4.0);

        if self.expect_mid {
            if short {
                self.expect_mid = false;
            } else {
                self.status.errors = self.status.errors.saturating_add(1);
                self.expect_mid = false;
            }
            return;
        }
        if short {
            self.push_bit(true, last, on_frame);
            self.expect_mid = true;
        } else {
            self.push_bit(false, last, on_frame);
        }
    }

    fn push_bit(&mut self, bit: bool, start: u64, on_frame: &mut impl FnMut(Frame)) {
        if self.len < BITS_PER_FRAME {
            if let (Some(value), Some(at)) = (self.bits.get_mut(self.len), self.times.get_mut(self.len)) {
                *value = bit;
                *at = start;
            }
            self.len += 1;
        } else {
            for index in 0..BITS_PER_FRAME.saturating_sub(1) {
                let next = index + 1;
                if let Some(value) = self.bits.get(next).copied()
                    && let Some(slot) = self.bits.get_mut(index)
                {
                    *slot = value;
                }
                if let Some(at) = self.times.get(next).copied()
                    && let Some(slot) = self.times.get_mut(index)
                {
                    *slot = at;
                }
            }
            if let (Some(value), Some(at)) =
                (self.bits.get_mut(BITS_PER_FRAME - 1), self.times.get_mut(BITS_PER_FRAME - 1))
            {
                *value = bit;
                *at = start;
            }
        }
        self.check_frame(on_frame);
    }

    fn check_frame(&mut self, on_frame: &mut impl FnMut(Frame)) {
        if self.len < BITS_PER_FRAME {
            return;
        }
        let forward = self.sync_at(BITS_PER_FRAME - 16) == SYNC_WORD;
        let reverse = !forward && self.sync_at(0) == SYNC_WORD.reverse_bits();
        if !forward && !reverse {
            return;
        }
        let direction = if forward { Direction::Forward } else { Direction::Reverse };
        let mut frame_bits = [false; BITS_PER_FRAME];
        if forward {
            for (index, bit) in self.bits.iter().enumerate() {
                if let Some(slot) = frame_bits.get_mut(index) {
                    *slot = *bit;
                }
            }
        } else {
            for (index, bit) in self.bits.iter().enumerate() {
                if let Some(slot) = frame_bits.get_mut(BITS_PER_FRAME - 1 - index) {
                    *slot = *bit;
                }
            }
        }
        let mut data = [false; 64];
        for index in 0..64 {
            if let Some(bit) = frame_bits.get(index).copied()
                && let Some(slot) = data.get_mut(index)
            {
                *slot = bit;
            }
        }
        let Some(timecode) = parse_timecode(&data) else {
            self.status.errors = self.status.errors.saturating_add(1);
            self.len = 0;
            return;
        };
        let drop = data.get(10).copied().unwrap_or(false);
        let start = self.times.first().copied().unwrap_or(0);
        let rate = self.frame_rate(drop, start);
        if !timecode_fits_rate(timecode, rate, drop) {
            self.status.errors = self.status.errors.saturating_add(1);
            self.len = 0;
            return;
        }
        let parity = parity_ok(&frame_bits, rate);
        if !parity {
            self.status.parity_errors = self.status.parity_errors.saturating_add(1);
        }
        self.status.locked = true;
        self.last_frame_at = Some(self.total);
        self.status.rate = Some(rate);
        self.status.direction = Some(direction);
        self.status.last = Some(timecode);
        self.status.frames = self.status.frames.saturating_add(1);
        on_frame(Frame {
            timecode,
            rate,
            direction,
            sample: start,
            parity_ok: parity,
            level: self.envelope,
            measured_fps: self.measured_fps,
        });
        self.len = 0;
    }

    /// The sixteen bits at `offset`, least significant bit first.
    fn sync_at(&self, offset: usize) -> u16 {
        let mut value = 0_u16;
        for index in 0..16 {
            if *self.bits.get(offset + index).unwrap_or(&false) {
                value |= 1_u16 << index;
            }
        }
        value
    }

    fn frame_rate(&mut self, drop: bool, start: u64) -> LtcRate {
        if let Some(previous) = self.last_frame_start {
            let interval = start.abs_diff(previous) as f64;
            // A gap of more than one frame means a frame was lost: it is not
            // a frame period, and averaging it would pull the rate down.
            let one_frame = self.half * (BITS_PER_FRAME as f64 * 2.0);
            if interval > 0.0 && interval < one_frame * 1.5 {
                let fps = self.sample_rate / interval / self.speed;
                self.interval_ema = Some(match self.interval_ema {
                    Some(value) => value + 0.2 * (fps - value),
                    None => fps,
                });
                if let Some(value) = self.interval_ema {
                    self.measured_fps = value;
                    self.status.measured_fps = Some(value);
                }
            }
        } else {
            // The first frame has no previous start, so use its own duration.
            let mut duration = self.total.saturating_sub(start) as f64;
            if *self.bits.get(BITS_PER_FRAME - 1).unwrap_or(&false) {
                duration += self.half;
            }
            if duration > 0.0 {
                let fps = self.sample_rate / duration / self.speed;
                self.interval_ema = Some(fps);
                self.measured_fps = fps;
                self.status.measured_fps = Some(fps);
            }
        }
        self.last_frame_start = Some(start);
        nearest_rate(self.measured_fps, self.hint, drop)
    }

    /// The decoder's current state.
    fn status(&self) -> Status {
        self.status
    }
}

/// A whole number parameter within bounds, refused by name.
fn whole(value: Number, id: &str, what: &str, low: i64, high: i64) -> Result<i64, EngineError> {
    let number = value.0;
    if !number.is_finite() || number.fract() != 0.0 || number < low as f64 || number > high as f64 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{what} is a whole number from {low} to {high}, and {number} is not one"),
        });
    }
    Ok(number as i64)
}

/// The rate parameter or the session's frame rate, refused when LTC does
/// not support it.
fn rate_of(
    id: &str,
    chosen: Option<&str>,
    document: &craftkit_sdk::Document,
) -> Result<LtcRate, EngineError> {
    let session_rate = session_of(document).frame_rate;
    let label = chosen.map(str::trim).filter(|label| !label.is_empty()).unwrap_or(&session_rate);
    LtcRate::from_label(label).ok_or_else(|| EngineError::Failed {
        id: id.to_string(),
        message: format!(
            "LTC does not support the frame rate `{label}`: it handles {}",
            supported_labels().join(", ")
        ),
    })
}

commands! {
    /// **Encode linear timecode** to a WAV file.
    ///
    /// Writes `frames` frames of SMPTE 12M LTC from the timecode given, at the
    /// frame rate chosen or the session's own, into a mono 16-bit WAV of
    /// `path`. The timecode's frame number is checked against the rate, and a
    /// dropped label is refused. A frame rate LTC does not support, a level
    /// outside minus sixty to zero decibels, a sample rate outside the
    /// tree's range and an encode past the sample cap are refused by name.
    sound.ltc.encode {
        area: "sound",
        layer: "sound",
        icon: "wave",
        menu: ("File", "Linear Timecode"),
        params: {
            /// Where the WAV file is written.
            path: Text,
            /// The first timecode, written `HH:MM:SS:FF`.
            timecode: Text,
            /// The frame rate: one of the six LTC supports. The session's
            /// without it.
            rate: Option<Text>,
            /// How many frames to write. One without it.
            frames: Option<Number>,
            /// The samples a second of the file. The session's without it.
            sample_rate: Option<Number>,
            /// The output level, in decibels, from minus sixty to zero. Minus
            /// twenty without it.
            level_db: Option<Number>,
        },
        run: {
            let id = "sound.ltc.encode".to_string();
            let rate = rate_of(&id, self.rate.as_ref().map(|rate| rate.0.as_str()), session.document())?;
            let parsed = Timecode::parse(&self.timecode.0).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message,
            })?;
            parsed.validate(rate).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message,
            })?;
            let frames = match &self.frames {
                Some(frames) => whole(*frames, &id, "the frame count", 1, MAX_ENCODE_FRAMES)?,
                None => 1,
            };
            let sample_rate = match &self.sample_rate {
                Some(rate) => whole(*rate, &id, "the sample rate", MIN_SAMPLE_RATE, MAX_SAMPLE_RATE)?,
                None => i64::from(session_of(session.document()).sample_rate),
            };
            let level_db = match &self.level_db {
                Some(level) => {
                    let value = level.0;
                    if !value.is_finite() || !(MIN_LEVEL_DB..=MAX_LEVEL_DB).contains(&value) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "the level is from {MIN_LEVEL_DB} to {MAX_LEVEL_DB} decibels, and {value} is not one"
                            ),
                        });
                    }
                    value
                }
                None => DEFAULT_LEVEL_DB,
            };
            let mut encoder = Encoder::new(sample_rate, rate, level_db).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message,
            })?;
            encoder.start(parsed);
            let frame_samples = encoder.frame_samples();
            let total = (frame_samples * frames as f64).round();
            if !total.is_finite() || total < 1.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the encode is not a whole number of samples".to_string(),
                });
            }
            if total > MAX_ENCODE_SAMPLES as f64 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the encode is {} samples and the most is {MAX_ENCODE_SAMPLES}",
                        total as i64
                    ),
                });
            }
            let mut samples = vec![0.0_f32; total as usize];
            encoder.fill(&mut samples);
            let bytes = craftkit_wav::write(1, sample_rate as u32, &samples);
            let path = self.path.0.clone();
            std::fs::write(&path, &bytes).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("{path}: {error}"),
            })?;
            Ok(Outcome::new(format!("wrote {frames} frames of LTC to `{path}`")).with_data(json!({
                "path": path,
                "bytes": bytes.len(),
                "sample_rate": sample_rate,
                "rate": rate.label(),
                "timecode": parsed.format(rate),
                "frames": frames,
                "samples": samples.len(),
                "frame_samples": frame_samples,
                "level_db": level_db,
            })))
        }
    }

    /// **Decode linear timecode** from a WAV file.
    ///
    /// Reads one channel of the file named `path` and reports every frame it
    /// finds: the timecode, the rate, whether it was played forward or
    /// backward, the sample it starts at and whether its parity is right. The
    /// rate is the one named or found by trying the six LTC rates; `speed`
    /// says how fast the file plays, `channel` which channel to read and
    /// `max_frames` how many frame entries the answer carries. A speed, level
    /// or file outside the bounds is refused by name.
    sound.ltc.decode {
        area: "sound",
        layer: "sound",
        icon: "wave",
        menu: ("File", "Linear Timecode"),
        params: {
            /// The WAV file to read.
            path: Text,
            /// The frame rate to decode at: one of the six LTC supports.
            /// Found by trying them without it.
            rate: Option<Text>,
            /// Which channel of the file to read. The first without it.
            channel: Option<Number>,
            /// How fast the file plays: from a quarter to four times. One
            /// without it.
            speed: Option<Number>,
            /// The most frame entries the answer carries. 4096 without it.
            max_frames: Option<Number>,
        },
        run: {
            let id = "sound.ltc.decode".to_string();
            let channel = match &self.channel {
                Some(channel) => whole(*channel, &id, "the channel", 0, i64::from(u16::MAX))?,
                None => 0,
            };
            let speed = match &self.speed {
                Some(speed) => {
                    let value = speed.0;
                    if !value.is_finite() || !(0.25..=4.0).contains(&value) {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!("the speed is from 0.25 to 4 and {value} is not one"),
                        });
                    }
                    value
                }
                None => 1.0,
            };
            let max_frames = match &self.max_frames {
                Some(frames) => whole(*frames, &id, "the frame count", 1, MAX_FRAME_ENTRIES)?,
                None => 4096,
            };
            let explicit = match &self.rate {
                Some(rate) => Some(rate_of(&id, Some(rate.0.as_str()), session.document())?),
                None => None,
            };
            let path = self.path.0.clone();
            let size = std::fs::metadata(&path)
                .map_err(|error| EngineError::Failed {
                    id: id.clone(),
                    message: format!("{path}: {error}"),
                })?
                .len();
            if size > MAX_READ_BYTES {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("{path}: too large to read (at most {MAX_READ_BYTES} bytes)"),
                });
            }
            let bytes = std::fs::read(&path).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("{path}: {error}"),
            })?;
            if bytes.len() as u64 > MAX_READ_BYTES {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("{path}: too large to read (at most {MAX_READ_BYTES} bytes)"),
                });
            }
            let limits = craftkit_wav::Limits {
                max_bytes: MAX_READ_BYTES as usize,
                max_channels: 8,
                max_rate: MAX_SAMPLE_RATE as u32,
                max_frames: MAX_DECODE_FRAMES,
            };
            let sound = craftkit_wav::read(&bytes, &limits).map_err(|error| EngineError::Failed {
                id: id.clone(),
                message: format!("{path}: {error}"),
            })?;
            let channels = usize::from(sound.channels.max(1));
            if channel as usize >= channels {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("channel {channel} is outside the file's {channels} channels"),
                });
            }
            let signal: Vec<f32> = sound
                .samples
                .chunks_exact(channels)
                .filter_map(|frame| frame.get(channel as usize).copied())
                .collect();
            let sample_rate = f64::from(sound.rate);
            if sample_rate <= 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("{path}: the file has no sample rate"),
                });
            }
            let rate = match explicit {
                Some(rate) => rate,
                None => {
                    let session_rate = session_of(session.document()).frame_rate;
                    let fallback = LtcRate::from_label(&session_rate).unwrap_or(LtcRate::Fps30);
                    let window_len = (sample_rate * 10.0) as usize;
                    let window = signal.get(..window_len.min(signal.len())).unwrap_or(&signal);
                    let mut best = fallback;
                    let mut best_count = 0_usize;
                    let mut best_matches = false;
                    let mut candidates = vec![fallback];
                    candidates.extend(SUPPORTED_RATES.iter().copied().filter(|rate| *rate != fallback));
                    for candidate in candidates {
                        let mut decoder = Decoder::new(sample_rate, candidate);
                        decoder.set_speed(speed);
                        let mut count = 0_usize;
                        decoder.push(window, |_| count = count.saturating_add(1));
                        let matches = decoder.status().rate == Some(candidate);
                        if count > best_count || (count == best_count && matches && !best_matches) {
                            best_count = count;
                            best = candidate;
                            best_matches = matches;
                        }
                    }
                    best
                }
            };
            let mut decoder = Decoder::new(sample_rate, rate);
            decoder.set_speed(speed);
            let mut frames = Vec::new();
            let mut first: Option<String> = None;
            let mut last: Option<String> = None;
            let mut count = 0_u64;
            let mut directions: Vec<&'static str> = Vec::new();
            decoder.push(&signal, |frame| {
                count = count.saturating_add(1);
                let label = frame.timecode.format(frame.rate);
                if first.is_none() {
                    first = Some(label.clone());
                }
                last = Some(label.clone());
                if !directions.contains(&frame.direction.as_str()) {
                    directions.push(frame.direction.as_str());
                }
                if frames.len() < max_frames as usize {
                    frames.push(json!({
                        "timecode": label,
                        "rate": frame.rate.label(),
                        "direction": frame.direction.as_str(),
                        "sample": frame.sample,
                        "parity_ok": frame.parity_ok,
                        "measured_fps": frame.measured_fps,
                    }));
                }
            });
            let status = decoder.status();
            Ok(Outcome::new(format!("read {count} LTC frames from `{path}`")).with_data(json!({
                "path": path,
                "sample_rate": sound.rate,
                "channels": channels,
                "frames_seen": count,
                "first": first,
                "last": last,
                "rate": status.rate.map(|rate| rate.label()),
                "directions": directions,
                "parity_errors": status.parity_errors,
                "errors": status.errors,
                "locked": status.locked,
                "speed": speed,
                "frames": frames,
                "truncated": count > max_frames as u64,
            })))
        }
    }
}
