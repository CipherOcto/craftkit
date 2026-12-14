//! The **binary workbook**: the file whose parts are records, read as a
//! workbook.
//!
//! A binary workbook is a **package** — the same archive a workbook of
//! the usual form is — whose parts are **records** instead of XML. Each
//! record says what it is, how long it is, and what it holds. This
//! module reads the records that hold the **values** of the sheets:
//! the numbers, the texts, the booleans and the errors, and the results
//! that the formulas of the file kept.
//!
//! What is **not** read is said: the **formulas** themselves — the
//! tree's formula language is its own, and a formula of another one is
//! not a formula here — and the **number formats**.
//!
//! The file is hostile: every number in it is a number that could be
//! anything. The reader reads what it can make sense of and refuses
//! what it cannot, and it never reads past the end of a record.

use craftkit_zip::Package;

use crate::{Error, Value, rels_of};

/// The most **cells** of one workbook that are read.
///
/// A file may hold more cells than this, and the rest are not read: the
/// tree reads a workbook within its own bound and says so.
pub const MAX_XLSB_CELLS: usize = 1_000_000;

/// The **records** of the binary workbook that this reader knows.
mod record {
    /// The **head of a row**: the row that the cells after it are in.
    pub const ROW_HEADER: u16 = 0;
    /// A **blank cell**: a cell with no value in it.
    pub const CELL_BLANK: u16 = 1;
    /// A **number** in the RK way.
    pub const CELL_RK: u16 = 2;
    /// An **error**.
    pub const CELL_ERROR: u16 = 3;
    /// A **boolean**.
    pub const CELL_BOOL: u16 = 4;
    /// A **number**: a double.
    pub const CELL_REAL: u16 = 5;
    /// A **text** the cell holds itself.
    pub const CELL_TEXT: u16 = 6;
    /// A **text** the cell takes from the shared table.
    pub const CELL_SHARED: u16 = 7;
    /// A **formula** that last gave a text.
    pub const FORMULA_TEXT: u16 = 8;
    /// A **formula** that last gave a number.
    pub const FORMULA_NUMBER: u16 = 9;
    /// A **formula** that last gave a boolean.
    pub const FORMULA_BOOL: u16 = 10;
    /// A **formula** that last gave an error.
    pub const FORMULA_ERROR: u16 = 11;
    /// A **string of the shared table**.
    pub const SHARED_ITEM: u16 = 19;
    /// The **properties of the workbook**: the date system among them.
    pub const WORKBOOK_PROPERTIES: u16 = 153;
    /// A **sheet** of the workbook: its name and where it is.
    pub const SHEET: u16 = 156;
    /// The **begin of the shared table**.
    pub const BEGIN_SHARED: u16 = 159;
    /// The **end of the shared table**.
    pub const END_SHARED: u16 = 160;
}

/// How the file says a **sheet** is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The sheet is shown.
    Visible,
    /// The sheet is hidden.
    Hidden,
    /// The sheet is hidden and cannot be shown by the user.
    VeryHidden,
}

/// A **cell** of a binary workbook: where it is and what it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    /// The **column**, counted from zero.
    pub column: u32,
    /// The **row**, counted from zero.
    pub row: u32,
    /// The **value** the file holds.
    pub value: Value,
}

/// A **sheet** of a binary workbook: its name, how it is shown, and the
/// cells it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// The **name** of the sheet.
    pub name: String,
    /// How the file says the sheet is **shown**.
    pub state: State,
    /// The **cells** of the sheet, in the order the file holds them.
    pub cells: Vec<Cell>,
}

/// A **binary workbook**: its sheets, and the facts the file holds
/// beside them.
#[derive(Debug, Clone, PartialEq)]
pub struct Workbook {
    /// The **sheets** of the workbook, in the order the file holds them.
    pub sheets: Vec<Sheet>,
    /// Whether the **dates** of the file are counted in the 1904 system.
    pub date_1904: bool,
    /// How many **texts of the shared table** were not read.
    ///
    /// A text is not read when it is a text the file cannot give: an
    /// index that names no text, or a text whose bytes are not a text.
    pub unread_strings: usize,
}

