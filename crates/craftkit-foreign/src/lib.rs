//! `craftkit-foreign` — the **foreign design containers**: another tool's
//! own design file, read into one neutral model.
//!
//! # What this is
//!
//! Every design tool writes its own container. Sketch writes a
//! `.sketch`: a ZIP archive whose parts are JSON. Penpot writes a
//! `.penpot`: a ZIP archive whose parts are JSON too, but arranged in
//! its own way, with its own names for its own things.
//!
//! This crate reads those containers into **one** model — a set of
//! pages, and a tree of nodes under them — so that the rest of the
//! tree does not have to know which tool wrote the file.
//!
//! # The rules this crate holds to
//!
//! - **A version this reader does not know is refused, not guessed.**
//!   Each container says which version of itself it is, and a version
//!   outside the range this reader was written for is an error with
//!   the number in it. Guessing what a newer file means is how a
//!   reader loses a drawing without saying so.
//! - **A container that names a file the archive does not hold is
//!   refused.** A layer that points at an image the archive does not
//!   carry is a hole in the drawing, and a hole is reported rather
//!   than filled with nothing.
//! - **What this reader does not understand, it keeps.** A kind of node
//!   that is not in the model is kept by its own name, so a caller can
//!   say what it saw.
//!
//! # What this does not do
//!
//! - It does not read the **`.fig`** container of Figma: that file is a
//!   ZIP of parts that are **zstd** streams of a **binary schema**,
//!   and the tree has neither.
//! - It does not read the **`.xcf`** container of GIMP: that file is
//!   **gzip** and **raw DEFLATE** inside, and the tree's inflate does
//!   zlib and nothing else.
//! - It does not draw anything, and it does not write. It reads a
//!   container and says what is in it.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod penpot;
mod sketch;

pub use penpot::read_penpot;
pub use sketch::read_sketch;

use std::fmt;

use craftkit_zip::Package;
use serde_json::Value;

/// The largest JSON part read from one container.
pub const MAX_FOREIGN_JSON_BYTES: u64 = 64 * 1024 * 1024;

/// The most JSON read from one container, all its parts together.
pub const MAX_FOREIGN_JSON_TOTAL: u64 = 512 * 1024 * 1024;

/// The most pages read from one container.
pub const MAX_FOREIGN_PAGES: usize = 1000;

/// The most nodes read from one container.
pub const MAX_FOREIGN_NODES: usize = 2_000_000;

/// The deepest a tree of nodes may be.
pub const MAX_FOREIGN_DEPTH: usize = 256;

/// The oldest Sketch whose files open: from 48 on, the text of a layer
/// is plain JSON, and before that it was a binary property list.
pub const MIN_SKETCH_APP: u32 = 48;

/// The newest **format version** of the Sketch format this reader knows:
/// the file format of Sketch 83.
pub const MAX_SKETCH_FORMAT: u64 = 139;

/// The **version** of the Penpot export container this reader knows.
pub const PENPOT_VERSION: u64 = 1;

/// Which container the bytes are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Container {
    /// A **`.sketch`** file: the container of Sketch.
    Sketch,
    /// A **`.penpot`** file: the export container of Penpot.
    Penpot,
}

impl Container {
    /// The name of the container, as the file names it.
    pub fn name(self) -> &'static str {
        match self {
            Container::Sketch => "sketch",
            Container::Penpot => "penpot",
        }
    }
}

/// A **design**: what a foreign container holds, in this tree's own
/// words.
#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    /// Which container it was read from.
    pub container: Container,
    /// The version the container says it is.
    pub version: u64,
    /// The pages, in the order the container holds them.
    pub pages: Vec<Page>,
}

/// A **page**: a canvas of the design.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// The name of the page.
    pub name: String,
    /// The nodes on the page, in the order the container holds them.
    pub nodes: Vec<Node>,
}

/// A **node**: one thing on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// What kind of thing it is.
    pub kind: NodeKind,
    /// Its name.
    pub name: String,
    /// Whether it is shown.
    pub visible: bool,
    /// How opaque it is, from 0 to 1.
    pub opacity: f64,
    /// Where it is and how big it is, when the container says.
    pub bounds: Option<Bounds>,
    /// The nodes under it, in the order the container holds them.
    pub children: Vec<Node>,
}

