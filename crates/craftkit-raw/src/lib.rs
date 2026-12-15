//! `craftkit-raw` — the **camera raw** containers, read into one neutral
//! raw image.
//!
//! # What this is
//!
//! A camera writes a file that holds the **mosaic** its sensor saw: not
//! three colours a pixel, but one colour of a **pattern** — a Bayer
//! mosaic, or an X-Trans one — and the levels that say what black and
//! white are. A raw file is that mosaic, and the tags that say how to
//! read it.
//!
//! This crate reads the containers of that kind into **one** model:
//!
//! - the **mosaic**: the samples, and the **pattern** of the colours
//!   they are in;
//! - the **levels**: the black, the white, and where the valid part of
//!   the frame is;
//! - the **shape**: the crop, and the orientation the file says the
//!   picture is in;
//! - the **camera**: the make and the model, when the file names them.
//!
//! The samples come out **as the file stores them**. Black is not
//! subtracted, nothing is scaled, nothing is cropped and nothing is
//! demosaiced: a develop pipeline reads the fields of this model and
//! does the work.
//!
//! # What is read
//!
//! - The **containers** that hold their samples in the open: the
//!   **Adobe DNG**, the **Pentax PEF**, the **Samsung SRW**, the
//!   **Nikon NEF**, the **Sony ARW**, the **Mamiya MEF**, the **Epson
//!   ERF**, and the **Minolta MRW** — the one of them that is not a TIFF
//!   at all.
//! - The **compressions** that hold their samples in the open: the
//!   plain one at any depth, the **packed** ones (a row of twelve-bit
//!   samples in three bytes, a row of samples inside words, a block of
//!   ten twelve-bit samples in fifteen bytes), and the **deflate** of a
//!   DNG.
//! - The **tags**: the **CFA pattern**, the **black level**, the **white
//!   level**, the **active area**, the **default crop**, the
//!   **orientation**, and the make and the model.
//!
//! # What the port found
//!
//! - **The layout is the same in almost all of them.** A raw container
//!   is a TIFF file whose directories hold a preview, and one of them
//!   holds the mosaic: the **CFA** one, or the **LinearRaw** one. The
//!   makers differ in where they put that directory, and in the packing
//!   of the samples inside it — and in nothing else that matters here.
//! - **The one that is not a TIFF is the small one.** The **MRW** is a
//!   list of blocks, and the block that says the size of the sensor is
//!   twenty-four bytes of big-endian numbers.
//! - **The upstream's crate reads a great deal more.** It decodes the
//!   **lossless JPEG** of a Kodak and of a Hasselblad, the **Huffman
//!   codings** of a Nikon, a Pentax and a Panasonic, the **compressed
//!   RAW** of a Sony and a Canon, and the **JPEG XL** of a DNG. This
//!   crate is the containers that hold their samples in the open, and
//!   it **refuses** the others by name.
//!
//! # What is not here
//!
//! - **The codecs that hide the samples.** A file that keeps its mosaic
//!   in a compressed coding is refused by name, and the name says which
//!   coding it was.
//! - **The colour matrices and the white balance** of the maker notes
//!   are not read: the tree reads the levels and the pattern, and the
//!   rest of the colour of a picture is the develop pipeline's work.
//! - **The previews** are not read.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod makers;
mod mrw;
mod tiffraw;
mod unpack;

pub use makers::{FORMAT_NAMES, maker_of};
pub use mrw::{MAX_MRW_BLOCKS, read_mrw};
pub use tiffraw::{Packing, read_tiff_raw};
pub use unpack::{MAX_RAW_SAMPLES, unpack_blocks16, unpack_msb, unpack_words16};

use std::fmt;

/// The most **bytes** one raw file may hold.
pub const MAX_RAW_FILE_BYTES: u64 = 512 * 1024 * 1024;

/// The most **pixels** wide or tall a mosaic may be.
pub const MAX_RAW_DIMENSION: u32 = 65_536;

/// The **container** a raw file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawFormat {
    /// The **Adobe DNG**.
    Dng,
    /// The **Pentax PEF** (and the Ricoh that writes it).
    Pef,
    /// The **Samsung SRW**.
    Srw,
    /// The **Nikon NEF** and **NRW**.
    Nef,
    /// The **Sony ARW**, **SR2** and **SRF**.
    Arw,
    /// The **Mamiya MEF**.
    Mef,
    /// The **Epson ERF**.
    Erf,
    /// The **Minolta** and **Konica Minolta MRW**.
    Mrw,
    /// A raw file in the TIFF layout that this crate does not name.
    OtherTiff,
}

impl RawFormat {
    /// The **name** of the container.
    pub fn name(self) -> &'static str {
        match self {
            RawFormat::Dng => "DNG",
            RawFormat::Pef => "PEF",
            RawFormat::Srw => "SRW",
            RawFormat::Nef => "NEF",
            RawFormat::Arw => "ARW",
            RawFormat::Mef => "MEF",
            RawFormat::Erf => "ERF",
            RawFormat::Mrw => "MRW",
            RawFormat::OtherTiff => "TIFF",
        }
    }
}

/// The **colour** of a place in the mosaic.
///
/// The numbers are the ones the file writes: zero is red, one is green
/// and two is blue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cfa {
    /// How wide the pattern is.
    pub width: u16,
    /// How tall the pattern is.
    pub height: u16,
    /// The colours of the pattern, row by row.
    pub pattern: Vec<u8>,
}

