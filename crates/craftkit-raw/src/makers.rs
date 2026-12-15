//! The **makers**: who wrote the file, and how the samples are packed
//! inside it.

use craftkit_tiff::Directory;

use crate::{Error, RawFormat};

/// The **names** of the containers this crate reads.
pub const FORMAT_NAMES: &[&str] = &["DNG", "PEF", "SRW", "NEF", "ARW", "MEF", "ERF", "MRW"];

/// The tag of the **compression** of a picture.
const COMPRESSION: u16 = 259;

/// The **make** a file names.
const MAKE: u16 = 271;

/// The **model** a file names.
const MODEL: u16 = 272;

/// The tag of the **DNG version**, which is what says a file is a DNG.
const DNG_VERSION: u16 = 50706;

/// The container a file is, told by what the first directory says.
///
/// A file that names a maker this crate does not read is the TIFF
/// layout and nothing more, and the tree says so rather than guessing.
pub fn maker_of(first: &Directory) -> RawFormat {
    if first.value(DNG_VERSION).is_some() {
        return RawFormat::Dng;
    }
    let make = first.text(MAKE).unwrap_or_default().to_ascii_uppercase();
    if make.starts_with("PENTAX") || make.starts_with("RICOH") {
        return RawFormat::Pef;
    }
    if make.starts_with("SAMSUNG") {
        return RawFormat::Srw;
    }
    if make.starts_with("NIKON") {
        return RawFormat::Nef;
    }
    if make.starts_with("SONY") {
        return RawFormat::Arw;
    }
    if make.starts_with("MAMIYA") {
        return RawFormat::Mef;
    }
    if make.contains("EPSON") {
        return RawFormat::Erf;
    }
    RawFormat::OtherTiff
}

/// The **model** a file names, when it names one.
pub fn model_of(directory: &Directory) -> Option<String> {
    directory.text(MODEL).map(|model| model.trim().to_string())
}

/// How the samples of a maker are **packed**.
///
/// Every maker packs its samples its own way, and the way is named by
/// the **compression** the file says. A coding this crate does not read
/// is refused by name.
pub fn packing_of(
    format: RawFormat,
    directory: &Directory,
    bits: u16,
    strip_bytes: u64,
    width: u32,
    height: u32,
) -> Result<crate::Packing, Error> {
    let compression = directory.number(COMPRESSION).unwrap_or(1.0);
    let compression = if compression.is_finite() && compression >= 0.0 { compression as u16 } else { 1 };
    match format {
        RawFormat::Dng => match compression {
            1 => Ok(crate::Packing::Msb { bits }),
            8 | 32946 => Ok(crate::Packing::Msb { bits }),
            other => Err(Error::Unsupported(format!("a DNG compressed {other}"))),
        },
        RawFormat::Pef => match compression {
            1 => {
                let wanted = u64::from(width) * u64::from(height) * 2;
                if bits == 16 && strip_bytes >= wanted {
                    Ok(crate::Packing::Words16 { little_endian: false })
                } else {
                    Ok(crate::Packing::Msb { bits })
                }
            }
            other => Err(Error::Unsupported(format!("a PEF compressed {other}"))),
        },
        RawFormat::Srw => match compression {
            32769 => Ok(crate::Packing::Words16 { little_endian: true }),
            32770 => Ok(crate::Packing::Msb { bits }),
            other => Err(Error::Unsupported(format!("an SRW compressed {other}"))),
        },
        RawFormat::Nef | RawFormat::Arw => match compression {
            1 => Ok(crate::Packing::Msb { bits }),
            other => Err(Error::Unsupported(format!("a raw file compressed {other}"))),
        },
        RawFormat::Mef => match compression {
            1 => Ok(crate::Packing::Msb { bits }),
            other => Err(Error::Unsupported(format!("a MEF compressed {other}"))),
        },
        RawFormat::Erf => match compression {
            32769 => Ok(crate::Packing::Blocks16),
            other => Err(Error::Unsupported(format!("an ERF compressed {other}"))),
        },
        RawFormat::Mrw | RawFormat::OtherTiff => {
            Err(Error::Unsupported("a raw file this crate does not read".to_string()))
        }
    }
}
