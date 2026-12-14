//! The **image** a directory describes: its size, and the pieces it is
//! made of.
//!
//! A TIFF picture is not one block of pixels: it is **strips** — rows
//! of the picture, one after another — or **tiles** — blocks of it,
//! side by side. Which one it is, and how big the pieces are, is what
//! the tags say.

use crate::directory::Directory;
use crate::tags;
use crate::{Error, MAX_TIFF_CHUNKS};

/// The **layout** of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// **Strips**: rows of the picture, one after another.
    Strips {
        /// How many rows a strip holds.
        rows_per_strip: u32,
    },
    /// **Tiles**: blocks of the picture, side by side.
    Tiles {
        /// How wide a tile is.
        width: u32,
        /// How tall a tile is.
        height: u32,
    },
}

/// One **piece** of a picture.
///
/// The piece knows where it is in the picture and how big it is, and
/// where in the file its bytes are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chunk {
    /// Which piece it is, counting from the first.
    pub index: usize,
    /// Where it starts, across, in pixels.
    pub x: u32,
    /// Where it starts, down, in pixels.
    pub y: u32,
    /// How wide it is, in pixels.
    ///
    /// A tile is the size of a tile even where it hangs over the edge
    /// of the picture: the bytes are the bytes of a whole tile.
    pub width: u32,
    /// How tall it is, in pixels.
    pub height: u32,
    /// Which **plane** it is of: the second plane of a picture whose
    /// samples are one after another.
    pub plane: u16,
    /// Where its bytes are in the file.
    pub offset: u64,
    /// How long its bytes are.
    pub len: u64,
}

/// What the samples of a picture **mean**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Photometric {
    /// Zero is white.
    WhiteIsZero,
    /// Zero is black.
    BlackIsZero,
    /// The samples are red, green and blue.
    Rgb,
    /// The samples are a brightness and two chromas.
    YCbCr,
    /// Something the tree does not name.
    Other(u16),
}

impl Photometric {
    /// The meaning of that number.
    pub fn of(code: u16) -> Photometric {
        match code {
            tags::photometric::WHITE_IS_ZERO => Photometric::WhiteIsZero,
            tags::photometric::BLACK_IS_ZERO => Photometric::BlackIsZero,
            tags::photometric::RGB => Photometric::Rgb,
            tags::photometric::YCBCR => Photometric::YCbCr,
            other => Photometric::Other(other),
        }
    }

    /// The number the file writes for that meaning.
    pub fn code(self) -> u16 {
        match self {
            Photometric::WhiteIsZero => tags::photometric::WHITE_IS_ZERO,
            Photometric::BlackIsZero => tags::photometric::BLACK_IS_ZERO,
            Photometric::Rgb => tags::photometric::RGB,
            Photometric::YCbCr => tags::photometric::YCBCR,
            Photometric::Other(code) => code,
        }
    }
}

/// The **picture** a directory describes.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    /// How wide it is, in pixels.
    pub width: u32,
    /// How tall it is, in pixels.
    pub height: u32,
    /// The bits of each sample: eight, in the pictures the tree reads.
    pub bits_per_sample: Vec<u16>,
    /// How many samples a pixel has: one for grey, three for colour.
    pub samples_per_pixel: u16,
    /// How the data is compressed.
    pub compression: u16,
    /// What the samples mean.
    pub photometric: Photometric,
    /// Whether the samples are together or one after another.
    pub planar: u16,
    /// How the picture is laid out: strips or tiles.
    pub layout: Layout,
    /// The pieces it is made of.
    pub chunks: Vec<Chunk>,
}

impl Image {
    /// The picture that directory describes.
    ///
    /// The **length** of the file is needed, because a piece whose
    /// length the file does not say is as long as the room there is
    /// between it and the piece after it.
    pub fn of(directory: &Directory, data_len: u64) -> Result<Image, Error> {
        let width = size_of(directory, tags::IMAGE_WIDTH)?;
        let height = size_of(directory, tags::IMAGE_LENGTH)?;
        if width == 0 || height == 0 {
            return Err(Error::Invalid("the picture has no size".to_string()));
        }
        let bits = bits_of(directory)?;
        let samples = directory.number(tags::SAMPLES_PER_PIXEL).unwrap_or(1.0);
        let samples_per_pixel = if samples.is_finite() && samples >= 1.0 { samples as u16 } else { 1 };
        let compression = directory.number(tags::COMPRESSION).unwrap_or(1.0);
        let compression = if compression.is_finite() && compression >= 0.0 { compression as u16 } else { 1 };
        let photometric = Photometric::of(number_of(directory, tags::PHOTOMETRIC, 1.0)? as u16);
        let planar = directory.number(tags::PLANAR_CONFIGURATION).unwrap_or(1.0);
        let planar = if planar.is_finite() && planar >= 1.0 { planar as u16 } else { 1 };

        let (layout, offsets, counts) = if directory.value(tags::TILE_OFFSETS).is_some() {
            let width_of_tile = size_of(directory, tags::TILE_WIDTH)?;
            let height_of_tile = size_of(directory, tags::TILE_LENGTH)?;
            if width_of_tile == 0 || height_of_tile == 0 {
                return Err(Error::Invalid("a tile of no size".to_string()));
            }
            (
                Layout::Tiles { width: width_of_tile, height: height_of_tile },
                directory.offsets(tags::TILE_OFFSETS),
                directory.offsets(tags::TILE_BYTE_COUNTS),
            )
        } else {
            let rows = directory.number(tags::ROWS_PER_STRIP).unwrap_or(f64::from(height));
            let rows = if rows.is_finite() && rows >= 1.0 { (rows as u32).min(height) } else { height };
            (
                Layout::Strips { rows_per_strip: rows },
                directory.offsets(tags::STRIP_OFFSETS),
                directory.offsets(tags::STRIP_BYTE_COUNTS),
            )
        };
        if offsets.is_empty() {
            return Err(Error::MissingTag(tags::STRIP_OFFSETS));
        }

        let chunks = chunks_of(&layout, width, height, planar, &offsets, &counts, data_len)?;
        Ok(Image {
            width,
            height,
            bits_per_sample: bits,
            samples_per_pixel,
            compression,
            photometric,
            planar,
            layout,
            chunks,
        })
    }

