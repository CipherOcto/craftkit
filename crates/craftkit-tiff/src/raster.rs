//! The **raster**: the samples of a picture that has been read.
//!
//! A raster is a size and the samples: one a pixel for a grey picture,
//! three for a colour one and four for a picture with an alpha. The
//! samples are the picture's own — the file says what they mean, and
//! the tree does not change them.

use crate::image::Image;
use crate::tags;
use crate::{Error, MAX_TIFF_PIXELS};

/// The samples of a picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Raster {
    /// How wide it is, in pixels.
    pub width: u32,
    /// How tall it is, in pixels.
    pub height: u32,
    /// How many samples a pixel has: one, three or four.
    pub channels: u8,
    /// The samples, row by row, from the top.
    pub samples: Vec<u8>,
}

impl Raster {
    /// A raster of that size, with those samples.
    pub fn new(width: u32, height: u32, channels: u8, samples: Vec<u8>) -> Raster {
        Raster { width, height, channels, samples }
    }

    /// How many **pixels** the raster has.
    pub fn pixels(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    /// The sample of a channel at a place, if the place is there.
    pub fn sample(&self, x: u32, y: u32, channel: u8) -> Option<u8> {
        if x >= self.width || y >= self.height || channel >= self.channels {
            return None;
        }
        let at = (y as usize * self.width as usize + x as usize) * self.channels as usize + channel as usize;
        self.samples.get(at).copied()
    }
}

impl Image {
    /// The pixels of the picture, read from the bytes of the file.
    ///
    /// The tree reads two compressions: the data as it is, and the
    /// data **packed**. A picture in any other compression is refused
    /// by name, and so is a picture whose samples are not eight bits
    /// wide or whose planes are one after another.
    pub fn decode(&self, data: &[u8]) -> Result<Raster, Error> {
        if self.pixels() > MAX_TIFF_PIXELS {
            return Err(Error::Limit("pixel count"));
        }
        if self.bits_per_sample.iter().any(|bits| *bits != 8) {
            return Err(Error::Invalid("the tree reads eight bits a sample".to_string()));
        }
        if self.planar != 1 {
            return Err(Error::Invalid("the tree reads one plane".to_string()));
        }
        let channels = match self.samples_per_pixel {
            1 => 1u8,
            3 => 3u8,
            4 => 4u8,
            other => {
                return Err(Error::Invalid(format!(
                    "the tree reads one, three or four samples a pixel, and this has {other}"
                )));
            }
        };
        let compression = match self.compression {
            tags::compression::NONE => tags::compression::NONE,
            tags::compression::PACKBITS => tags::compression::PACKBITS,
            other => {
                return Err(Error::Invalid(format!(
                    "the tree reads no compression but the plain one and the packed one, and this is {other}"
                )));
            }
        };
        let count = self.width as usize * self.height as usize;
        let mut samples = vec![0u8; count * channels as usize];
        for chunk in &self.chunks {
            let len = usize::try_from(chunk.len).map_err(|_| Error::Limit("the length of a piece"))?;
            let start = usize::try_from(chunk.offset)
                .map_err(|_| Error::Invalid("an offset that is not a place in the file".to_string()))?;
            let end = start.checked_add(len).ok_or(Error::Truncated(chunk.offset))?;
            let Some(bytes) = data.get(start..end) else { return Err(Error::Truncated(chunk.offset)) };
            let wanted = chunk.width as usize * chunk.height as usize * channels as usize;
            let raw = match compression {
                tags::compression::PACKBITS => crate::packbits::decode(bytes, wanted)?,
                _ => bytes.to_vec(),
            };
            if raw.len() < wanted {
                return Err(Error::Invalid("a piece of the picture is short".to_string()));
            }
            for row in 0..chunk.height {
                let y = chunk.y + row;
                if y >= self.height {
                    break;
                }
                for column in 0..chunk.width {
                    let x = chunk.x + column;
                    if x >= self.width {
                        break;
                    }
                    let from = (row as usize * chunk.width as usize + column as usize) * channels as usize;
                    let to = (y as usize * self.width as usize + x as usize) * channels as usize;
                    if from + channels as usize > raw.len() || to + channels as usize > samples.len() {
                        return Err(Error::Invalid("a piece of the picture does not fit".to_string()));
                    }
                    samples[to..to + channels as usize].copy_from_slice(&raw[from..from + channels as usize]);
                }
            }
        }
        Ok(Raster::new(self.width, self.height, channels, samples))
    }
}
