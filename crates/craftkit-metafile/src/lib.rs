//! `craftkit-metafile` — a **metafile**, read and written into one
//! neutral vector picture.
//!
//! # What this is
//!
//! A metafile is a **picture that is a program**: a list of records that
//! say "move here, draw a line to there, fill that with this colour".
//! The program is run by a drawing system that has one — Windows, or
//! anything that reads what Windows wrote — and the result is a picture.
//!
//! This crate reads two of those programs and writes one:
//!
//! - **EMF** — the **enhanced** metafile, the modern one, with a header
//!   that says the size of the frame and the size of the device;
//! - **WMF** — the older one, in its **placeable** form (with a box and
//!   a scale) and in its plain form.
//!
//! Both are read into **one picture**, and the picture is written back
//! out as an EMF.
//!
//! # The picture
//!
//! A picture is a **canvas** and a list of **items**:
//!
//! - a **path** — the segments of a shape, with a fill and a stroke;
//! - **text** — a string, where it stands, and the font it is in.
//!
//! The segments are the ones the format knows: a move, a line, a
//! quadratic curve, a cubic curve and a close. A path is a path: the
//! file's own commands are kept as they are, and nothing is flattened
//! and nothing is guessed at.
//!
//! # What the port found
//!
//! - **The two containers are the same program in two spellings.** The
//!   enhanced one has a record per drawing command and a header that
//!   says the frame; the older one has a function number and a size per
//!   record and a header of nine words. Both of them say "draw this
//!   here", and this crate has **one** canvas that both of them draw
//!   into.
//! - **A record the tree does not know is skipped, and the file is
//!   still read.** A metafile holds records for printing, for text, for
//!   bitmaps and for things that were never meant to be drawn, and a
//!   file with one of them is not a broken file. The number of the
//!   records that were skipped is **counted**, and the count is in the
//!   picture.
//! - **The two containers do not agree about where a point is.** The
//!   enhanced one has records in logical units and records in hundredths
//!   of a millimetre; the older one has records in logical units and a
//!   header that says how many of them there are to the inch. This
//!   crate converts what it can and **says what it could not**.
//! - **A metafile is not a picture of a picture.** The upstream keeps
//!   the pixels of a bitmap, and this crate does not: the tree has no
//!   decoder for the bitmaps a metafile carries, and a picture the tree
//!   cannot draw is not a picture it keeps.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod canvas;
mod emf;
mod wmf;
mod write;

pub use write::write_emf;

use std::fmt;

/// The most **bytes** one metafile may hold.
pub const MAX_METAFILE_BYTES: usize = 64 * 1024 * 1024;

/// The most **records** one metafile may hold.
pub const MAX_METAFILE_RECORDS: usize = 1_000_000;

/// The most **items** one picture may hold.
pub const MAX_METAFILE_ITEMS: usize = 200_000;

/// The most **objects** one metafile may hold at once.
pub const MAX_METAFILE_OBJECTS: usize = 4096;

/// The most **segments** one path may hold.
pub const MAX_METAFILE_PATH_OPS: usize = 2_000_000;

/// The most **states** one metafile may stack.
pub const MAX_METAFILE_STACK: usize = 1024;

/// The most **clip rectangles** one picture may hold.
pub const MAX_META_CLIP_RECTS: usize = 64;

/// The most **dashes** one stroke may hold.
pub const MAX_META_DASH_ENTRIES: usize = 16;

/// The most **characters** one text item may hold.
pub const MAX_META_TEXT_CHARS: usize = 16_384;

/// The furthest a point may be from the origin, in points.
pub const MAX_META_COORD: f64 = 1.0e7;

/// Why a metafile could not be read, or not written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The bytes are not a metafile at all.
    NotMetafile,
    /// The header is truncated, or it is not the header it says it is.
    BadHeader(String),
    /// The file holds no records the reader can play.
    NoRecords,
    /// A record is malformed.
    Malformed(String),
    /// A bound of this crate was reached.
    TooLarge {
        /// What was too large.
        what: &'static str,
        /// The bound that was reached.
        limit: usize,
    },
    /// The container says something this crate does not read.
    Unsupported(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotMetafile => write!(f, "these bytes are not a metafile"),
            Error::BadHeader(message) => write!(f, "the header is bad: {message}"),
            Error::NoRecords => write!(f, "the file holds no records the reader can play"),
            Error::Malformed(message) => write!(f, "the file is malformed: {message}"),
            Error::TooLarge { what, limit } => write!(f, "the file holds more than {limit} {what}"),
            Error::Unsupported(message) => {
                write!(f, "this crate does not read that: {message}")
            }
        }
    }
}

impl std::error::Error for Error {}

/// A **colour**: red, green, blue and alpha, each a byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colour {
    /// The red of the colour.
    pub r: u8,
    /// The green of the colour.
    pub g: u8,
    /// The blue of the colour.
    pub b: u8,
    /// The alpha of the colour: 255 is opaque.
    pub a: u8,
}

