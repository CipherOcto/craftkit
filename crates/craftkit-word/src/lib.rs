//! `craftkit-word` — the **word-processing document**: read and written.
//!
//! # What this is
//!
//! A **neutral model** of a word-processing document — blocks, paragraphs,
//! runs and tables — and the **readers and the writers** that turn the
//! office formats into that model and back.
//!
//! The model is the tree's own and not the kit's: a document here is
//! blocks, a block is a paragraph or a table, a paragraph is runs, and a
//! run is some text with the facts of its characters. It is **not** the
//! kit's document model, and it does not know the kit: a plugin that
//! wants to put a document on a canvas works out the mapping for
//! itself.
//!
//! # Why it is a library and not a plugin
//!
//! Because a document format is a document format. The reader reads
//! bytes and gives back a model, and it knows nothing about a document,
//! a canvas or the registry. The **prose battery's** commands over this
//! model are the word plan's arc (§1313), and they are the only door.
//!
//! # The file is hostile
//!
//! A file came from somewhere else, so every number in it is a number
//! that could be anything. The reader **refuses** what it cannot make
//! sense of, and it refuses **within limits**: a package is read
//! through the tree's own package reader, and the parts that are read
//! have a limit of their own.
//!
//! # What this does not do
//!
//! - It does not know the kit: the model is its own.
//! - It does not read **every** office format. It reads **docx**,
//!   **markdown** and **plain text**, and it writes the same three. A
//!   format it does not hold is **refused by name**, and not guessed at.
//! - It does not draw, lay out or measure anything, and it does not
//!   carry a document's styles, its images or its sections.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

mod docx;
mod markdown;

pub use docx::MAX_DOCUMENT_PART;

use std::fmt;
use std::path::Path;

/// A **document**: its blocks, in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    /// The blocks of the document.
    pub blocks: Vec<Block>,
}

/// A **block**: a paragraph or a table.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// A paragraph of runs.
    Paragraph(Paragraph),
    /// A table of rows.
    Table(Table),
}

/// A **paragraph**: its runs, and how it stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paragraph {
    /// The runs of the paragraph, in order.
    pub runs: Vec<Run>,
    /// How the paragraph stands, when it says.
    pub align: Option<Align>,
}

/// A **run**: some text, and the facts of its characters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    /// The text of the run.
    pub text: String,
    /// Whether the text is bold.
    pub bold: bool,
    /// Whether the text is italic.
    pub italic: bool,
}

/// How a paragraph **stands**.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// To the left.
    Left,
    /// In the middle.
    Center,
    /// To the right.
    Right,
    /// Spread out to both margins.
    Justify,
}

impl Align {
    /// The **name** of an alignment, as the tree names it.
    pub fn name(self) -> &'static str {
        match self {
            Align::Left => "left",
            Align::Center => "center",
            Align::Right => "right",
            Align::Justify => "justify",
        }
    }

    /// The alignment a name says, if it is one.
    pub fn of_name(name: &str) -> Option<Align> {
        match name.trim().to_ascii_lowercase().as_str() {
            "left" | "start" => Some(Align::Left),
            "center" | "centre" => Some(Align::Center),
            "right" | "end" => Some(Align::Right),
            "justify" | "both" => Some(Align::Justify),
            _ => None,
        }
    }
}

/// A **table**: its rows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    /// The rows of the table.
    pub rows: Vec<Vec<Cell>>,
}

/// A **cell**: its blocks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cell {
    /// The blocks of the cell.
    pub blocks: Vec<Block>,
}

/// The **formats** this library reads and writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// The **word-processing document**: a ZIP package with XML in it.
    Docx,
    /// The **markup**: text with marks in it.
    Markdown,
    /// **Plain text**: the words and nothing else.
    Text,
}

impl Format {
    /// The **name** of a format, as the tree names it.
    pub fn name(self) -> &'static str {
        match self {
            Format::Docx => "docx",
            Format::Markdown => "markdown",
            Format::Text => "text",
        }
    }

    /// The format a name says, if it is one.
    pub fn of_name(name: &str) -> Option<Format> {
        match name.trim().to_ascii_lowercase().as_str() {
            "docx" => Some(Format::Docx),
            "markdown" | "md" => Some(Format::Markdown),
            "text" | "txt" | "plain" => Some(Format::Text),
            _ => None,
        }
    }

    /// The format of a **path**, by what the path ends with.
    ///
    /// A path that ends in nothing this library holds has no format:
    /// the caller says which it is.
    pub fn of_path(path: &Path) -> Option<Format> {
        let extension = path.extension()?.to_str()?;
        Format::of_name(extension)
    }

    /// The **formats** this library holds.
    pub fn all() -> [Format; 3] {
        [Format::Docx, Format::Markdown, Format::Text]
    }
}

