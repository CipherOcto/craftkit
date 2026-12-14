//! The **writer**: a picture written out as a WebP file.
//!
//! The file is written in the order a reader wants it: the header, and
//! then the chunks. The codec's bytes are **carried** — this crate
//! does not compress and does not decode.

use crate::{ALPH, ANIM, ANMF, Error, MAX_WEBP_CANVAS, MAX_WEBP_DIMENSION, MAX_WEBP_FILE_BYTES, VP8, VP8X};

/// The **extras** of a picture: the alpha plane and the metadata.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extras {
    /// The **alpha plane**: one byte a pixel, row by row, and as many
    /// bytes as the picture has pixels.
    pub alpha: Option<Vec<u8>>,
    /// The colour profile of the picture.
    pub icc: Option<Vec<u8>>,
    /// The Exif metadata of the picture.
    pub exif: Option<Vec<u8>>,
    /// The XMP metadata of the picture.
    pub xmp: Option<Vec<u8>>,
}

impl Extras {
    /// Whether there is anything to write beside the frame.
    fn any(&self) -> bool {
        self.alpha.is_some() || self.icc.is_some() || self.exif.is_some() || self.xmp.is_some()
    }
}

/// One **frame** of an animation, and the bytes of its picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnimFrame {
    /// Where it starts, across, in pixels: an even number.
    pub x: u32,
    /// Where it starts, down, in pixels: an even number.
    pub y: u32,
    /// How wide it is, in pixels.
    pub width: u32,
    /// How tall it is, in pixels.
    pub height: u32,
    /// How long it is shown, in milliseconds.
    pub duration_ms: u32,
    /// Whether it is blended over the frame before it.
    pub blend: bool,
    /// Whether the canvas is cleared to the background before it is
    /// shown.
    pub dispose_to_background: bool,
    /// The bytes of the encoded frame.
    pub frame: Vec<u8>,
    /// The **alpha plane** of the frame: one byte a pixel, row by row.
    pub alpha: Option<Vec<u8>>,
}

/// How an **animation** is written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnimOptions {
    /// How the animation goes round: zero is for ever.
    pub loop_count: u16,
    /// The colour of the canvas behind the frames: blue, green, red
    /// and alpha, as the format writes it.
    pub background: [u8; 4],
    /// The colour profile of the picture.
    pub icc: Option<Vec<u8>>,
    /// The Exif metadata of the picture.
    pub exif: Option<Vec<u8>>,
    /// The XMP metadata of the picture.
    pub xmp: Option<Vec<u8>>,
}

/// Write a **picture** as a WebP file.
///
/// The **frame** is the bytes of an encoded lossy frame: this crate
/// carries them and does not make them.
pub fn still(width: u32, height: u32, frame: &[u8], extras: &Extras) -> Result<Vec<u8>, Error> {
    check_canvas(width, height)?;
    if width > MAX_WEBP_DIMENSION || height > MAX_WEBP_DIMENSION {
        return Err(Error::Invalid("a lossy picture is 1 to 16383 pixels a side".to_string()));
    }
    if let Some(alpha) = &extras.alpha {
        let wanted = usize::try_from(width).unwrap_or(0).saturating_mul(usize::try_from(height).unwrap_or(0));
        if alpha.len() != wanted {
            return Err(Error::Invalid("the alpha plane does not match the picture size".to_string()));
        }
    }
    let mut body: Vec<u8> = Vec::with_capacity(frame.len() + 64);
    body.extend_from_slice(b"WEBP");
    if extras.any() {
        let mut flags = 0u8;
        if extras.alpha.is_some() {
            flags |= 0x10;
        }
        if extras.icc.is_some() {
            flags |= 0x20;
        }
        if extras.exif.is_some() {
            flags |= 0x08;
        }
        if extras.xmp.is_some() {
            flags |= 0x04;
        }
        let mut extended = Vec::with_capacity(10);
        extended.push(flags);
        extended.extend_from_slice(&[0, 0, 0]);
        extended.extend_from_slice(&u24_of(width - 1));
        extended.extend_from_slice(&u24_of(height - 1));
        chunk(&mut body, VP8X, &extended);
    }
    if let Some(icc) = &extras.icc {
        chunk(&mut body, b"ICCP", icc);
    }
    if let Some(alpha) = &extras.alpha {
        let mut plane = Vec::with_capacity(alpha.len() + 1);
        plane.push(0);
        plane.extend_from_slice(alpha);
        chunk(&mut body, ALPH, &plane);
    }
    chunk(&mut body, VP8, frame);
    if let Some(exif) = &extras.exif {
        chunk(&mut body, b"EXIF", exif);
    }
    if let Some(xmp) = &extras.xmp {
        chunk(&mut body, b"XMP ", xmp);
    }
    Ok(container(body))
}

