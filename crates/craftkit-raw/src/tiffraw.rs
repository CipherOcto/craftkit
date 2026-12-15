//! The **TIFF layout**: the containers that are TIFF files, and the
//! mosaic inside them.
//!
//! A raw container in the TIFF layout is a TIFF file whose directories
//! hold a preview, and one of them holds the **mosaic**. The tree's
//! own TIFF reader reads the directories, and this module finds the
//! mosaic, reads its samples, and says what the file says of it.

use craftkit_deflate::Limits as DeflateLimits;
use craftkit_tiff::{Directory, Tiff};

use crate::makers;
use crate::unpack;
use crate::{Camera, Cfa, Error, MAX_RAW_DIMENSION, Orientation, RawFormat, RawImage, Rect};

/// The tag of the **width** of a picture.
const IMAGE_WIDTH: u16 = 256;
/// The tag of the **height** of a picture.
const IMAGE_LENGTH: u16 = 257;
/// The tag of the **bits** of a sample.
const BITS_PER_SAMPLE: u16 = 258;
/// The tag of the **compression** of a picture.
const COMPRESSION: u16 = 259;
/// The tag of what the samples **mean**.
const PHOTOMETRIC: u16 = 262;
/// The tag of the **offsets** of the strips.
const STRIP_OFFSETS: u16 = 273;
/// The tag of the **orientation** of the picture.
const ORIENTATION: u16 = 274;
/// The tag of the **make** of the camera.
const MAKE: u16 = 271;
/// The tag of how many samples a **pixel** has.
const SAMPLES_PER_PIXEL: u16 = 277;
/// The tag of how many **rows** a strip holds.
const ROWS_PER_STRIP: u16 = 278;
/// The tag of the **predictor** of the samples.
const PREDICTOR: u16 = 317;
/// The tag of the **lengths** of the strips.
const STRIP_BYTE_COUNTS: u16 = 279;
/// The tag of the **repeat** of the CFA pattern.
const CFA_REPEAT_PATTERN_DIM: u16 = 33421;
/// The tag of the **CFA pattern** itself.
const CFA_PATTERN: u16 = 33422;
/// The tag of the **black level**.
const BLACK_LEVEL: u16 = 50714;
/// The tag of the **white level**.
const WHITE_LEVEL: u16 = 50717;
/// The tag of the **default crop origin**.
const DEFAULT_CROP_ORIGIN: u16 = 50719;
/// The tag of the **default crop size**.
const DEFAULT_CROP_SIZE: u16 = 50720;
/// The tag of the **active area**.
const ACTIVE_AREA: u16 = 50829;

/// The meaning of the samples of a **mosaic**.
const PHOTOMETRIC_CFA: u16 = 32803;
/// The meaning of the samples of a **linear** picture.
const PHOTOMETRIC_LINEAR_RAW: u16 = 34892;

/// The Exif tag of the **CFA pattern**.
const EXIF_CFA_PATTERN: u16 = 0xa302;

/// How the samples of a mosaic are **packed**.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Packing {
    /// The bits of a sample are the high bits of the stream: a row of
    /// twelve-bit samples is three bytes for every two of them.
    Msb {
        /// How many bits a sample holds.
        bits: u16,
    },
    /// A sample is a **word** of two bytes.
    Words16 {
        /// Whether the bytes of the word are little-endian.
        little_endian: bool,
    },
    /// Sixteen bytes hold ten twelve-bit samples and a byte of nothing.
    Blocks16,
}

impl Packing {
    /// How many bytes a **row** of samples takes.
    fn row_bytes(&self, width: u32) -> usize {
        match self {
            Packing::Msb { bits } => (u64::from(width) * u64::from(*bits)).div_ceil(8) as usize,
            Packing::Words16 { .. } => width as usize * 2,
            Packing::Blocks16 => width as usize * 8 / 5,
        }
    }

    /// The samples of one **row**.
    fn row(&self, bytes: &[u8], width: u32) -> Result<Vec<u16>, Error> {
        match self {
            Packing::Msb { bits } => unpack::unpack_msb(bytes, *bits, width as usize),
            Packing::Words16 { little_endian } => {
                unpack::unpack_words16(bytes, *little_endian, width as usize)
            }
            Packing::Blocks16 => unpack::unpack_blocks16(bytes, width as usize),
        }
    }
}