impl fmt::Display for Format {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

/// What can go wrong when a document is read or written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The **bytes** are not a document of that format.
    Format(String),
    /// The **package** is not one this reader can open.
    Package(String),
    /// The **XML** of the package is not one this reader can read.
    Xml(String),
    /// The document is **too big** to read or to write.
    TooLarge(String),
    /// The **format** is not one this library holds.
    Unknown(String),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Format(message) => write!(formatter, "the bytes are not a document: {message}"),
            Error::Package(message) => write!(formatter, "the package cannot be opened: {message}"),
            Error::Xml(message) => write!(formatter, "the XML cannot be read: {message}"),
            Error::TooLarge(message) => write!(formatter, "the document is too large: {message}"),
            Error::Unknown(message) => write!(formatter, "there is no such format: {message}"),
        }
    }
}

impl std::error::Error for Error {}

/// The format a name says, or the **refusal** that says there is no
/// such format.
pub fn format_of(name: &str) -> Result<Format, Error> {
    Format::of_name(name).ok_or_else(|| Error::Unknown(name.trim().to_string()))
}

/// The **word-processing document**: the model, and its readers.
pub struct Word;

impl Word {
    /// Read a document of a **format**.
    ///
    /// The bytes are read within the tree's own limits, and a format
    /// this library does not hold is refused by name.
    pub fn read(bytes: &[u8], format: Format) -> Result<Document, Error> {
        match format {
            Format::Docx => docx::read(bytes),
            Format::Markdown => Ok(markdown::read(bytes)),
            Format::Text => Ok(text::read(bytes)),
        }
    }

    /// Write a document as a **format**.
    pub fn write(document: &Document, format: Format) -> Result<Vec<u8>, Error> {
        match format {
            Format::Docx => docx::write(document),
            Format::Markdown => Ok(markdown::write(document).into_bytes()),
            Format::Text => Ok(text::write(document).into_bytes()),
        }
    }
}

/// The **text** of a paragraph: its runs, one after another.
pub fn text_of(paragraph: &Paragraph) -> String {
    paragraph.runs.iter().map(|run| run.text.as_str()).collect()
}

/// The **plain text** of a document: every block, as text.
pub fn plain_text(document: &Document) -> String {
    let mut out: Vec<String> = Vec::new();
    for block in &document.blocks {
        match block {
            Block::Paragraph(paragraph) => out.push(text_of(paragraph)),
            Block::Table(table) => {
                for row in &table.rows {
                    let cells: Vec<String> = row
                        .iter()
                        .map(|cell| {
                            cell.blocks
                                .iter()
                                .map(|block| match block {
                                    Block::Paragraph(paragraph) => text_of(paragraph),
                                    Block::Table(_) => String::new(),
                                })
                                .collect::<Vec<String>>()
                                .join(" ")
                        })
                        .collect();
                    out.push(cells.join("\t"));
                }
            }
        }
    }
    out.join("\n")
}

/// The **plain text** of a document, read and written as it is.
mod text {
    use super::{Block, Document, Paragraph, Run};

    /// Read plain text: a blank line ends a paragraph.
    pub fn read(bytes: &[u8]) -> Document {
        let text = String::from_utf8_lossy(bytes);
        let mut blocks: Vec<Block> = Vec::new();
        let mut current: Vec<String> = Vec::new();
        for line in text.lines() {
            if line.trim().is_empty() {
                if !current.is_empty() {
                    blocks.push(paragraph(current.join(" ")));
                    current.clear();
                }
                continue;
            }
            current.push(line.trim().to_string());
        }
        if !current.is_empty() {
            blocks.push(paragraph(current.join(" ")));
        }
        Document { blocks }
    }

    /// Write plain text: a paragraph a line, and a blank line between
    /// them.
    pub fn write(document: &Document) -> String {
        let mut out: Vec<String> = Vec::new();
        for block in &document.blocks {
            match block {
                Block::Paragraph(paragraph) => {
                    let text: String = paragraph.runs.iter().map(|run| run.text.as_str()).collect();
                    out.push(text);
                }
                Block::Table(table) => {
                    for row in &table.rows {
                        let cells: Vec<String> = row
                            .iter()
                            .map(|cell| {
                                cell.blocks
                                    .iter()
                                    .map(|block| match block {
                                        Block::Paragraph(paragraph) => paragraph
                                            .runs
                                            .iter()
                                            .map(|run| run.text.as_str())
                                            .collect::<String>(),
                                        Block::Table(_) => String::new(),
                                    })
                                    .collect::<Vec<String>>()
                                    .join(" ")
                            })
                            .collect();
                        out.push(cells.join("\t"));
                    }
                }
            }
        }
        out.join("\n\n")
    }

    /// A paragraph of one run.
    fn paragraph(text: String) -> Block {
        Block::Paragraph(Paragraph { runs: vec![Run { text, bold: false, italic: false }], align: None })
    }
}
