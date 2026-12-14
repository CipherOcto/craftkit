//! The **writer**: a picture written out as a TIFF file.
//!
//! The file is written in the order a reader wants it: the header, the
//! pixels, the directory and the values that do not fit beside their
//! entries. The one number that is not known when the header is
//! written — where the first directory is — is patched in at the end.

use crate::raster::Raster;
use crate::tags;
use crate::{ByteOrder, Error};
use crate::{FieldType, Value};

/// The **magic number** of the classic file.
const CLASSIC: u16 = 42;

/// The **magic number** of the BigTIFF file.
const BIG: u16 = 43;

/// How the file is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteOptions {
    /// The order the numbers are written in.
    pub order: ByteOrder,
    /// Whether the file is a **BigTIFF**.
    pub big: bool,
    /// How many rows a strip holds.
    pub rows_per_strip: u32,
}

impl Default for WriteOptions {
    fn default() -> WriteOptions {
        WriteOptions { order: ByteOrder::Little, big: false, rows_per_strip: 0 }
    }
}

/// Write a picture as a TIFF file.
///
/// The rows per strip are the caller's: without them the whole
/// picture is one strip, and a picture of one strip is a picture of
/// one piece.
pub fn write(raster: &Raster, options: &WriteOptions) -> Result<Vec<u8>, Error> {
    if raster.width == 0 || raster.height == 0 {
        return Err(Error::Invalid("a picture of no size".to_string()));
    }
    let channels = raster.channels;
    if !matches!(channels, 1 | 3 | 4) {
        return Err(Error::Invalid(format!("a picture of {channels} samples a pixel is not a picture")));
    }
    let wanted = raster.pixels() as usize * channels as usize;
    if raster.samples.len() < wanted {
        return Err(Error::Invalid("the picture is short of samples".to_string()));
    }
    let rows_per_strip =
        if options.rows_per_strip == 0 { raster.height } else { options.rows_per_strip.min(raster.height) };
    let strips = raster.height.div_ceil(rows_per_strip);

    let order = options.order;
    let mut out: Vec<u8> = Vec::new();
    // The header, with the place of the first directory left empty.
    match order {
        ByteOrder::Little => out.extend_from_slice(b"II"),
        ByteOrder::Big => out.extend_from_slice(b"MM"),
    }
    if options.big {
        order.put_u16(&mut out, BIG);
        order.put_u16(&mut out, 8);
        order.put_u16(&mut out, 0);
        order.put_u64(&mut out, 0);
    } else {
        order.put_u16(&mut out, CLASSIC);
        order.put_u32(&mut out, 0);
    }

    // The pixels: the strips, one after another.
    let mut strip_offsets: Vec<u64> = Vec::with_capacity(strips as usize);
    let mut strip_lengths: Vec<u64> = Vec::with_capacity(strips as usize);
    for strip in 0..strips {
        let first = strip * rows_per_strip;
        let rows = rows_per_strip.min(raster.height - first);
        let start = first as usize * raster.width as usize * channels as usize;
        let end = start + rows as usize * raster.width as usize * channels as usize;
        let bytes = raster.samples.get(start..end).unwrap_or(&[]).to_vec();
        if out.len() % 2 == 1 {
            out.push(0);
        }
        strip_offsets.push(out.len() as u64);
        strip_lengths.push(bytes.len() as u64);
        out.extend_from_slice(&bytes);
    }

    // The entries of the directory, in the order the tags are in.
    let entries: Vec<(u16, Value)> = vec![
        (tags::IMAGE_WIDTH, Value::Long(vec![raster.width])),
        (tags::IMAGE_LENGTH, Value::Long(vec![raster.height])),
        (tags::BITS_PER_SAMPLE, Value::Short(vec![8; channels as usize])),
        (tags::COMPRESSION, Value::Short(vec![tags::compression::NONE])),
        (
            tags::PHOTOMETRIC,
            Value::Short(vec![if channels == 1 {
                tags::photometric::BLACK_IS_ZERO
            } else {
                tags::photometric::RGB
            }]),
        ),
        (tags::STRIP_OFFSETS, Value::Long(strip_offsets.iter().map(|offset| *offset as u32).collect())),
        (tags::SAMPLES_PER_PIXEL, Value::Short(vec![channels as u16])),
        (tags::ROWS_PER_STRIP, Value::Long(vec![rows_per_strip])),
        (tags::STRIP_BYTE_COUNTS, Value::Long(strip_lengths.iter().map(|length| *length as u32).collect())),
        (tags::PLANAR_CONFIGURATION, Value::Short(vec![1])),
    ];

    // The encoded values: what each entry holds, and how long it is.
    let mut encoded: Vec<(u16, FieldType, u64, Vec<u8>)> = Vec::with_capacity(entries.len());
    for (tag, value) in entries {
        let kind = value.field_type();
        let count = value.count() as u64;
        let mut bytes = Vec::new();
        value.encode(order, &mut bytes);
        encoded.push((tag, kind, count, bytes));
    }

    let entry_size: u64 = if options.big { 20 } else { 12 };
    let count_field: u64 = if options.big { 8 } else { 2 };
    let inline: u64 = if options.big { 8 } else { 4 };
    let directory_size = count_field + encoded.len() as u64 * entry_size + inline;
    let directory_at = out.len() as u64;
    if !options.big && directory_at + directory_size > u64::from(u32::MAX) {
        return Err(Error::Limit("the size of a file"));
    }
    // The values that do not fit beside their entries are written
    // after the directory: where each one goes is worked out first,
    // because the directory itself has to be written before them.
    let mut values_at = directory_at + directory_size;
    let mut value_offsets: Vec<Option<u64>> = Vec::with_capacity(encoded.len());
    let mut value_bodies: Vec<(u64, Vec<u8>)> = Vec::with_capacity(encoded.len());
    for (_, _, _, bytes) in &encoded {
        if bytes.len() as u64 <= inline {
            value_offsets.push(None);
            continue;
        }
        if values_at % 2 == 1 {
            values_at += 1;
        }
        value_offsets.push(Some(values_at));
        value_bodies.push((values_at, bytes.clone()));
        values_at += bytes.len() as u64;
    }

    // The directory itself.
    if options.big {
        order.put_u64(&mut out, encoded.len() as u64);
    } else {
        order.put_u16(&mut out, encoded.len() as u16);
    }
    for (index, (tag, kind, count, bytes)) in encoded.iter().enumerate() {
        order.put_u16(&mut out, *tag);
        order.put_u16(&mut out, kind.code());
        if options.big {
            order.put_u64(&mut out, *count);
        } else {
            order.put_u32(&mut out, *count as u32);
        }
        match value_offsets[index] {
            Some(offset) => {
                if options.big {
                    order.put_u64(&mut out, offset);
                } else {
                    order.put_u32(&mut out, offset as u32);
                }
            }
            None => {
                let mut inline_bytes = bytes.clone();
                inline_bytes.resize(inline as usize, 0);
                out.extend_from_slice(&inline_bytes);
            }
        }
    }
    // The next directory of the chain: there is none.
    if options.big {
        order.put_u64(&mut out, 0);
    } else {
        order.put_u32(&mut out, 0);
    }

    // And the values that do not fit beside their entries, at the
    // places they were given.
    for (at, body) in value_bodies {
        let at = at as usize;
        while out.len() < at {
            out.push(0);
        }
        out.extend_from_slice(&body);
    }

    // And the header, which now knows where the first directory is.
    if options.big {
        let bytes =
            if order == ByteOrder::Little { directory_at.to_le_bytes() } else { directory_at.to_be_bytes() };
        out[8..16].copy_from_slice(&bytes);
    } else {
        let narrow = directory_at as u32;
        let bytes = if order == ByteOrder::Little { narrow.to_le_bytes() } else { narrow.to_be_bytes() };
        out[4..8].copy_from_slice(&bytes);
    }
    Ok(out)
}
