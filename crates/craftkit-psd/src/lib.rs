//! `craftkit-psd` — the **layered image format**, read and written.
//!
//! # What this is
//!
//! A layered image file is a **stack of layers** and a **flattened
//! picture** of the same drawing: the layers are what the user put
//! together, and the flattened picture is what a program that does not
//! know about layers sees. The format is the one Photoshop writes —
//! **PSD**, and the large form of it, **PSB**.
//!
//! This crate reads that stack and writes it back:
//!
//! - the **header**: the signature, the version, the number of
//!   channels, the size of the picture, the depth of a sample and the
//!   colour mode;
//! - the **colour mode data**: the palette of an indexed picture and
//!   the ink of a duotone;
//! - the **image resources**: the blocks a program leaves behind — a
//!   thumbnail, a grid, a slice — and they are **counted**;
//! - the **layers**: their bounds, their name, their opacity, their
//!   blend mode, and the pixels of each of their channels;
//! - the **flattened picture**: the channels of the whole canvas.
//!
//! # What is read
//!
//! - **The depths**: eight bits a sample and sixteen.
//! - **The compressions**: the plain one, the **packed** one (the rows
//!   of a channel are packed, each on its own), and the **zip** one
//!   (the whole picture is a zip stream).
//! - **The colour modes**: grey, **RGB**, **CMYK**, and the modes that
//!   are a set of channels and nothing more — the multi-channel one,
//!   the duotone and the Lab one — as the channels they are.
//!
//! # What the port found
//!
//! - **The large form differs in two numbers.** A **PSB** file has the
//!   same shape as a PSD file, and the lengths of two of its sections —
//!   the layer information and the mask information — are sixty-four
//!   bits wide instead of thirty-two. Everything else is the same.
//! - **A layer's pixels are in the layer's own box.** A layer is not
//!   the size of the picture: it is the box it says it is, and the
//!   pixels of a channel are the pixels of that box. This crate keeps
//!   the box with the pixels.
//! - **The upstream's crate holds more than this format.** It reads
//!   and writes the **brush**, the **colour table**, the **palette**
//!   and the **shape** files as well, and it holds the **engine data**
//!   and the **descriptors** of a file. This crate is the layered
//!   image file and nothing else.
//!
//! # What is not here
//!
//! - **The writer writes a flat picture.** A file it writes has the
//!   picture and no layers, and it says so in its own header: the
//!   section of the layers is empty.
//! - **The image resources are not written**, and the text of a layer
//!   is the name of it and nothing else.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod read;
mod write;

pub use read::{
    MAX_PSD_CHANNELS, MAX_PSD_DIMENSION, MAX_PSD_FILE_BYTES, MAX_PSD_LAYERS, MAX_PSD_RESOURCES,
    read as read_psd,
};
pub use write::write_psd;

use std::fmt;

/// The **version** of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    /// The **PSD** file: the lengths of two sections are thirty-two
    /// bits wide.
    Psd,
    /// The **PSB** file: the large form.
    Psb,
}

impl Version {
    /// The version a number says.
    pub fn of(code: u16) -> Option<Version> {
        match code {
            1 => Some(Version::Psd),
            2 => Some(Version::Psb),
            _ => None,
        }
    }

    /// Whether the file is the **large** one.
    pub fn is_psb(self) -> bool {
        matches!(self, Version::Psb)
    }
}

/// The **colour mode** of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourMode {
    /// One bit a sample: black and white.
    Bitmap,
    /// One channel of grey.
    Grey,
    /// A palette of colours and an index into it.
    Indexed,
    /// Three channels: red, green and blue.
    Rgb,
    /// Four channels: cyan, magenta, yellow and black.
    Cmyk,
    /// A set of channels and nothing more.
    Multichannel,
    /// One channel of grey and an ink.
    Duotone,
    /// Three channels of a colour space of its own.
    Lab,
    /// A mode this crate does not know.
    Unknown(u16),
}

impl ColourMode {
    /// The mode a number says.
    pub fn of(code: u16) -> ColourMode {
        match code {
            0 => ColourMode::Bitmap,
            1 => ColourMode::Grey,
            2 => ColourMode::Indexed,
            3 => ColourMode::Rgb,
            4 => ColourMode::Cmyk,
            7 => ColourMode::Multichannel,
            8 => ColourMode::Duotone,
            9 => ColourMode::Lab,
            other => ColourMode::Unknown(other),
        }
    }
}

/// How the pixels of a channel are **compressed**.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compression {
    /// The samples are as they are.
    Raw,
    /// Each row is packed on its own.
    Rle,
    /// The whole picture is a zip stream.
    Zip,
    /// The whole picture is a zip stream of differences.
    ZipPrediction,
    /// A compression this crate does not know.
    Unknown(u16),
}

impl Compression {
    /// The compression a number says.
    pub fn of(code: u16) -> Compression {
        match code {
            0 => Compression::Raw,
            1 => Compression::Rle,
            2 => Compression::Zip,
            3 => Compression::ZipPrediction,
            other => Compression::Unknown(other),
        }
    }
}