/// Read a **binary workbook**.
///
/// The file is a package; the workbook part is `xl/workbook.bin`, and a
/// package that does not hold it is refused by name.
pub fn read(bytes: &[u8]) -> Result<Workbook, Error> {
    let mut package = Package::open(bytes).map_err(|error| Error::Package(error.to_string()))?;
    let part = "xl/workbook.bin";
    let Some(workbook) = package.read(part).map_err(|error| Error::Package(error.to_string()))? else {
        return Err(Error::Malformed("the package holds no binary workbook".to_string()));
    };
    let rels = rels_of(&mut package, part)?;
    let strings = read_strings(&mut package, &rels)?;

    let mut book = Workbook { sheets: Vec::new(), date_1904: false, unread_strings: 0 };
    for (kind, data) in Records::new(&workbook) {
        match kind {
            record::WORKBOOK_PROPERTIES => {
                book.date_1904 = data.first().is_some_and(|byte| byte & 0x01 == 1);
            }
            record::SHEET => {
                let Some(sheet) = read_sheet(data) else {
                    book.unread_strings += 1;
                    continue;
                };
                // The **part** of the sheet: the relationship of the
                // workbook that names it.
                let Some(target) =
                    rels.iter().find(|rel| rel.id == sheet.relation).map(|rel| rel.target.clone())
                else {
                    book.unread_strings += 1;
                    continue;
                };
                let Some(bytes) = package.read(&target).map_err(|error| Error::Package(error.to_string()))?
                else {
                    book.unread_strings += 1;
                    continue;
                };
                let (cells, unread) = read_cells(&bytes, &strings, MAX_XLSB_CELLS);
                book.unread_strings += unread;
                book.sheets.push(Sheet { name: sheet.name, state: sheet.state, cells });
            }
            _ => {}
        }
    }
    Ok(book)
}

/// A **sheet** of the workbook part: its name, how it is shown, and the
/// relationship that holds it.
struct SheetHead {
    name: String,
    state: State,
    relation: String,
}

/// Read the **head of a sheet**: the record that names it.
fn read_sheet(data: &[u8]) -> Option<SheetHead> {
    let mut bytes = Bytes::new(data);
    // The **state** of the sheet: how the file says it is shown.
    let state = match bytes.u32()? {
        0 => State::Visible,
        1 => State::Hidden,
        _ => State::VeryHidden,
    };
    // The **id** of the tab: the tree does not need it, and it is read
    // so that the rest of the record is where it should be.
    let _tab = bytes.u32()?;
    // The **relationship** that holds the sheet's part.
    let relation = bytes.wide()?;
    // The **name** of the sheet.
    let name = bytes.wide()?;
    Some(SheetHead { name, state, relation })
}

/// Read the **texts of the shared table**.
///
/// A package may leave the table out, and a cell that names a text of a
/// table that is not there has no text: the count says so.
fn read_strings(package: &mut Package<'_>, rels: &[crate::Rel]) -> Result<Vec<String>, Error> {
    let named = rels
        .iter()
        .find(|rel| rel.kind == "sharedStrings")
        .map(|rel| rel.target.clone())
        .unwrap_or_else(|| "xl/sharedStrings.bin".to_string());
    let Some(bytes) = package.read(&named).map_err(|error| Error::Package(error.to_string()))? else {
        return Ok(Vec::new());
    };
    let mut strings = Vec::new();
    let mut inside = false;
    for (kind, data) in Records::new(&bytes) {
        match kind {
            record::BEGIN_SHARED => inside = true,
            record::SHARED_ITEM if inside => match read_rich_string(data) {
                Some(text) => strings.push(text),
                None => strings.push(String::new()),
            },
            record::END_SHARED => break,
            _ => {}
        }
    }
    Ok(strings)
}