impl Colour {
    /// A colour that is black and opaque.
    pub const BLACK: Colour = Colour { r: 0, g: 0, b: 0, a: 255 };

    /// A colour from the **colour reference** of a metafile: the bytes
    /// are blue, green, red, and the high byte is not used.
    pub fn from_ref(value: u32) -> Colour {
        Colour {
            r: ((value & 0x00ff_0000) >> 16) as u8,
            g: ((value & 0x0000_ff00) >> 8) as u8,
            b: (value & 0x0000_00ff) as u8,
            a: 255,
        }
    }

    /// The **colour reference** of a metafile: blue, green and red.
    pub fn to_ref(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }
}

/// How the end of a **stroke** is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    /// The end is rounded.
    Round,
    /// The end is squared off.
    Square,
    /// The end is cut flat.
    Flat,
}

/// How the corner of a **stroke** is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    /// The corner is rounded.
    Round,
    /// The corner is cut off.
    Bevel,
    /// The corner is pointed.
    Miter,
}

/// One **segment** of a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    /// The pen moves here.
    Move(f32, f32),
    /// A straight line to here.
    Line(f32, f32),
    /// A quadratic curve: the control point and the point it ends at.
    Quad(f32, f32, f32, f32),
    /// A cubic curve: the two control points and the point it ends at.
    Cubic(f32, f32, f32, f32, f32, f32),
    /// The shape is closed.
    Close,
}

/// The **stroke** of a path: its colour, its width and its line style.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    /// The colour of the line.
    pub colour: Colour,
    /// How wide the line is, in points.
    pub width: f32,
    /// How the ends of the line are drawn.
    pub cap: Cap,
    /// How the corners of the line are drawn.
    pub join: Join,
    /// How far a **miter** may reach, as a multiple of the width.
    pub miter_limit: f32,
    /// The **dashes** of the line: their lengths, in points.
    pub dash: Vec<f32>,
}

impl Default for Stroke {
    fn default() -> Stroke {
        Stroke {
            colour: Colour::BLACK,
            width: 1.0,
            cap: Cap::Round,
            join: Join::Round,
            miter_limit: 10.0,
            dash: Vec::new(),
        }
    }
}

/// The **font** of a text item.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Font {
    /// The name of the family.
    pub family: String,
    /// How tall the text is, in points.
    pub height: f32,
    /// How heavy the text is.
    pub weight: u16,
    /// Whether the text leans.
    pub italic: bool,
}

/// Where a text item stands in relation to the point it is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// The point is the left of the text.
    Left,
    /// The point is the middle of the text.
    Center,
    /// The point is the right of the text.
    Right,
}

/// One **item** of a picture.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// A **path**, with the fill and the stroke it is drawn with.
    Path {
        /// The segments of the path.
        segs: Vec<Seg>,
        /// The colour it is filled with, when it is filled.
        fill: Option<Colour>,
        /// The stroke it is drawn with, when it is stroked.
        stroke: Option<Stroke>,
        /// Whether the fill uses the **even-odd** rule.
        even_odd: bool,
    },
    /// **Text**, at a point, in a font and a colour.
    Text {
        /// The words.
        text: String,
        /// Where the text stands.
        x: f32,
        /// Where the text stands.
        y: f32,
        /// The font it is in.
        font: Font,
        /// The colour of the text.
        colour: Colour,
        /// Where the point is in relation to the text.
        align: Align,
    },
}

/// One **picture**: a canvas and what is drawn on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    /// How wide the picture is, in points.
    pub width: f32,
    /// How tall the picture is, in points.
    pub height: f32,
    /// What is drawn on it.
    pub items: Vec<Item>,
    /// How many **records** the reader did not play.
    pub skipped_records: u32,
    /// How many **pictures** the reader could not keep whole.
    pub dropped_images: u32,
    /// Whether the file **ended early**.
    pub truncated: bool,
}

impl Picture {
    /// How many **items** the picture holds.
    pub fn item_count(&self) -> usize {
        self.items.len()
    }
}

/// The **metafile** containers: the enhanced one and the older one.
pub struct Metafile;

impl Metafile {
    /// Whether the bytes are a metafile of either kind.
    pub fn is_metafile(bytes: &[u8]) -> bool {
        emf::is_emf(bytes) || wmf::is_wmf(bytes)
    }

    /// Read a metafile of either kind, and say which one it is.
    pub fn read(bytes: &[u8]) -> Result<Picture, Error> {
        if bytes.len() > MAX_METAFILE_BYTES {
            return Err(Error::TooLarge { what: "bytes", limit: MAX_METAFILE_BYTES });
        }
        if emf::is_emf(bytes) {
            return emf::read(bytes);
        }
        if wmf::is_wmf(bytes) {
            return wmf::read(bytes);
        }
        Err(Error::NotMetafile)
    }

    /// Write a picture out as an **enhanced** metafile.
    pub fn write(picture: &Picture) -> Result<Vec<u8>, Error> {
        write::write_emf(picture)
    }
}