/// How a layer is **mixed** with the layers under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blend {
    /// The layer is put over.
    Normal,
    /// The dark parts win.
    Multiply,
    /// The light parts win.
    Screen,
    /// The middle wins.
    Overlay,
    /// The difference of the two.
    Difference,
    /// The mix of the two.
    Hue,
    /// The saturation of the two.
    Saturation,
    /// The colour of the two.
    Colour,
    /// The lightness of the two.
    Luminosity,
    /// A blend this crate does not know, named as the file names it.
    Unknown(String),
}

impl Blend {
    /// The blend a name says.
    pub fn of(name: &str) -> Blend {
        match name {
            "norm" => Blend::Normal,
            "mul " => Blend::Multiply,
            "scrn" => Blend::Screen,
            "over" => Blend::Overlay,
            "diff" => Blend::Difference,
            "hue " => Blend::Hue,
            "sat " => Blend::Saturation,
            "colr" => Blend::Colour,
            "lum " => Blend::Luminosity,
            other => Blend::Unknown(other.trim().to_string()),
        }
    }
}

/// The **box** of a layer: where it is in the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    /// The top of the box.
    pub top: i32,
    /// The left of the box.
    pub left: i32,
    /// The bottom of the box.
    pub bottom: i32,
    /// The right of the box.
    pub right: i32,
}

impl Rect {
    /// How wide the box is.
    pub fn width(&self) -> u32 {
        (self.right - self.left).max(0) as u32
    }

    /// How tall the box is.
    pub fn height(&self) -> u32 {
        (self.bottom - self.top).max(0) as u32
    }
}

/// One **channel** of a layer: its kind and its pixels.
///
/// The samples are the bytes of the file: one byte a sample for a
/// depth of eight, and two for a depth of sixteen, and they are in the
/// order of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    /// The kind of the channel: the red one, the green one, the alpha
    /// one, and so on. A negative number is a **mask**.
    pub id: i16,
    /// The samples of the channel.
    pub samples: Vec<u8>,
}

/// One **layer** of the stack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    /// The name of the layer.
    pub name: String,
    /// The box of the layer in the picture.
    pub bounds: Rect,
    /// How **opaque** the layer is, from nothing to all of it.
    pub opacity: u8,
    /// How the layer is mixed with the layers under it.
    pub blend: Blend,
    /// Whether the layer is **shown**.
    pub visible: bool,
    /// Whether the layer **clips** the one under it.
    pub clipping: bool,
    /// The channels of the layer.
    pub channels: Vec<Channel>,
}

impl Layer {
    /// The **channel** of a kind, when the layer has one.
    pub fn channel(&self, id: i16) -> Option<&Channel> {
        self.channels.iter().find(|channel| channel.id == id)
    }
}

/// The **flattened** picture of a file: the channels of the whole
/// canvas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// How wide the picture is.
    pub width: u32,
    /// How tall the picture is.
    pub height: u32,
    /// The channels of the picture, one list of samples each.
    pub channels: Vec<Vec<u8>>,
}

/// One **file**: the picture, its layers and what else it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    /// The version of the file.
    pub version: Version,
    /// How wide the picture is.
    pub width: u32,
    /// How tall the picture is.
    pub height: u32,
    /// How many bits a sample holds.
    pub depth: u16,
    /// The colour mode of the picture.
    pub colour_mode: ColourMode,
    /// The layers of the stack, from the top down.
    pub layers: Vec<Layer>,
    /// The flattened picture, when the file holds one.
    pub composite: Option<Image>,
    /// How many **image resources** the file holds.
    pub resources: usize,
}

impl Document {
    /// How many **channels** the picture has.
    pub fn channels(&self) -> u16 {
        match self.colour_mode {
            ColourMode::Grey | ColourMode::Bitmap | ColourMode::Duotone => 1,
            ColourMode::Rgb | ColourMode::Lab => 3,
            ColourMode::Cmyk => 4,
            ColourMode::Indexed => 1,
            _ => 1,
        }
    }
}

/// Why a file could not be read, or not written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The bytes are not a file of this format.
    NotPsd,
    /// The file ends before the thing that is wanted.
    Truncated,
    /// The file is not the file it says it is.
    Malformed(String),
    /// A bound of this crate was reached.
    TooLarge {
        /// What was too large.
        what: &'static str,
        /// The bound that was reached.
        limit: u64,
    },
    /// The file says something this crate does not read.
    Unsupported(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotPsd => write!(f, "these bytes are not a layered image file"),
            Error::Truncated => write!(f, "the file ends before the thing that is wanted"),
            Error::Malformed(message) => write!(f, "the file is malformed: {message}"),
            Error::TooLarge { what, limit } => {
                write!(f, "the file holds more than {limit} {what}")
            }
            Error::Unsupported(message) => write!(f, "this crate does not read that: {message}"),
        }
    }
}

impl std::error::Error for Error {}