    /// How many **pixels** the picture has.
    pub fn pixels(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    /// How many **samples** the picture has.
    pub fn samples(&self) -> u64 {
        self.pixels() * u64::from(self.samples_per_pixel)
    }
}

/// The number of a tag, as a whole number.
///
/// A number that is not a whole number, or a number that is not a
/// number, is not a size: the caller is told so.
fn number_of(directory: &Directory, tag: u16, default: f64) -> Result<f64, Error> {
    match directory.number(tag) {
        Some(number) if number.is_finite() && number >= 0.0 => Ok(number),
        Some(_) => Err(Error::Invalid(format!("the tag {tag} is not a number"))),
        None => Ok(default),
    }
}

/// The size a tag says, in pixels.
///
/// A tag that is not there is a tag the picture needs and does not
/// have, and a number that is not a whole number is not a size.
fn size_of(directory: &Directory, tag: u16) -> Result<u32, Error> {
    let Some(number) = directory.number(tag) else { return Err(Error::MissingTag(tag)) };
    if !number.is_finite() || number < 0.0 || number > f64::from(u32::MAX) {
        return Err(Error::Invalid(format!("the tag {tag} is not a size")));
    }
    Ok(number as u32)
}

/// The bits of each sample.
fn bits_of(directory: &Directory) -> Result<Vec<u16>, Error> {
    let numbers = directory.numbers(tags::BITS_PER_SAMPLE);
    if numbers.is_empty() {
        return Ok(vec![1]);
    }
    let mut bits = Vec::with_capacity(numbers.len());
    for number in numbers {
        if !number.is_finite() || number < 1.0 {
            return Err(Error::Invalid("the bits of a sample are not a number".to_string()));
        }
        bits.push(number as u16);
    }
    Ok(bits)
}

/// The pieces of a picture.
///
/// A picture whose pieces are not said is a picture whose pieces are
/// guessed: the length of a piece that the file does not size is the
/// room between it and the piece after it.
fn chunks_of(
    layout: &Layout,
    width: u32,
    height: u32,
    planar: u16,
    offsets: &[u64],
    counts: &[u64],
    data_len: u64,
) -> Result<Vec<Chunk>, Error> {
    let planes = if planar == 2 { 2u16 } else { 1 };
    let mut chunks = Vec::new();
    let mut index = 0usize;
    for plane in 0..planes {
        match layout {
            Layout::Strips { rows_per_strip } => {
                let rows = (*rows_per_strip).max(1);
                let strips = height.div_ceil(rows);
                for strip in 0..strips {
                    let y = strip * rows;
                    let rows_here = rows.min(height - y);
                    chunks.push(Chunk {
                        index,
                        x: 0,
                        y,
                        width,
                        height: rows_here,
                        plane,
                        offset: offset_at(offsets, index),
                        len: 0,
                    });
                    index += 1;
                }
            }
            Layout::Tiles { width: tile_width, height: tile_height } => {
                let across = width.div_ceil(*tile_width);
                let down = height.div_ceil(*tile_height);
                for tile_y in 0..down {
                    for tile_x in 0..across {
                        chunks.push(Chunk {
                            index,
                            x: tile_x * tile_width,
                            y: tile_y * tile_height,
                            width: *tile_width,
                            height: *tile_height,
                            plane,
                            offset: offset_at(offsets, index),
                            len: 0,
                        });
                        index += 1;
                    }
                }
            }
        }
    }
    if chunks.len() > MAX_TIFF_CHUNKS {
        return Err(Error::Limit("piece count"));
    }
    if offsets.len() < chunks.len() {
        return Err(Error::Invalid("the file names fewer pieces than the picture has".to_string()));
    }
    // The lengths of the pieces: what the file says, or the room
    // between one piece and the next.
    let mut sizes: Vec<(u64, u64)> = Vec::with_capacity(chunks.len());
    for (position, chunk) in chunks.iter().enumerate() {
        let said = counts.get(position).copied();
        let len = match said {
            Some(len) => len,
            None => {
                let mut next = data_len;
                for other in chunks.iter() {
                    if other.offset > chunk.offset && other.offset < next {
                        next = other.offset;
                    }
                }
                next.saturating_sub(chunk.offset)
            }
        };
        sizes.push((chunk.offset, len));
    }
    for (chunk, (offset, len)) in chunks.iter_mut().zip(sizes) {
        chunk.offset = offset;
        chunk.len = len;
    }
    Ok(chunks)
}

/// The offset of the piece of that number.
fn offset_at(offsets: &[u64], index: usize) -> u64 {
    offsets.get(index).copied().unwrap_or(0)
}
