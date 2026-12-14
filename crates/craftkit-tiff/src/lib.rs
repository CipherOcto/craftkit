//! `craftkit-tiff` — the **TIFF** container, read and written.
//!
//! # What is ported
//!
//! A TIFF file is a **container**: a header that says which way round
//! the numbers are and where the first **directory** is, and a chain of
//! directories — the IFDs — each of which is a table of **entries**. An
//! entry is a **tag**, a **type** and a **value**.
//!
//! - the **container** — the header, the chain of directories, and the
//!   directories under a directory: the **sub-directories**, the **Exif**
//!   pointer and the **GPS** pointer;
//! - the **tags** — the field types, the values they hold, and the tags
//!   the tree names;
//! - the **image** — the layout of a picture: **strips** or **tiles**,
//!   and the pieces it is made of;
//! - the **pixels** — read out of the file's bytes, and a **raster** of
//!   samples that is the picture;
//! - the **writer** — a picture written out as a TIFF file.
//!
//! # The two kinds of TIFF
//!
//! The **classic** file holds its offsets in four bytes and its counts
//! in four, and the **BigTIFF** holds them in eight. Both are read and
//! both are written, and the header says which: the magic number is 42
//! for the classic file and 43 for the Big one.
//!
//! # What the port found
//!
//! - **A TIFF file is a directory tree, and the tree is the point.**
//!   The upstream's reader walks the chain of directories, follows the
//!   **Exif** and **GPS** pointers into the directories they name, and
//!   keeps the **sub-directories** of a directory beside it. So does
//!   this one.
//! - **The upstream's reader does not decode anything.** It reads the
//!   offsets and the byte counts and hands back the pieces; the
//!   decoding is a **separate** path, and the only one it has is for
//!   **YCbCr** pictures. This tree's reader reads the pixels as well:
//!   a picture that is read is a picture, and not a list of pieces.
//! - **The upstream keeps the value of an entry in the type of the
//!   entry** — a rational is a pair of numbers and a text is a text —
//!   and so does this one, because a tag's value has a type and a
//!   number that is not a number of any other type.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod directory;
mod image;
mod packbits;
mod raster;
mod reader;
mod values;
mod writer;

pub mod tags;

pub use directory::{Directory, Entry};
pub use image::{Chunk, Image, Layout, Photometric};
pub use raster::Raster;
pub use reader::Tiff;
pub use values::{FieldType, Value};
pub use writer::{WriteOptions, write};

use std::fmt;

/// The **byte order** of a file.
///
/// The numbers of a TIFF are written in the order the file says: the
/// two bytes at the front are `II` for the little-endian file and `MM`
/// for the big one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteOrder {
    /// The little-endian file: `II`.
    Little,
    /// The big-endian file: `MM`.
    Big,
}

impl ByteOrder {
    /// The order of that file, if the bytes say one.
    pub fn of(bytes: &[u8]) -> Option<ByteOrder> {
        match bytes.get(..2) {
            Some([0x49, 0x49]) => Some(ByteOrder::Little),
            Some([0x4d, 0x4d]) => Some(ByteOrder::Big),
            _ => None,
        }
    }

    /// Two bytes, as a number.
    pub fn u16(self, bytes: [u8; 2]) -> u16 {
        match self {
            ByteOrder::Little => u16::from_le_bytes(bytes),
            ByteOrder::Big => u16::from_be_bytes(bytes),
        }
    }

    /// Four bytes, as a number.
    pub fn u32(self, bytes: [u8; 4]) -> u32 {
        match self {
            ByteOrder::Little => u32::from_le_bytes(bytes),
            ByteOrder::Big => u32::from_be_bytes(bytes),
        }
    }

    /// Eight bytes, as a number.
    pub fn u64(self, bytes: [u8; 8]) -> u64 {
        match self {
            ByteOrder::Little => u64::from_le_bytes(bytes),
            ByteOrder::Big => u64::from_be_bytes(bytes),
        }
    }

    /// A number, as two bytes.
    pub fn put_u16(self, out: &mut Vec<u8>, value: u16) {
        match self {
            ByteOrder::Little => out.extend_from_slice(&value.to_le_bytes()),
            ByteOrder::Big => out.extend_from_slice(&value.to_be_bytes()),
        }
    }

    /// A number, as four bytes.
    pub fn put_u32(self, out: &mut Vec<u8>, value: u32) {
        match self {
            ByteOrder::Little => out.extend_from_slice(&value.to_le_bytes()),
            ByteOrder::Big => out.extend_from_slice(&value.to_be_bytes()),
        }
    }

    /// A number, as eight bytes.
    pub fn put_u64(self, out: &mut Vec<u8>, value: u64) {
        match self {
            ByteOrder::Little => out.extend_from_slice(&value.to_le_bytes()),
            ByteOrder::Big => out.extend_from_slice(&value.to_be_bytes()),
        }
    }
}

/// The most **directories** one file may hold.
///
/// A file that names more than this is a file that is trying to make
/// the reader work, and the number is this library's own.
pub const MAX_TIFF_DIRECTORIES: usize = 1024;

/// The most **depths** the directories of a file may nest to.
///
/// A directory that points at a directory that points at the first is a
/// loop, and the loop is caught by the depth as well as by the count.
pub const MAX_TIFF_DEPTH: usize = 10;

/// The most **entries** one directory may hold.
///
/// The number is this library's own, and a directory that holds more
/// is cut at this bound: the entries that are read are the entries
/// there are.
pub const MAX_TIFF_ENTRIES: usize = 8192;

/// The most **bytes** the values of one file may hold.
///
/// A value may be held beside its entry or somewhere else in the file,
/// and a file whose values are enormous is a file that is trying to
/// make the reader work. The number is this library's own.
pub const MAX_TIFF_VALUE_BYTES: usize = 8 * 1024 * 1024;

/// The most **pixels** one picture may have.
///
/// The number is this library's own, and a picture that asks for more
/// is refused by name.
pub const MAX_TIFF_PIXELS: u64 = 64 * 1024 * 1024;

/// The most **pieces** one picture may be made of.
///
/// A picture of a million strips is a picture nobody drew, and the
/// number is this library's own.
pub const MAX_TIFF_CHUNKS: usize = 65_536;

/// What went wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The bytes are not a TIFF file at all.
    NotTiff,
    /// The file ends before the thing that is wanted.
    Truncated(u64),
    /// The file is not the TIFF it says it is.
    Invalid(String),
    /// A bound of this library was reached.
    Limit(&'static str),
    /// The picture needs a tag and the file does not have it.
    MissingTag(u16),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotTiff => write!(f, "these bytes are not a TIFF file"),
            Error::Truncated(at) => write!(f, "the file ends before the byte at {at}"),
            Error::Invalid(message) => write!(f, "the file is not a TIFF: {message}"),
            Error::Limit(what) => write!(f, "the file is past a bound of the reader: {what}"),
            Error::MissingTag(tag) => write!(f, "the picture needs the tag {tag} and the file has not it"),
        }
    }
}

impl std::error::Error for Error {}