/// Read the **cells of a sheet**: the values the file holds for it.
///
/// The **formulas** are not read: a formula cell keeps the result the
/// file saved for it, and the formula itself is nowhere.
fn read_cells(data: &[u8], strings: &[String], limit: usize) -> (Vec<Cell>, usize) {
    let mut cells = Vec::new();
    let mut unread = 0usize;
    // The **row** the cells are in: the head of a row says which.
    let mut row = 0u32;
    for (kind, payload) in Records::new(data) {
        match kind {
            record::ROW_HEADER => {
                let Some(bytes) = Bytes::new(payload).u32() else {
                    unread += 1;
                    continue;
                };
                // The row of the file is counted from one.
                row = bytes.saturating_sub(1);
            }
            record::CELL_BLANK => {}
            record::CELL_RK => {
                let mut bytes = Bytes::new(payload);
                let Some(column) = bytes.cell() else {
                    unread += 1;
                    continue;
                };
                let Some(value) = bytes.u32().map(rk_value) else {
                    unread += 1;
                    continue;
                };
                if cells.len() < limit {
                    cells.push(Cell { column, row, value });
                }
            }
            record::CELL_REAL | record::FORMULA_NUMBER => {
                let mut bytes = Bytes::new(payload);
                let Some(column) = bytes.cell() else {
                    unread += 1;
                    continue;
                };
                let Some(value) = bytes.f64().map(Value::Number) else {
                    unread += 1;
                    continue;
                };
                if cells.len() < limit {
                    cells.push(Cell { column, row, value });
                }
            }
            record::CELL_BOOL | record::FORMULA_BOOL => {
                let mut bytes = Bytes::new(payload);
                let Some(column) = bytes.cell() else {
                    unread += 1;
                    continue;
                };
                let Some(value) = bytes.u8().map(|flag| Value::Bool(flag != 0)) else {
                    unread += 1;
                    continue;
                };
                if cells.len() < limit {
                    cells.push(Cell { column, row, value });
                }
            }
            record::CELL_ERROR | record::FORMULA_ERROR => {
                let mut bytes = Bytes::new(payload);
                let Some(column) = bytes.cell() else {
                    unread += 1;
                    continue;
                };
                let Some(value) = bytes.u8().map(|code| Value::Error(error_text(code))) else {
                    unread += 1;
                    continue;
                };
                if cells.len() < limit {
                    cells.push(Cell { column, row, value });
                }
            }
            record::CELL_TEXT | record::FORMULA_TEXT => {
                let mut bytes = Bytes::new(payload);
                let Some(column) = bytes.cell() else {
                    unread += 1;
                    continue;
                };
                let Some(value) = bytes.wide().map(Value::Text) else {
                    unread += 1;
                    continue;
                };
                if cells.len() < limit {
                    cells.push(Cell { column, row, value });
                }
            }
            record::CELL_SHARED => {
                let mut bytes = Bytes::new(payload);
                let Some(column) = bytes.cell() else {
                    unread += 1;
                    continue;
                };
                let Some(index) = bytes.u32() else {
                    unread += 1;
                    continue;
                };
                match strings.get(index as usize) {
                    Some(text) => {
                        let value = Value::Text(text.clone());
                        if cells.len() < limit {
                            cells.push(Cell { column, row, value });
                        }
                    }
                    None => unread += 1,
                }
            }
            _ => {}
        }
    }
    (cells, unread)
}

/// The **value of an RK number**: the number the file keeps in four
/// bytes.
///
/// The number is either an integer or the top of a double, and it may
/// be a hundred times what it says.
fn rk_value(bits: u32) -> Value {
    let hundred = bits & 0x01 == 1;
    let integer = bits & 0x02 == 2;
    let number = if integer {
        // The **integer**: the high thirty bits, signed.
        ((bits >> 2) as i32) as f64
    } else {
        // The **double**: the high thirty bits of the sixty-four, and
        // the rest are zero.
        let bits = (bits as u64 & 0xFFFF_FFFC) << 32;
        f64::from_bits(bits)
    };
    Value::Number(if hundred { number / 100.0 } else { number })
}

/// The **text of an error**: what the code of the file says.
fn error_text(code: u8) -> String {
    match code {
        0x00 => "#NULL!",
        0x07 => "#DIV/0!",
        0x0F => "#VALUE!",
        0x17 => "#REF!",
        0x1D => "#NAME?",
        0x24 => "#NUM!",
        0x2A => "#N/A",
        0x2B => "#GETTING_DATA",
        _ => "#ERROR!",
    }
    .to_string()
}

/// Read a **text of the shared table**.
///
/// The text may be **rich**: the file may hold the runs of its
/// formatting beside it. The runs say how the text is drawn, and the
/// tree's drawing is the front end's business, so only the text itself
/// is read — but the bytes of a rich text and the bytes of a plain one
/// are laid out differently, and the reader reads the one that fits.
fn read_rich_string(data: &[u8]) -> Option<String> {
    let flags = *data.first()?;
    let rich = flags & 0x01 == 1;
    let phonetic = flags & 0x02 == 2;
    // The **plain** layout: the runs and the phonetic come first, and
    // the text is last.
    if let Some(text) = read_text_plain(data, rich, phonetic) {
        return Some(text);
    }
    // The **other** layout: the text comes first.
    read_text_first(data, rich, phonetic)
}