/// Read a raw file in the TIFF layout.
pub fn read_tiff_raw(bytes: &[u8]) -> Result<RawImage, Error> {
    let tiff = Tiff::read(bytes).map_err(tiff_error)?;
    let Some(first) = tiff.directories.first() else {
        return Err(Error::Malformed("the file has no directory".to_string()));
    };
    let format = makers::maker_of(first);
    let directories = all_directories(&tiff);
    let raw = select_raw(format, &directories)
        .ok_or_else(|| Error::Unsupported(format!("a {} file with no mosaic in it", format.name())))?;
    let width = size_of(raw, IMAGE_WIDTH)?;
    let height = size_of(raw, IMAGE_LENGTH)?;
    if width == 0 || height == 0 {
        return Err(Error::Malformed("the mosaic has no size".to_string()));
    }
    if width > MAX_RAW_DIMENSION || height > MAX_RAW_DIMENSION {
        return Err(Error::TooLarge { what: "pixels a side", limit: u64::from(MAX_RAW_DIMENSION) });
    }
    let samples_per_pixel = number_of(raw, SAMPLES_PER_PIXEL).max(1.0) as u16;
    if samples_per_pixel != 1 {
        return Err(Error::Unsupported(format!("{samples_per_pixel} samples a pixel")));
    }
    let bits = raw
        .value(BITS_PER_SAMPLE)
        .and_then(|value| value.number())
        .filter(|number| number.is_finite() && *number > 0.0)
        .map(|number| number as u16)
        .unwrap_or(16);
    let offsets = raw.offsets(STRIP_OFFSETS);
    let counts = raw.offsets(STRIP_BYTE_COUNTS);
    if offsets.is_empty() {
        return Err(Error::Malformed("the mosaic has no strips".to_string()));
    }
    let strip_bytes: u64 = counts.iter().copied().sum();
    let packing = makers::packing_of(format, raw, bits, strip_bytes, width, height)?;
    let compression = number_of(raw, COMPRESSION).max(0.0) as u16;
    if compression == 32946 {
        return Err(Error::Unsupported("a DNG of floating-point deflate".to_string()));
    }
    let predictor = number_of(raw, PREDICTOR).max(0.0) as u16;
    if predictor > 2 {
        return Err(Error::Unsupported(format!("a mosaic with the predictor {predictor}")));
    }
    let deflated = compression == 8;
    let rows_per_strip = number_of(raw, ROWS_PER_STRIP).max(1.0) as u32;
    let samples =
        read_samples(bytes, &offsets, &counts, packing, width, height, rows_per_strip, deflated, predictor)?;

    Ok(RawImage {
        format,
        width,
        height,
        bits,
        samples,
        cfa: cfa_of(raw, first),
        black: level_of(raw, BLACK_LEVEL),
        white: level_of(raw, WHITE_LEVEL),
        active_area: active_area_of(raw),
        crop: crop_of(raw),
        orientation: Orientation::of(number_of(first, ORIENTATION).max(0.0) as u16),
        camera: Camera {
            make: first.text(MAKE).map(|make| make.trim().to_string()),
            model: makers::model_of(first),
        },
    })
}