impl Cfa {
    /// The **colour** at a place in the mosaic.
    pub fn colour_at(&self, x: u32, y: u32) -> u8 {
        if self.pattern.is_empty() {
            return 0;
        }
        let width = self.width.max(1) as usize;
        let height = self.height.max(1) as usize;
        let index = (y as usize % height) * width + (x as usize % width);
        self.pattern.get(index).copied().unwrap_or(0)
    }

    /// Whether the pattern is a **Bayer** one — two by two.
    pub fn is_bayer(&self) -> bool {
        self.width == 2 && self.height == 2
    }
}

/// The **box** of a part of the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    /// The left of the box.
    pub x: u32,
    /// The top of the box.
    pub y: u32,
    /// How wide the box is.
    pub width: u32,
    /// How tall the box is.
    pub height: u32,
}

/// How the picture is **turned**.
///
/// The numbers are the ones the file writes, and they are the numbers of
/// the Exif orientation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    /// The picture is as it was taken.
    Normal,
    /// The picture is turned over left to right.
    FlipH,
    /// The picture is turned a half turn.
    Rotate180,
    /// The picture is turned over top to bottom.
    FlipV,
    /// The picture is turned over on its diagonal.
    Transpose,
    /// The picture is turned a quarter turn.
    Rotate90,
    /// The picture is turned over on the other diagonal.
    Transverse,
    /// The picture is turned three quarters of a turn.
    Rotate270,
}

impl Orientation {
    /// The orientation a number says.
    ///
    /// A number the format does not have is the picture as it was
    /// taken: an unknown orientation is not a guess.
    pub fn of(code: u16) -> Orientation {
        match code {
            2 => Orientation::FlipH,
            3 => Orientation::Rotate180,
            4 => Orientation::FlipV,
            5 => Orientation::Transpose,
            6 => Orientation::Rotate90,
            7 => Orientation::Transverse,
            8 => Orientation::Rotate270,
            _ => Orientation::Normal,
        }
    }

    /// The **number** the format writes.
    pub fn code(self) -> u16 {
        match self {
            Orientation::Normal => 1,
            Orientation::FlipH => 2,
            Orientation::Rotate180 => 3,
            Orientation::FlipV => 4,
            Orientation::Transpose => 5,
            Orientation::Rotate90 => 6,
            Orientation::Transverse => 7,
            Orientation::Rotate270 => 8,
        }
    }
}

/// The **camera** a file names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Camera {
    /// The make, as the file writes it.
    pub make: Option<String>,
    /// The model, as the file writes it.
    pub model: Option<String>,
}

/// One **raw file**: the mosaic, and what the file says of it.
#[derive(Clone, Debug, PartialEq)]
pub struct RawImage {
    /// The container the file is.
    pub format: RawFormat,
    /// How wide the whole frame is, masked borders and all.
    pub width: u32,
    /// How tall the whole frame is.
    pub height: u32,
    /// How many bits a sample holds.
    pub bits: u16,
    /// The samples of the mosaic, row by row.
    pub samples: Vec<u16>,
    /// The pattern of the colours of the mosaic.
    pub cfa: Option<Cfa>,
    /// The black level, when the file says it.
    pub black: Option<u32>,
    /// The white level, when the file says it.
    pub white: Option<u32>,
    /// The valid part of the frame, when the file says it.
    pub active_area: Option<Rect>,
    /// The crop the file says is the picture.
    pub crop: Option<Rect>,
    /// The orientation the picture is in.
    pub orientation: Orientation,
    /// The camera the file names.
    pub camera: Camera,
}

impl RawImage {
    /// The **sample** at a place in the mosaic.
    pub fn sample(&self, x: u32, y: u32) -> Option<u16> {
        let width = self.width as usize;
        if x >= self.width || y >= self.height {
            return None;
        }
        self.samples.get(y as usize * width + x as usize).copied()
    }
}

/// Why a file could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The bytes are not a raw file.
    NotRaw,
    /// The file ends before the thing that is wanted.
    Truncated,
    /// The file is not the file it says it is.
    Malformed(String),
    /// The file is a raw file of a kind this crate does not read.
    Unsupported(String),
    /// A bound of this crate was reached.
    TooLarge {
        /// What was too large.
        what: &'static str,
        /// The bound that was reached.
        limit: u64,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotRaw => write!(f, "these bytes are not a raw file"),
            Error::Truncated => write!(f, "the file ends before the thing that is wanted"),
            Error::Malformed(message) => write!(f, "the file is malformed: {message}"),
            Error::Unsupported(message) => write!(f, "this crate does not read that: {message}"),
            Error::TooLarge { what, limit } => {
                write!(f, "the file holds more than {limit} {what}")
            }
        }
    }
}

impl std::error::Error for Error {}

/// Read a raw file.
///
/// The container is recognised by what the file says about itself, and
/// the mosaic and the levels are read from it. A file whose samples are
/// in a coding this crate does not read is **refused by name**.
pub fn read_raw(bytes: &[u8]) -> Result<RawImage, Error> {
    if bytes.len() as u64 > MAX_RAW_FILE_BYTES {
        return Err(Error::TooLarge { what: "bytes", limit: MAX_RAW_FILE_BYTES });
    }
    if bytes.len() >= 4 && &bytes[0..4] == b"\0MRM" {
        return mrw::read_mrw(bytes);
    }
    tiffraw::read_tiff_raw(bytes)
}
