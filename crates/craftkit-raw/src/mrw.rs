//! The **MRW**: the one raw container that is not a TIFF at all.
//!
//! An MRW file is a list of **blocks**: the first four bytes are the
//! signature, then a big-endian length, and then the blocks. Each block
//! is a four-byte name, a big-endian length and its bytes. The block
//! that says the size of the sensor is the **PRD**, and the samples are
//! at the end of the file, after the blocks.

use crate::unpack;
use crate::{Camera, Cfa, Error, MAX_RAW_DIMENSION, Orientation, RawFormat, RawImage, Rect};

/// The most **blocks** a file may hold.
///
/// A real file has four or five, and the bound is the tree's own.
pub const MAX_MRW_BLOCKS: usize = 64;

/// The name of the block that says the size of the sensor.
const PRD: &[u8; 3] = b"PRD";
/// The storage of the samples: two twelve-bit samples in three bytes.
const PACKED_12: u8 = 0x59;
/// The storage of the samples: one twelve-bit sample in a word.
const WORDS_16: u8 = 0x52;

/// Read an MRW file.
pub fn read_mrw(bytes: &[u8]) -> Result<RawImage, Error> {
    let blocks = parse(bytes)?;
    let prd = blocks.blocks.iter().find(|(name, _)| name == PRD).map(|(_, data)| *data).ok_or_else(|| {
        Error::Unsupported("an MRW file with no block that says the size of the sensor".to_string())
    })?;
    let width = big_endian(prd, 10)? as u32;
    let height = big_endian(prd, 8)? as u32;
    let image_width = big_endian(prd, 14)? as u32;
    let image_height = big_endian(prd, 12)? as u32;
    let size = prd.get(16).copied();
    let storage = prd.get(18).copied();
    let packed = match (size, storage) {
        (Some(12), Some(PACKED_12)) => true,
        (Some(16), Some(WORDS_16)) => false,
        _ => {
            return Err(Error::Unsupported(format!("an MRW file with the storage {size:?} of {storage:?}")));
        }
    };
    let layout = big_endian(prd, 22)?;
    let pattern = match layout {
        1 => vec![0u8, 1, 1, 2],
        4 => vec![2u8, 1, 1, 0],
        other => return Err(Error::Unsupported(format!("an MRW file with the layout {other}"))),
    };
    if width == 0 || height == 0 {
        return Err(Error::Malformed("the MRW file has no sensor size".to_string()));
    }
    if width > MAX_RAW_DIMENSION || height > MAX_RAW_DIMENSION {
        return Err(Error::TooLarge { what: "pixels a side", limit: u64::from(MAX_RAW_DIMENSION) });
    }
    if packed && !width.is_multiple_of(2) {
        return Err(Error::Malformed("the MRW file has an odd width".to_string()));
    }
    let count = width as usize * height as usize;
    let need = if packed { count / 2 * 3 } else { count * 2 };
    let source = bytes.get(blocks.data_offset..).and_then(|rest| rest.get(..need)).ok_or(Error::Truncated)?;
    let mut samples = if packed {
        unpack::unpack_msb(source, 12, count)?
    } else {
        let mut words = unpack::unpack_words16(source, false, count)?;
        for sample in words.iter_mut() {
            *sample = (*sample).min(4095);
        }
        words
    };
    samples.truncate(count);

    Ok(RawImage {
        format: RawFormat::Mrw,
        width,
        height,
        bits: 12,
        samples,
        cfa: Some(Cfa { width: 2, height: 2, pattern }),
        black: None,
        white: Some(4095),
        active_area: None,
        crop: Some(Rect { x: 0, y: 0, width: image_width.min(width), height: image_height.min(height) }),
        orientation: Orientation::Normal,
        camera: Camera::default(),
    })
}

/// The blocks of a file, and where the samples are.
struct Blocks<'a> {
    /// The blocks, in file order: a name and its bytes.
    blocks: Vec<([u8; 3], &'a [u8])>,
    /// Where the samples are in the file.
    data_offset: usize,
}

/// The blocks of an MRW file.
fn parse(bytes: &[u8]) -> Result<Blocks<'_>, Error> {
    if !bytes.starts_with(b"\0MRM") {
        return Err(Error::NotRaw);
    }
    let length = big_endian32(bytes, 4)? as usize;
    let data_offset = length.checked_add(8).ok_or(Error::Truncated)?;
    if data_offset > bytes.len() {
        return Err(Error::Truncated);
    }
    let mut blocks: Vec<([u8; 3], &[u8])> = Vec::new();
    let mut at = 8usize;
    while blocks.len() < MAX_MRW_BLOCKS && at + 8 <= data_offset {
        let Some(name) = bytes.get(at..at + 4) else { break };
        let length = big_endian32(bytes, at + 4)? as usize;
        let start = at + 8;
        let Some(end) = start.checked_add(length).filter(|end| *end <= data_offset) else { break };
        let Some(data) = bytes.get(start..end) else { break };
        if name[0] == 0 {
            blocks.push(([name[1], name[2], name[3]], data));
        }
        at = end;
    }
    Ok(Blocks { blocks, data_offset })
}

/// A number of four bytes, big-endian.
fn big_endian32(bytes: &[u8], at: usize) -> Result<u32, Error> {
    let four = bytes.get(at..at + 4).ok_or(Error::Truncated)?;
    Ok(u32::from_be_bytes([four[0], four[1], four[2], four[3]]))
}

/// A number of two bytes, big-endian.
fn big_endian(bytes: &[u8], at: usize) -> Result<u16, Error> {
    let pair = bytes.get(at..at + 2).ok_or(Error::Truncated)?;
    Ok(u16::from_be_bytes([pair[0], pair[1]]))
}