/// The samples of the mosaic, strip by strip.
#[allow(clippy::too_many_arguments)]
fn read_samples(
    bytes: &[u8],
    offsets: &[u64],
    counts: &[u64],
    packing: Packing,
    width: u32,
    height: u32,
    rows_per_strip: u32,
    deflated: bool,
    predictor: u16,
) -> Result<Vec<u16>, Error> {
    let row_bytes = packing.row_bytes(width);
    let wanted = width as usize * height as usize;
    let mut samples: Vec<u16> = Vec::with_capacity(wanted);
    let mut row = 0u32;
    for (index, offset) in offsets.iter().enumerate() {
        if row >= height {
            break;
        }
        let len = counts.get(index).copied().unwrap_or(0);
        let Some(strip) = slice_at(bytes, *offset, len) else {
            return Err(Error::Truncated);
        };
        // The **deflate** of a DNG: the strip is a zip stream, and what
        // comes out of it is the packed samples.
        let plain;
        let strip = if deflated {
            plain = craftkit_deflate::zlib(strip, &DeflateLimits::default())
                .map_err(|error| Error::Malformed(format!("the strip is not a zip stream: {error:?}")))?;
            plain.as_slice()
        } else {
            strip
        };
        let rows = rows_per_strip.min(height - row);
        for line in 0..rows {
            let at = line as usize * row_bytes;
            let Some(part) = strip.get(at..at + row_bytes) else {
                return Err(Error::Truncated);
            };
            let mut line = packing.row(part, width)?;
            if predictor == 2 {
                undo_differences(&mut line);
            }
            samples.extend(line);
            row += 1;
        }
    }
    if samples.len() < wanted {
        return Err(Error::Truncated);
    }
    samples.truncate(wanted);
    Ok(samples)
}

/// Every directory of a file: the chain, and the directories under each.
fn all_directories(tiff: &Tiff) -> Vec<Directory> {
    let mut out: Vec<Directory> = Vec::new();
    for directory in &tiff.directories {
        collect(directory, &mut out);
    }
    out
}

/// The directories under one, and the one itself.
fn collect(directory: &Directory, out: &mut Vec<Directory>) {
    out.push(directory.clone());
    for sub in &directory.sub_directories {
        collect(sub, out);
    }
    if let Some(exif) = &directory.exif {
        collect(exif, out);
    }
}

/// The directory that holds the **mosaic**.
fn select_raw(format: RawFormat, directories: &[Directory]) -> Option<&Directory> {
    match format {
        // The **PEF** keeps its mosaic in the first directory.
        RawFormat::Pef => directories.first(),
        // The **SRW** keeps it in the directory whose compression is one
        // of its own.
        RawFormat::Srw => directories
            .iter()
            .find(|directory| {
                let compression = directory.number(COMPRESSION).unwrap_or(0.0);
                (32769..=32773).contains(&(compression as u16)) && directory.value(IMAGE_WIDTH).is_some()
            })
            .or_else(|| directories.first()),
        // The rest keep it in the directory whose samples are a mosaic.
        _ => directories
            .iter()
            .filter(|directory| {
                let photometric = directory.number(PHOTOMETRIC).unwrap_or(0.0) as u16;
                photometric == PHOTOMETRIC_CFA || photometric == PHOTOMETRIC_LINEAR_RAW
            })
            .max_by_key(|directory| {
                let width = directory.number(IMAGE_WIDTH).unwrap_or(0.0);
                let height = directory.number(IMAGE_LENGTH).unwrap_or(0.0);
                (width * height) as u64
            }),
    }
}

/// The **pattern** of the colours of the mosaic.
///
/// The pattern is read from the tags of the mosaic, and then from the
/// Exif tags of the file, and a file that has neither is an **RGGB**
/// one — and the file says so by saying nothing.
fn cfa_of(raw: &Directory, first: &Directory) -> Option<Cfa> {
    if let Some(cfa) = cfa_from_tags(raw) {
        return Some(cfa);
    }
    for directory in std::iter::once(first).chain(std::iter::once(raw)) {
        if let Some(exif) = &directory.exif
            && let Some(cfa) = cfa_from_exif(exif)
        {
            return Some(cfa);
        }
    }
    Some(Cfa { width: 2, height: 2, pattern: vec![0, 1, 1, 2] })
}

/// The pattern from the tags of the mosaic.
fn cfa_from_tags(directory: &Directory) -> Option<Cfa> {
    let repeat = directory.numbers(CFA_REPEAT_PATTERN_DIM);
    let pattern = directory.value(CFA_PATTERN)?;
    let bytes = pattern.bytes();
    if repeat.len() < 2 || bytes.is_empty() {
        return None;
    }
    let width = repeat[0] as u16;
    let height = repeat[1] as u16;
    if width == 0 || height == 0 || (width as usize) * (height as usize) > bytes.len() {
        return None;
    }
    Some(Cfa { width, height, pattern: bytes[..width as usize * height as usize].to_vec() })
}

