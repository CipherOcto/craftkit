//! `craftkit-ods` — the **OpenDocument workbook**: the office
//! spreadsheet, read as a workbook.
//!
//! # What this is
//!
//! An OpenDocument spreadsheet is a **package** — a ZIP archive — and
//! the sheets are in one XML part of it, `content.xml`. This crate
//! opens the package with the tree's own package reader, reads that
//! part with the tree's own XML reader, and walks it: a **sheet** is a
//! `table`, a **row** of it is a `table-row`, and a **cell** is a
//! `table-cell` that says what it holds in `office:value-type`.
//!
//! # What it holds
//!
//! The **values** of the cells: the numbers, the texts, the booleans,
//! the dates and the times. The **formulas** of the file are not read
//! — the tree's formula language is its own, and a formula of another
//! one is not a formula here — and a formula cell keeps the **value**
//! the file saved for it.
//!
//! # The file is hostile
//!
//! Every number in an office file is a number that could be anything,
//! and a file may say that a cell is repeated a million times. The
//! reader reads within the tree's own bounds and says what it did not
//! read.

#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]
#![forbid(unsafe_code)]

use craftkit_xml::El;

/// The most **cells** of one workbook that are read.
pub const MAX_CELLS: usize = 1_000_000;

/// The most **rows** one sheet may have.
const MAX_SHEET_ROWS: u32 = 1_048_576;

/// The most **columns** one sheet may have.
const MAX_SHEET_COLUMNS: u32 = 16_384;

/// The most bytes of the **content part** that are read.
pub const MAX_CONTENT_BYTES: u64 = 256 * 1024 * 1024;

/// The **part** that holds the sheets.
const CONTENT: &str = "content.xml";

/// Why an OpenDocument workbook could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The file is not an OpenDocument workbook, or is broken in a way
    /// that cannot be read.
    Format(String),
    /// The file is a package that could not be opened.
    Package(String),
    /// A part of the file is not XML, or is broken XML.
    Xml(String),
    /// The file asks for more than the reader allows.
    TooLarge(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Format(message) => write!(f, "malformed workbook: {message}"),
            Error::Package(message) => write!(f, "the package could not be read: {message}"),
            Error::Xml(message) => write!(f, "a part of the workbook is not readable xml: {message}"),
            Error::TooLarge(message) => write!(f, "limit exceeded: {message}"),
        }
    }
}

impl std::error::Error for Error {}

/// The **value** of a cell.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Nothing: the cell is empty.
    Empty,
    /// A number.
    Number(f64),
    /// A text.
    Text(String),
    /// A boolean.
    Bool(bool),
    /// A **date**, as the file writes it: `2024-01-31`.
    Date(String),
    /// A **time**, as the file writes it: `PT10H30M00S`.
    Time(String),
}

/// A **cell** of a sheet: where it is and what it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    /// The **column**, counted from zero.
    pub column: u32,
    /// The **row**, counted from zero.
    pub row: u32,
    /// The **value** the file holds.
    pub value: Value,
}

/// A **sheet** of a workbook: its name and its cells.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// The **name** of the sheet.
    pub name: String,
    /// The **cells** of the sheet, in the order the file holds them.
    pub cells: Vec<Cell>,
}

/// An **OpenDocument workbook**: its sheets, and what was not read.
#[derive(Debug, Clone, PartialEq)]
pub struct Workbook {
    /// The **sheets** of the workbook, in the order the file holds them.
    pub sheets: Vec<Sheet>,
    /// How many **repetitions** were not read.
    ///
    /// A file may say that a cell or a row is repeated thousands of
    /// times, and the reader reads what fits its bounds and counts the
    /// rest.
    pub unread_repeats: usize,
}

