//! The **writing** of a layered image file.
//!
//! The writer writes a **flat** picture: the canvas, its channels, and no
//! layers. The section of the layers in the file it writes is empty, and
//! the file says so by its own shape.

use crate::{
    ColourMode, Document, Error, Version,
    read::{MAX_PSD_CHANNELS, MAX_PSD_DIMENSION, MAX_PSD_FILE_BYTES},
};

/// Write a layered image file.
///
/// The file holds the **flattened** picture of the document, and no
/// layers. The **image resources** of the document are counted but not
/// written, and the **colour mode data** is written only where the mode
/// needs none.
///
/// A document whose picture is missing, whose channels do not match its
/// colour mode, or whose picture is larger than this crate's bounds, is
/// **refused**: a file that is written is a file that can be read back.
pub fn write_psd(document: &Document) -> Result<Vec<u8>, Error> {
    let version = document.version;
    let colour_mode = document.colour_mode;
    let Some(composite) = document.composite.as_ref() else {
        return Err(Error::Unsupported("the document holds no picture to write".to_string()));
    };
    let width = composite.width;
    let height = composite.height;
    if width > MAX_PSD_DIMENSION || height > MAX_PSD_DIMENSION {
        return Err(Error::TooLarge { what: "pixels a side", limit: MAX_PSD_DIMENSION as u64 });
    }
    let depth = document.depth;
    if depth != 8 && depth != 16 {
        return Err(Error::Unsupported(format!("a depth of {depth} bits a sample")));
    }
    let bytes = depth as usize / 8;
    let samples = width as usize * height as usize * bytes;
    let channels = composite.channels.len();
    if channels == 0 || channels > MAX_PSD_CHANNELS as usize {
        return Err(Error::TooLarge { what: "channels", limit: MAX_PSD_CHANNELS as u64 });
    }
    let wanted = match colour_mode {
        ColourMode::Grey | ColourMode::Bitmap | ColourMode::Duotone | ColourMode::Indexed => 1,
        ColourMode::Rgb | ColourMode::Lab => 3,
        ColourMode::Cmyk => 4,
        ColourMode::Multichannel => channels,
        ColourMode::Unknown(code) => {
            return Err(Error::Unsupported(format!("the colour mode {code}")));
        }
    };
    if channels != wanted {
        return Err(Error::Malformed(format!(
            "the picture has {channels} channels and the mode {colour_mode:?} wants {wanted}"
        )));
    }
    for channel in &composite.channels {
        if channel.len() != samples {
            return Err(Error::Malformed(format!(
                "a channel holds {} samples and the picture wants {samples}",
                channel.len()
            )));
        }
    }

    let mut out: Vec<u8> = Vec::with_capacity(26 + channels * samples);
    // The **header**: the signature, the version, six empty bytes, the
    // channels, the size of the picture, the depth and the mode.
    out.extend_from_slice(b"8BPS");
    out.extend_from_slice(&version_code(version).to_le_bytes());
    out.extend_from_slice(&[0u8; 6]);
    out.extend_from_slice(&(channels as u16).to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&depth.to_le_bytes());
    out.extend_from_slice(&mode_code(colour_mode).to_le_bytes());
    // The **colour mode data**: the palette of an indexed picture and the
    // ink of a duotone. The writer writes neither, and it refuses the two
    // modes that need them.
    match colour_mode {
        ColourMode::Indexed | ColourMode::Duotone => {
            return Err(Error::Unsupported(format!(
                "the colour mode {colour_mode:?} needs colour mode data"
            )));
        }
        _ => out.extend_from_slice(&0u32.to_le_bytes()),
    }
    // The **image resources**: none are written.
    out.extend_from_slice(&0u32.to_le_bytes());
    // The **layer and mask information**: the layers of the document are
    // not written, and the section is empty.
    match version {
        Version::Psd => out.extend_from_slice(&0u32.to_le_bytes()),
        Version::Psb => out.extend_from_slice(&0u64.to_le_bytes()),
    }
    // The **picture**: the plain compression, and the channels one after
    // the other.
    out.extend_from_slice(&0u16.to_le_bytes());
    for channel in &composite.channels {
        // The **samples are the bytes of the file**, in the order of the
        // file: the sixteen bit samples of the format are big endian, and
        // this crate keeps them as they are.
        out.extend_from_slice(channel);
    }
    if out.len() as u64 > MAX_PSD_FILE_BYTES {
        return Err(Error::TooLarge { what: "bytes", limit: MAX_PSD_FILE_BYTES });
    }
    Ok(out)
}

/// The **number** a version is.
fn version_code(version: Version) -> u16 {
    match version {
        Version::Psd => 1,
        Version::Psb => 2,
    }
}

/// The **number** a colour mode is.
fn mode_code(mode: ColourMode) -> u16 {
    match mode {
        ColourMode::Bitmap => 0,
        ColourMode::Grey => 1,
        ColourMode::Indexed => 2,
        ColourMode::Rgb => 3,
        ColourMode::Cmyk => 4,
        ColourMode::Multichannel => 7,
        ColourMode::Duotone => 8,
        ColourMode::Lab => 9,
        ColourMode::Unknown(code) => code,
    }
}