/// The pattern from the Exif tags of a file.
fn cfa_from_exif(exif: &Directory) -> Option<Cfa> {
    let value = exif.value(EXIF_CFA_PATTERN)?;
    let bytes = value.bytes();
    if bytes.len() < 8 {
        return None;
    }
    // Two repeat counts, and then the colours.
    let width = u16::from_be_bytes([bytes[0], bytes[1]]);
    let height = u16::from_be_bytes([bytes[2], bytes[3]]);
    if width == 0 || height == 0 || (width as usize) * (height as usize) > bytes.len() - 4 {
        return None;
    }
    Some(Cfa { width, height, pattern: bytes[4..4 + width as usize * height as usize].to_vec() })
}

/// The **black** or the **white** level of a file.
fn level_of(directory: &Directory, tag: u16) -> Option<u32> {
    let number = directory.number(tag)?;
    if !number.is_finite() || number < 0.0 {
        return None;
    }
    Some(number as u32)
}

/// The **valid** part of the frame.
fn active_area_of(directory: &Directory) -> Option<Rect> {
    let numbers = directory.numbers(ACTIVE_AREA);
    if numbers.len() < 4 {
        return None;
    }
    // The area is the top, the left, the bottom and the right.
    let top = numbers[0];
    let left = numbers[1];
    let bottom = numbers[2];
    let right = numbers[3];
    if [top, left, bottom, right].iter().any(|value| !value.is_finite() || *value < 0.0) {
        return None;
    }
    Some(Rect {
        x: left as u32,
        y: top as u32,
        width: (right - left).max(0.0) as u32,
        height: (bottom - top).max(0.0) as u32,
    })
}

/// The **crop** the file says is the picture.
fn crop_of(directory: &Directory) -> Option<Rect> {
    let origin = directory.numbers(DEFAULT_CROP_ORIGIN);
    let size = directory.numbers(DEFAULT_CROP_SIZE);
    if origin.len() < 2 || size.len() < 2 {
        return None;
    }
    let values = [origin[0], origin[1], size[0], size[1]];
    if values.iter().any(|value| !value.is_finite() || *value < 0.0) {
        return None;
    }
    Some(Rect { x: origin[0] as u32, y: origin[1] as u32, width: size[0] as u32, height: size[1] as u32 })
}

/// The **differences** of a row, put back.
///
/// The predictor of a row that is the difference of its neighbour is
/// undone here: each sample is the one before it plus what the file
/// says.
fn undo_differences(row: &mut [u16]) {
    for index in 1..row.len() {
        row[index] = row[index].wrapping_add(row[index - 1]);
    }
}

/// The size a tag says.
fn size_of(directory: &Directory, tag: u16) -> Result<u32, Error> {
    let number = directory.number(tag).unwrap_or(0.0);
    if !number.is_finite() || number < 0.0 {
        return Err(Error::Malformed(format!("the tag {tag} is not a size")));
    }
    Ok(number as u32)
}

/// The number a tag says.
fn number_of(directory: &Directory, tag: u16) -> f64 {
    directory.number(tag).filter(|number| number.is_finite()).unwrap_or(0.0)
}

/// The bytes at a place in the file.
fn slice_at(bytes: &[u8], at: u64, len: u64) -> Option<&[u8]> {
    let start = usize::try_from(at).ok()?;
    let width = usize::try_from(len).ok()?;
    let end = start.checked_add(width)?;
    bytes.get(start..end)
}

/// The error of the TIFF reader, as the error of this crate.
fn tiff_error(error: craftkit_tiff::Error) -> Error {
    match error {
        craftkit_tiff::Error::NotTiff => Error::NotRaw,
        craftkit_tiff::Error::Truncated(_) => Error::Truncated,
        craftkit_tiff::Error::Invalid(message) => Error::Malformed(message),
        craftkit_tiff::Error::Limit(_) => Error::TooLarge { what: "bytes", limit: crate::MAX_RAW_FILE_BYTES },
        craftkit_tiff::Error::MissingTag(tag) => Error::Malformed(format!("the mosaic needs the tag {tag}")),
    }
}