/// What kind of thing a node is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeKind {
    /// A frame: a box that holds other things.
    Frame,
    /// A group: a box that holds other things, and draws nothing.
    Group,
    /// A shape: a thing with a form of its own.
    Shape,
    /// A text: a thing that says something.
    Text,
    /// An image: a picture the container carries.
    Image,
    /// A path: a line that may be drawn and filled.
    Path,
    /// A kind this model has no name for, kept as the container wrote
    /// it.
    Other(String),
}

/// Where a node is and how big it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// How far to the left it is.
    pub x: f64,
    /// How far down it is.
    pub y: f64,
    /// How wide it is.
    pub width: f64,
    /// How tall it is.
    pub height: f64,
}

/// Why a foreign container could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The bytes are not a container this library reads.
    NotForeign(String),
    /// The container says a version this reader does not know.
    UnknownVersion(String),
    /// The container names a file the archive does not hold.
    MissingFile(String),
    /// The container is malformed; the message says where.
    Malformed(String),
    /// The container asks for more than the reader allows.
    TooLarge(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotForeign(message) => {
                write!(f, "these bytes are not a foreign design container: {message}")
            }
            Error::UnknownVersion(message) => write!(f, "unknown version: {message}"),
            Error::MissingFile(message) => {
                write!(f, "the container names a file that is not in it: {message}")
            }
            Error::Malformed(message) => write!(f, "the container is malformed: {message}"),
            Error::TooLarge(message) => write!(f, "limit exceeded: {message}"),
        }
    }
}

impl std::error::Error for Error {}

/// Read a foreign design container, whichever it is.
///
/// The container is recognised by what it holds: a Sketch file has a
/// `meta.json` and a `document.json`, and a Penpot export has a
/// `manifest.json`.
pub fn read_container(bytes: &[u8]) -> Result<Design, Error> {
    match container_of(bytes) {
        Some(Container::Sketch) => read_sketch(bytes),
        Some(Container::Penpot) => read_penpot(bytes),
        None => Err(Error::NotForeign(
            "the archive holds neither a Sketch document nor a Penpot manifest".to_string(),
        )),
    }
}

/// Which container the bytes are, if they are one of them.
pub fn container_of(bytes: &[u8]) -> Option<Container> {
    let package = Package::open(bytes).ok()?;
    if package.has("meta.json") && package.has("document.json") {
        Some(Container::Sketch)
    } else if package.has("manifest.json") {
        Some(Container::Penpot)
    } else {
        None
    }
}

/// Read a JSON part of a container, and count it against the
/// container's budget.
///
/// `None` when the part is not in the archive: a part that may be
/// absent is not an error here, and the caller says whether it is.
pub(crate) fn read_json(
    package: &mut Package<'_>,
    name: &str,
    total: &mut u64,
) -> Result<Option<Value>, Error> {
    let data = package.read_limited(name, MAX_FOREIGN_JSON_BYTES).map_err(|error| match error {
        craftkit_zip::Error::TooLarge(message) => Error::TooLarge(message),
        other => Error::Malformed(other.to_string()),
    })?;
    let Some(data) = data else {
        return Ok(None);
    };
    *total = total.saturating_add(data.len() as u64);
    if *total > MAX_FOREIGN_JSON_TOTAL {
        return Err(Error::TooLarge(format!(
            "the container holds more than {MAX_FOREIGN_JSON_TOTAL} bytes of JSON"
        )));
    }
    let value =
        serde_json::from_slice(&data).map_err(|error| Error::Malformed(format!("{name}: {error}")))?;
    Ok(Some(value))
}

/// Say that a file the container names is not in the archive.
pub(crate) fn missing(name: &str) -> Error {
    Error::MissingFile(name.to_string())
}

/// The number a container says, as a number.
pub(crate) fn number(map: &serde_json::Map<String, Value>, key: &str) -> Option<f64> {
    map.get(key).and_then(Value::as_f64)
}

/// The text a container says, as text.
pub(crate) fn text<'a>(map: &'a serde_json::Map<String, Value>, key: &str) -> Option<&'a str> {
    map.get(key).and_then(Value::as_str)
}
