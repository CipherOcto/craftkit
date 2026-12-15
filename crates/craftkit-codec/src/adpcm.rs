//! The **ADPCM** family: one machine with three front ends.
//!
//! ADPCM is a **predictor** and a **step size**: each code says how far
//! the next sample is from the one the predictor expects, and the step
//! says how big that step is. The code is a sign and a magnitude, and
//! the magnitude moves the step index by a table that is the same for
//! every dialect.
//!
//! The three dialects this crate holds differ in their **block layout**
//! and in their **nibble order**:
//!
//! - the **IMA** one — the WAV blocks of format tag `0x0011`;
//! - the **Microsoft** one — the WAV blocks of format tag `0x0002`;
//! - the **Yamaha** one — a raw stream of four-bit codes, no header.

use crate::Error;

/// The **IMA** step sizes: the table of the IMA recommended practices.
pub const STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88,
    97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658,
    724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660,
    4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818,
    18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

/// The most **channels** a block may hold.
pub const MAX_ADPCM_CHANNELS: usize = 8;

/// A sample, inside the range of sixteen bits.
pub fn clip16(value: i32) -> i32 {
    value.clamp(i32::from(i16::MIN), i32::from(i16::MAX))
}

/// The step size at an index, held inside the table.
pub fn step_at(index: i32) -> i32 {
    STEP_TABLE.get(index.clamp(0, 88) as usize).copied().unwrap_or(7)
}

/// The error a malformed stream gives.
pub(crate) fn malformed(message: &str) -> Error {
    Error::Malformed(message.to_string())
}

/// The error a bad input gives.
pub(crate) fn invalid(message: &str) -> Error {
    Error::InvalidInput(message.to_string())
}

pub mod ima;
pub mod ms;
pub mod yamaha;
