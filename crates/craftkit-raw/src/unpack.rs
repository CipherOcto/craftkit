//! The **bits** of a mosaic: how the samples are packed in the bytes.
//!
//! Three packings cover the containers this crate reads, and each of
//! them is a **row** of samples with a rule of its own.

use crate::Error;

/// The most **samples** one mosaic may hold.
pub const MAX_RAW_SAMPLES: usize = 64 * 1024 * 1024;

/// Unpack a row of **packed** samples: the bits of a sample are the
/// high bits of the stream, and the next sample starts where that one
/// ended.
///
/// A row of twelve-bit samples is three bytes for every two of them,
/// and a row of sixteen-bit samples is two bytes for every one.
pub fn unpack_msb(bytes: &[u8], bits: u16, count: usize) -> Result<Vec<u16>, Error> {
    if bits == 0 || bits > 16 {
        return Err(Error::Unsupported(format!("a sample of {bits} bits")));
    }
    let mut out = Vec::with_capacity(count);
    let mut at = 0usize;
    let mut held: u32 = 0;
    let mut filled = 0u32;
    for _ in 0..count {
        while filled < u32::from(bits) {
            let Some(byte) = bytes.get(at) else { return Err(Error::Truncated) };
            held = (held << 8) | u32::from(*byte);
            filled += 8;
            at += 1;
        }
        filled -= u32::from(bits);
        let value = (held >> filled) & ((1u32 << bits) - 1);
        out.push(value as u16);
    }
    Ok(out)
}

/// Unpack a row of **words**: one sample is two bytes, and the bytes
/// are in the order the file says.
pub fn unpack_words16(bytes: &[u8], little_endian: bool, count: usize) -> Result<Vec<u16>, Error> {
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let at = index * 2;
        let Some(pair) = bytes.get(at..at + 2) else { return Err(Error::Truncated) };
        let value = if little_endian {
            u16::from_le_bytes([pair[0], pair[1]])
        } else {
            u16::from_be_bytes([pair[0], pair[1]])
        };
        out.push(value);
    }
    Ok(out)
}

/// Unpack a row of **blocks**: sixteen bytes hold ten twelve-bit
/// samples and a byte of nothing at the end.
///
/// The samples of a block are packed two to three bytes: the first is
/// the high four bits of the first byte and the low four of the second,
/// the second is the low four of the second byte and the high eight of
/// the third, and the third starts again at the fourth byte.
pub fn unpack_blocks16(bytes: &[u8], count: usize) -> Result<Vec<u16>, Error> {
    let mut out = Vec::with_capacity(count);
    let mut index = 0usize;
    while index < count {
        let pair = index / 2;
        let at = (pair / 5) * 16 + (pair % 5) * 3;
        let Some(triple) = bytes.get(at..at + 3) else { return Err(Error::Truncated) };
        let first = (u16::from(triple[0]) << 4) | u16::from(triple[1] >> 4);
        out.push(first & 0x0fff);
        if index + 1 < count {
            let second = ((u16::from(triple[1]) & 0x0f) << 8) | u16::from(triple[2]);
            out.push(second & 0x0fff);
        }
        index += 2;
    }
    Ok(out)
}