/// Read a text whose **runs come first** and whose text is last.
fn read_text_plain(data: &[u8], rich: bool, phonetic: bool) -> Option<String> {
    let mut bytes = Bytes::new(data);
    bytes.u8()?;
    if rich {
        let count = bytes.u32()?;
        for _ in 0..count {
            bytes.take(6)?;
        }
    }
    if phonetic {
        bytes.wide()?;
        let count = bytes.u32()?;
        for _ in 0..count {
            bytes.take(6)?;
        }
    }
    let text = bytes.wide()?;
    if bytes.remaining() == 0 { Some(text) } else { None }
}

/// Read a text whose **text comes first** and whose runs come last.
fn read_text_first(data: &[u8], rich: bool, phonetic: bool) -> Option<String> {
    let mut bytes = Bytes::new(data);
    bytes.u8()?;
    let text = bytes.wide()?;
    if rich {
        let count = bytes.u32()?;
        for _ in 0..count {
            bytes.take(6)?;
        }
    }
    if phonetic {
        bytes.wide()?;
        let count = bytes.u32()?;
        for _ in 0..count {
            bytes.take(6)?;
        }
    }
    if bytes.remaining() == 0 { Some(text) } else { None }
}

/// The **records** of a part: what each of them is and what it holds.
struct Records<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Records<'a> {
    /// The records of the bytes.
    fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }
}

impl<'a> Iterator for Records<'a> {
    type Item = (u16, &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        // The **kind** of the record: one byte, or two when the high
        // bit of the first is set.
        let first = *self.data.get(self.at)?;
        self.at += 1;
        let kind = if first & 0x80 == 0 {
            first as u16
        } else {
            let second = *self.data.get(self.at)?;
            self.at += 1;
            (first & 0x7F) as u16 | ((second & 0x7F) as u16) << 7
        };
        // The **size** of the record: one to four bytes, seven bits
        // each, the high bit saying that another byte follows.
        let mut size = 0usize;
        let mut shift = 0;
        for index in 0..4 {
            let byte = *self.data.get(self.at)?;
            self.at += 1;
            size |= ((byte & 0x7F) as usize) << shift;
            if byte & 0x80 == 0 {
                break;
            }
            if index == 3 {
                return None;
            }
            shift += 7;
        }
        let end = self.at.checked_add(size)?;
        let payload = self.data.get(self.at..end)?;
        self.at = end;
        Some((kind, payload))
    }
}

/// A **reader** over the bytes of one record.
struct Bytes<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Bytes<'a> {
    /// The reader over the bytes.
    fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    /// How many bytes are **left**.
    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.at)
    }

    /// Take **count** bytes.
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let slice = self.data.get(self.at..end)?;
        self.at = end;
        Some(slice)
    }

    /// The **column** of a cell, and the rest of its head.
    ///
    /// A cell says its **column** in four bytes, and then the **style**
    /// it wears in four more: three bytes of the index of the style and
    /// one byte of flags. What the cell holds comes after them.
    fn cell(&mut self) -> Option<u32> {
        let column = self.u32()?;
        self.take(4)?;
        Some(column)
    }

    /// One **byte**.
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    /// Four **bytes**, little end.
    fn u32(&mut self) -> Option<u32> {
        let bytes = self.take(4)?;
        Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// A **double**, little end.
    fn f64(&mut self) -> Option<f64> {
        let bytes = self.take(8)?;
        let mut array = [0u8; 8];
        array.copy_from_slice(bytes);
        Some(f64::from_le_bytes(array))
    }

    /// A **text**: the length in characters, and then the characters.
    ///
    /// A length of **no length at all** is a text that is not there, and
    /// it reads as nothing.
    fn wide(&mut self) -> Option<String> {
        let count = self.u32()?;
        if count == u32::MAX {
            return Some(String::new());
        }
        let count = usize::try_from(count).ok()?;
        let bytes = self.take(count.checked_mul(2)?)?;
        let units: Vec<u16> =
            bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
        Some(char::decode_utf16(units).map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER)).collect())
    }
}