/// Read an OpenDocument workbook.
///
/// The file is a package; the part that holds the sheets is
/// `content.xml`, and a package that does not hold it is refused by
/// name.
pub fn read(bytes: &[u8]) -> Result<Workbook, Error> {
    let mut package = craftkit_zip::Package::open(bytes).map_err(|why| Error::Package(why.to_string()))?;
    let part =
        package.read_limited(CONTENT, MAX_CONTENT_BYTES).map_err(|why| Error::Package(why.to_string()))?;
    let Some(part) = part else {
        return Err(Error::Format(format!("the package holds no {CONTENT}")));
    };
    let root = craftkit_xml::parse(&part).map_err(|why| Error::Xml(why.to_string()))?;
    let Some(body) = root.path(&["body", "spreadsheet"]) else {
        return Err(Error::Format("the workbook holds no spreadsheet".to_string()));
    };
    let mut book = Workbook { sheets: Vec::new(), unread_repeats: 0 };
    for table in body.kids("table") {
        let name = table.attr("name").unwrap_or("").to_string();
        let (cells, repeats) = cells_of(table, MAX_CELLS);
        book.unread_repeats += repeats;
        book.sheets.push(Sheet { name, cells });
    }
    Ok(book)
}

/// The **cells of a sheet**: the values the file holds for it.
///
/// A row or a cell may be **repeated**: the file says how many times,
/// and the reader reads what fits its bounds and counts the rest.
fn cells_of(table: &El, limit: usize) -> (Vec<Cell>, usize) {
    let mut cells: Vec<Cell> = Vec::new();
    let mut repeats = 0usize;
    let mut row = 0u32;
    for line in table.kids("table-row") {
        // The **rows** of the line: how many times the file repeats it.
        let count = line.attr_u32("number-rows-repeated").unwrap_or(1).clamp(1, MAX_SHEET_ROWS);
        // The **cells** of the line, and the columns they stand in.
        let mut column = 0u32;
        let mut line_cells: Vec<Cell> = Vec::new();
        for cell in line.kids("table-cell") {
            let span = cell.attr_u32("number-columns-repeated").unwrap_or(1).clamp(1, MAX_SHEET_COLUMNS);
            let value = value_of(cell);
            if value == Value::Empty {
                // An **empty** cell holds nothing, and a cell that is
                // repeated holds nothing either: the columns it stands
                // in are empty.
                column = column.saturating_add(span);
                continue;
            }
            for _ in 0..span {
                if column >= MAX_SHEET_COLUMNS {
                    repeats += 1;
                    break;
                }
                if cells.len() + line_cells.len() >= limit {
                    repeats += 1;
                    break;
                }
                line_cells.push(Cell { column, row: 0, value: value.clone() });
                column += 1;
            }
        }
        for _ in 0..count {
            if row >= MAX_SHEET_ROWS {
                repeats += 1;
                break;
            }
            if cells.len() + line_cells.len() >= limit {
                repeats += 1;
                break;
            }
            for cell in &line_cells {
                cells.push(Cell { column: cell.column, row, value: cell.value.clone() });
            }
            row += 1;
        }
    }
    (cells, repeats)
}

/// The **value of a cell**: what the file says it holds.
fn value_of(cell: &El) -> Value {
    match cell.attr("value-type").unwrap_or("string") {
        "float" | "currency" | "percentage" => match cell.attr_f64("value") {
            Some(number) => Value::Number(number),
            None => Value::Empty,
        },
        "boolean" => match cell.attr("boolean-value") {
            Some("true") => Value::Bool(true),
            Some("false") => Value::Bool(false),
            _ => Value::Empty,
        },
        "date" => match cell.attr("date-value") {
            Some(date) => Value::Date(date.to_string()),
            None => Value::Empty,
        },
        "time" => match cell.attr("time-value") {
            Some(time) => Value::Time(time.to_string()),
            None => Value::Empty,
        },
        _ => {
            // A **text**: what the paragraphs of the cell say.
            let text = text_of(cell);
            if text.is_empty() { Value::Empty } else { Value::Text(text) }
        }
    }
}

/// The **text of a cell**: the text of its paragraphs.
fn text_of(cell: &El) -> String {
    let mut text = String::new();
    gather(cell, &mut text);
    text
}

/// Gather the **text** of an element and of the elements under it.
fn gather(element: &El, text: &mut String) {
    if !element.text.is_empty() {
        text.push_str(&element.text);
    }
    for child in &element.children {
        gather(child, text);
    }
}