/// Write an **animation** as a WebP file.
///
/// The frames are the bytes of encoded frames: this crate carries them
/// and does not make them.
pub fn animation(
    width: u32,
    height: u32,
    frames: &[AnimFrame],
    options: &AnimOptions,
) -> Result<Vec<u8>, Error> {
    check_canvas(width, height)?;
    if frames.is_empty() {
        return Err(Error::Invalid("an animation needs a frame".to_string()));
    }
    let mut body: Vec<u8> = Vec::with_capacity(1024);
    body.extend_from_slice(b"WEBP");
    let mut flags = 0x02u8;
    if frames.iter().any(|frame| frame.alpha.is_some()) {
        flags |= 0x10;
    }
    if options.icc.is_some() {
        flags |= 0x20;
    }
    if options.exif.is_some() {
        flags |= 0x08;
    }
    if options.xmp.is_some() {
        flags |= 0x04;
    }
    let mut extended = Vec::with_capacity(10);
    extended.push(flags);
    extended.extend_from_slice(&[0, 0, 0]);
    extended.extend_from_slice(&u24_of(width - 1));
    extended.extend_from_slice(&u24_of(height - 1));
    chunk(&mut body, VP8X, &extended);
    if let Some(icc) = &options.icc {
        chunk(&mut body, b"ICCP", icc);
    }
    let mut parameters = Vec::with_capacity(6);
    parameters.extend_from_slice(&options.background);
    parameters.extend_from_slice(&options.loop_count.to_le_bytes());
    chunk(&mut body, ANIM, &parameters);
    for frame in frames {
        if frame.width == 0 || frame.height == 0 {
            return Err(Error::Invalid("a frame is empty".to_string()));
        }
        if frame.x % 2 != 0 || frame.y % 2 != 0 {
            return Err(Error::Invalid("a frame is not at an even position".to_string()));
        }
        if frame.x + frame.width > width || frame.y + frame.height > height {
            return Err(Error::Invalid("a frame reaches past the canvas".to_string()));
        }
        if frame.duration_ms >= 1 << 24 {
            return Err(Error::Invalid("a frame duration is 2^24 ms or more".to_string()));
        }
        if let Some(alpha) = &frame.alpha {
            let wanted = usize::try_from(frame.width)
                .unwrap_or(0)
                .saturating_mul(usize::try_from(frame.height).unwrap_or(0));
            if alpha.len() != wanted {
                return Err(Error::Invalid("an alpha plane does not match its frame".to_string()));
            }
        }
        let mut header = Vec::with_capacity(16);
        header.extend_from_slice(&u24_of(frame.x / 2));
        header.extend_from_slice(&u24_of(frame.y / 2));
        header.extend_from_slice(&u24_of(frame.width - 1));
        header.extend_from_slice(&u24_of(frame.height - 1));
        header.extend_from_slice(&u24_of(frame.duration_ms));
        let mut frame_flags = 0u8;
        if !frame.blend {
            frame_flags |= 0x02;
        }
        if frame.dispose_to_background {
            frame_flags |= 0x01;
        }
        header.push(frame_flags);
        let mut payload = header;
        if let Some(alpha) = &frame.alpha {
            let mut plane = Vec::with_capacity(alpha.len() + 1);
            plane.push(0);
            plane.extend_from_slice(alpha);
            chunk(&mut payload, ALPH, &plane);
        }
        chunk(&mut payload, VP8, &frame.frame);
        chunk(&mut body, ANMF, &payload);
    }
    if let Some(exif) = &options.exif {
        chunk(&mut body, b"EXIF", exif);
    }
    if let Some(xmp) = &options.xmp {
        chunk(&mut body, b"XMP ", xmp);
    }
    Ok(container(body))
}

/// The canvas of a picture.
///
/// A canvas is a number of pixels on a side, and a canvas of nothing
/// is not a canvas.
fn check_canvas(width: u32, height: u32) -> Result<(), Error> {
    if width == 0 || height == 0 {
        return Err(Error::Invalid("the canvas is 1 to 2^24 pixels a side".to_string()));
    }
    if width > MAX_WEBP_CANVAS || height > MAX_WEBP_CANVAS {
        return Err(Error::Invalid("the canvas is 1 to 2^24 pixels a side".to_string()));
    }
    Ok(())
}

/// One **chunk**: a name of four letters and a payload.
fn chunk(out: &mut Vec<u8>, name: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(name);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        // The payload of an odd length is followed by a byte that says
        // nothing, so that the next chunk begins on an even byte.
        out.push(0);
    }
}

/// The **container**: the header, and the body it holds.
fn container(body: Vec<u8>) -> Vec<u8> {
    let size = body.len() as u64;
    let mut out: Vec<u8> = Vec::with_capacity(body.len() + 12);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(size.min(MAX_WEBP_FILE_BYTES) as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

/// Three bytes, as a number.
fn u24_of(value: u32) -> [u8; 3] {
    [value as u8, (value >> 8) as u8, (value >> 16) as u8]
}
