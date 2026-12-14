//! The **legacy workbook**: the file of the old format, read into the
//! tree's sheets.
//!
//! A legacy workbook is a **compound file** — the small file system in
//! one file that the Microsoft compound document is — and inside it a
//! **stream** of records called BIFF8. This module reads the records
//! that hold the **values** of the sheets: the strings, the numbers,
//! the booleans and the errors, and the results that the formulas of
//! the file kept.
//!
//! What is **not** read is said: the **formulas** themselves — the
//! tree's formula language is its own, and a formula of another one
//! is not a formula here — and the **number formats**.
//!
//! The file is hostile: every number in it is a number that could be
//! anything. The reader reads what it can make sense of and refuses
//! what it cannot, and it never reads past the end of the stream.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, Outcome, Text};

use crate::formula::{CellRef, Value};

/// The **records** of BIFF8 that this reader knows.
mod record {
    /// The **begin of file**: the start of a substream.
    pub const BOF: u16 = 0x0809;
    /// The **end of file**: the end of a substream.
    pub const EOF: u16 = 0x000A;
    /// The **boundsheet**: a sheet of the workbook and where it is.
    pub const BOUNDSHEET: u16 = 0x0085;
    /// The **shared string table**: the strings of the cells.
    pub const SST: u16 = 0x00FC;
    /// The **continue**: the rest of a record that did not fit.
    pub const CONTINUE: u16 = 0x003C;
    /// The **date mode**: the system the dates are counted in.
    pub const DATEMODE: u16 = 0x0022;
    /// A **string** cell: the index of its string in the table.
    pub const LABELSST: u16 = 0x00FD;
    /// A **number** cell: a double.
    pub const NUMBER: u16 = 0x0203;
    /// A **number** cell in the **RK** way.
    pub const RK: u16 = 0x027E;
    /// Several **numbers** in the RK way.
    pub const MULRK: u16 = 0x00BD;
    /// A **boolean** or an **error**.
    pub const BOOLERR: u16 = 0x0205;
    /// A **formula**: the result it keeps is beside it.
    pub const FORMULA: u16 = 0x0006;
    /// The **string** a formula kept.
    pub const STRING: u16 = 0x0207;
}

/// The **kinds of substream** of BIFF8.
mod substream {
    /// The **globals** of the workbook: what is before the sheets.
    pub const GLOBALS: u16 = 0x0005;
    /// A **worksheet**: the cells of a sheet.
    pub const WORKSHEET: u16 = 0x0010;
}

/// The **names** of the streams a legacy workbook may hold.
const STREAMS: [&str; 2] = ["Workbook", "Book"];

/// The most **cells** of a legacy workbook this reader reads.
///
/// A file of the old format may hold a million rows, and the reader
/// reads the cells of it until this bound and no further.
pub const MAX_XLS_CELLS: usize = 1_000_000;

/// A **cell** of a legacy sheet: where it is and what it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct XlsCell {
    /// The row, from zero.
    pub row: u32,
    /// The column, from zero.
    pub col: u32,
    /// What the cell holds.
    pub value: Value,
}

/// A **sheet** of a legacy workbook: its name and its cells.
#[derive(Debug, Clone, PartialEq)]
pub struct XlsSheet {
    /// The name of the sheet.
    pub name: String,
    /// The cells of it, in the order the file holds them.
    pub cells: Vec<XlsCell>,
}

/// A **workbook** of the legacy format: its sheets and its date
/// system.
#[derive(Debug, Clone, PartialEq)]
pub struct XlsWorkbook {
    /// The sheets of it, in the order the file holds them.
    pub sheets: Vec<XlsSheet>,
    /// Whether the dates are counted in the **1904** system.
    pub date_1904: bool,
    /// The **strings** of the shared table that were not read: a table
    /// that was split across records is not read whole.
    pub unread_strings: u64,
}

/// The **number** at that place, in two bytes.
fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    let chunk = bytes.get(at..at + 2)?;
    Some(u16::from_le_bytes([chunk[0], chunk[1]]))
}

/// The **number** at that place, in four bytes.
fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let chunk = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
}

/// The **number** at that place, in eight bytes.
fn read_f64(bytes: &[u8], at: usize) -> Option<f64> {
    let chunk = bytes.get(at..at + 8)?;
    let mut value = [0u8; 8];
    value.copy_from_slice(chunk);
    Some(f64::from_le_bytes(value))
}

/// A **string** of BIFF8: its characters, and where it ends.
///
/// A string is the **number** of its characters, the **way** they are
/// written — narrow or wide, and whether the string carries rich text
/// or a phonetic guide — and the characters themselves.
fn string_of(data: &[u8], at: usize) -> Option<(String, usize)> {
    let count = read_u16(data, at)? as usize;
    let flags = *data.get(at + 2)?;
    let wide = flags & 0x01 != 0;
    let rich = flags & 0x08 != 0;
    let phonetic = flags & 0x04 != 0;
    let mut cursor = at + 3;
    let runs = if rich {
        let runs = read_u16(data, cursor)? as usize;
        cursor += 2;
        runs
    } else {
        0
    };
    let guide = if phonetic {
        let guide = read_u32(data, cursor)? as usize;
        cursor += 4;
        guide
    } else {
        0
    };
    let mut text = String::new();
    for _ in 0..count {
        if wide {
            let unit = read_u16(data, cursor)?;
            cursor += 2;
            text.push(char::from_u32(unit as u32).unwrap_or('\u{fffd}'));
        } else {
            let byte = *data.get(cursor)?;
            cursor += 1;
            text.push(byte as char);
        }
    }
    cursor += runs * 4 + guide;
    Some((text, cursor))
}

/// The **number** of an **RK** cell: the small way a file writes a
/// number down.
///
/// The low bit says that the number is a hundredth of the number that
/// is written, and the next bit says that the number is a whole one
/// and not the top of a double.
fn rk_value(rk: u32) -> f64 {
    let hundredth = rk & 1 != 0;
    let whole = rk & 2 != 0;
    let value = if whole {
        // The whole number is **thirty bits** of the record, and it is
        // signed: the sign is kept when the bits are moved.
        let raw = (rk >> 2) as i32;
        ((raw << 2) >> 2) as f64
    } else {
        f64::from_bits(((rk as u64) & 0xFFFF_FFFC) << 32)
    };
    if hundredth { value / 100.0 } else { value }
}

/// The **error** of a cell, from the number the file writes.
fn error_of(number: u8) -> Value {
    let message = match number {
        0x00 => "#NULL!",
        0x07 => "#DIV/0!",
        0x0F => "#VALUE!",
        0x17 => "#REF!",
        0x1D => "#NAME?",
        0x24 => "#NUM!",
        0x2A => "#N/A",
        _ => "#VALUE!",
    };
    Value::Error(message.to_string())
}

/// One **record** of the stream: its id and its bytes.
struct Record<'a> {
    id: u16,
    data: &'a [u8],
}

/// The **records** of a stream: every one of them, in order.
fn records_of(bytes: &[u8]) -> Vec<Record<'_>> {
    let mut records = Vec::new();
    let mut at = 0usize;
    while at + 4 <= bytes.len() {
        let Some(id) = read_u16(bytes, at) else { break };
        let Some(length) = read_u16(bytes, at + 2) else { break };
        let start = at + 4;
        let end = match start.checked_add(length as usize) {
            Some(end) if end <= bytes.len() => end,
            // A record that does not fit the stream is not read: the
            // stream is hostile and the reader stops there.
            _ => break,
        };
        records.push(Record { id, data: &bytes[start..end] });
        at = end;
    }
    records
}

/// Read the **stream** of a legacy workbook: its sheets and their
/// values.
///
/// The stream is read twice: once for the **globals** of the workbook
/// — the names of the sheets, the shared strings and the date system —
/// and once for the **sheets** themselves.
pub fn read_stream(bytes: &[u8]) -> Result<XlsWorkbook, String> {
    let records = records_of(bytes);
    // The **globals**: the names of the sheets, the shared strings and
    // the date system.
    let mut names: Vec<String> = Vec::new();
    let mut shared: Vec<String> = Vec::new();
    let mut date_1904 = false;
    let mut unread_strings = 0u64;
    let mut in_globals = false;
    for record in &records {
        match record.id {
            record::BOF => {
                let kind = read_u16(record.data, 0).unwrap_or(0);
                let version = read_u16(record.data, 2).unwrap_or(0x0600);
                if version < 0x0600 {
                    return Err(
                        "the file is a workbook of Excel 5.0 or 95, and this reader reads the newer ones"
                            .to_string(),
                    );
                }
                in_globals = kind == substream::GLOBALS;
            }
            record::EOF => in_globals = false,
            _ if in_globals => match record.id {
                record::BOUNDSHEET => {
                    let Some((name, _)) = string_of(record.data, 6) else { continue };
                    names.push(name);
                }
                record::SST => {
                    let (strings, unread) = read_shared_strings(record.data);
                    shared = strings;
                    unread_strings += unread;
                }
                record::DATEMODE => {
                    date_1904 = read_u16(record.data, 0).unwrap_or(0) == 1;
                }
                record::CONTINUE => {
                    // A **shared table** that was split across records
                    // is not read whole: the strings that follow the
                    // split are not read, and the count says how many
                    // were left out.
                    unread_strings += 1;
                }
                _ => {}
            },
            _ => {}
        }
    }
    // The **sheets**: every worksheet substream, in the order of the
    // file, with the names the globals gave.
    let mut sheets: Vec<XlsSheet> = Vec::new();
    let mut index = 0usize;
    let mut in_sheet = false;
    let mut pending: Option<(u32, u32)> = None;
    for record in &records {
        match record.id {
            record::BOF => {
                let kind = read_u16(record.data, 0).unwrap_or(0);
                in_sheet = kind == substream::WORKSHEET;
                if in_sheet {
                    let name = names.get(index).cloned().unwrap_or_else(|| format!("Sheet{}", index + 1));
                    sheets.push(XlsSheet { name, cells: Vec::new() });
                    index += 1;
                }
            }
            record::EOF => {
                in_sheet = false;
                pending = None;
            }
            _ if in_sheet => {
                let Some(sheet) = sheets.last_mut() else { continue };
                if sheet.cells.len() >= MAX_XLS_CELLS {
                    continue;
                }
                match record.id {
                    record::LABELSST => {
                        let Some((row, col, at)) = cell_at(record.data) else { continue };
                        let index = read_u32(record.data, at).unwrap_or(0) as usize;
                        let value = shared.get(index).cloned().map(Value::Text).unwrap_or(Value::Empty);
                        sheet.cells.push(XlsCell { row, col, value });
                    }
                    record::NUMBER => {
                        let Some((row, col, at)) = cell_at(record.data) else { continue };
                        let value = read_f64(record.data, at).unwrap_or(0.0);
                        sheet.cells.push(XlsCell { row, col, value: Value::Number(value) });
                    }
                    record::RK => {
                        let Some((row, col, at)) = cell_at(record.data) else { continue };
                        let value = read_u32(record.data, at).map(rk_value).unwrap_or(0.0);
                        sheet.cells.push(XlsCell { row, col, value: Value::Number(value) });
                    }
                    record::MULRK => {
                        let Some((row, first, _)) = cell_at(record.data) else { continue };
                        let Some(last) = read_u16(record.data, record.data.len().saturating_sub(2)) else {
                            continue;
                        };
                        let last = last as u32;
                        for col in first..=last {
                            let at = 4 + (col - first) as usize * 6 + 2;
                            let Some(value) = read_u32(record.data, at).map(rk_value) else { continue };
                            sheet.cells.push(XlsCell { row, col, value: Value::Number(value) });
                        }
                    }
                    record::BOOLERR => {
                        let Some((row, col, at)) = cell_at(record.data) else { continue };
                        let number = *record.data.get(at).unwrap_or(&0);
                        let kind = *record.data.get(at + 1).unwrap_or(&1);
                        let value = match kind {
                            0 => Value::Bool(number != 0),
                            _ => error_of(number),
                        };
                        sheet.cells.push(XlsCell { row, col, value });
                    }
                    record::FORMULA => {
                        let Some((row, col, at)) = cell_at(record.data) else { continue };
                        // The **result** of the formula: a double, or a
                        // string, a boolean or an error that the record
                        // after it holds.
                        // The **first two bytes** of the result say
                        // that it is not a number: the result of the
                        // formula is a string, a boolean or an error,
                        // and the record after it holds it.
                        let special = read_u16(record.data, at) == Some(0xFFFF);
                        if special {
                            pending = Some((row, col));
                            continue;
                        }
                        let value = read_f64(record.data, at).unwrap_or(0.0);
                        sheet.cells.push(XlsCell { row, col, value: Value::Number(value) });
                    }
                    record::STRING => {
                        // The **string** a formula kept.
                        let Some((row, col)) = pending else { continue };
                        let Some((text, _)) = string_of(record.data, 0) else { continue };
                        sheet.cells.push(XlsCell { row, col, value: Value::Text(text) });
                        pending = None;
                    }
                    _ => {
                        // A **boolean** or an **error** a formula kept:
                        // the record after the formula holds them in
                        // its first two bytes.
                        if let Some((row, col)) = pending {
                            let number = *record.data.first().unwrap_or(&0);
                            let kind = *record.data.get(1).unwrap_or(&1);
                            let value = match kind {
                                0 => Value::Bool(number != 0),
                                _ => error_of(number),
                            };
                            sheet.cells.push(XlsCell { row, col, value });
                            pending = None;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok(XlsWorkbook { sheets, date_1904, unread_strings })
}

/// The **row** and the **column** of a cell record, and where its
/// value begins.
fn cell_at(data: &[u8]) -> Option<(u32, u32, usize)> {
    let row = read_u16(data, 0)? as u32;
    let col = read_u16(data, 2)? as u32;
    Some((row, col, 6))
}

/// The **strings** of the shared table: the strings of the cells of
/// the workbook, and how many were not read.
fn read_shared_strings(data: &[u8]) -> (Vec<String>, u64) {
    let mut strings = Vec::new();
    let mut unread = 0u64;
    // The first four bytes are the count of the table and the count of
    // the strings that are in it.
    let mut at = 8usize;
    while at + 3 <= data.len() {
        let Some((text, end)) = string_of(data, at) else {
            unread += 1;
            break;
        };
        strings.push(text);
        at = end;
    }
    (strings, unread)
}

/// Read the **file** of a legacy workbook: the compound file and the
/// stream of it.
pub fn read_file(bytes: &[u8]) -> Result<XlsWorkbook, String> {
    let compound = craftkit_xlsx::cfb::Compound::open(bytes)
        .map_err(|error| format!("the file is not a legacy workbook: {}", error.message))?;
    let mut stream = None;
    for name in STREAMS {
        match compound.read(name) {
            Ok(Some(bytes)) => {
                stream = Some(bytes);
                break;
            }
            Ok(None) => continue,
            Err(error) => {
                return Err(format!("the legacy workbook could not be read: {}", error.message));
            }
        }
    }
    let Some(stream) = stream else {
        return Err("the file is not a legacy workbook: it holds no workbook".to_string());
    };
    read_stream(&stream)
}

commands! {
    /// **Read** a **legacy workbook**: the file of the old format, with
    /// its sheets and their values.
    ///
    /// The file is a **compound file**, and the values of the sheets are
    /// read from the records of it. The **formulas** of the file are not
    /// read — the tree's formula language is its own — and a formula
    /// keeps the **result** the file saved for it.
    ///
    /// A file that is not a legacy workbook is refused by name.
    grid.import.xls {
        area: "grid",
        layer: "grid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The file to read.
            path: Text,
            /// What to call the workbook. Without it, the name of the
            /// file.
            name: Option<Text>,
        },
        run: {
            let id = "grid.import.xls".to_string();
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed { id: id.clone(), message: "a file has a path".to_string() });
            }
            // The **bytes** are bounded before the file is read.
            let bytes = craftkit_sdk::files::read_bounded(std::path::Path::new(&path), MAX_XLS_BYTES)
                .map_err(|message| {
                    EngineError::Failed { id: id.clone(), message: format!("the file cannot be read: {message}") }
                })?;
            let workbook = read_file(&bytes)
                .map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            if workbook.sheets.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the file holds no sheet".to_string(),
                });
            }
            // The **name** of the workbook: the name of the file, unless
            // the caller names it.
            let name = match &self.name {
                Some(name) if !name.0.trim().is_empty() => name.0.trim().to_string(),
                _ => std::path::Path::new(&path)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
                    .unwrap_or_else(|| "the workbook".to_string()),
            };
            if let Some(reason) = crate::sheetnames::why_not(&name, None) {
                return Err(EngineError::Failed { id: id.clone(), message: reason });
            }
            // The **system** the file's numbers are counted in.
            let system = match workbook.date_1904 {
                true => crate::dates::System::Y1904,
                false => crate::dates::System::Y1900,
            };
            let workbook_id = session.document_mut()?.add_node_with_under(
                None,
                name.clone(),
                "grid.workbook",
                None,
                json!({
                    "date_system": system.name(),
                    "custom_lists": Vec::<String>::new(),
                    "styles": Vec::<String>::new(),
                    "properties": json!({}),
                    "theme": json!({}),
                    "calculation": json!({}),
                    "objects": "",
                    "protection": json!({ "structure": false }),
                }),
            );
            // The **sheets**: one for each sheet of the file, in the
            // order the file holds them.
            let mut filled = 0u64;
            for sheet in &workbook.sheets {
                if let Some(reason) = crate::sheetnames::why_not(&sheet.name, None) {
                    return Err(EngineError::Failed { id: id.clone(), message: reason });
                }
                let mut cells = craftkit_sdk::serde_json::Map::new();
                for cell in &sheet.cells {
                    let address = CellRef { col: cell.col, row: cell.row }.to_text();
                    let mut entry = craftkit_sdk::serde_json::Map::new();
                    entry.insert("value".to_string(), cell.value.to_json());
                    cells.insert(address, craftkit_sdk::serde_json::Value::Object(entry));
                    filled += 1;
                }
                let data = json!({
                    "cells": craftkit_sdk::serde_json::Value::Object(cells),
                    "view": crate::view::SheetView::default().to_json(),
                    "zoom": 100,
                });
                session.document_mut()?.add_node_with_under(
                    Some(workbook_id),
                    sheet.name.clone(),
                    "grid.sheet",
                    None,
                    data,
                );
            }
            Ok(Outcome::changed(format!("the workbook `{name}` is read from {path}")).with_data(json!({
                "id": workbook_id,
                "name": name,
                "sheets": workbook.sheets.len(),
                "cells": filled,
                "unread_strings": workbook.unread_strings,
            })))

        }
    }
}

/// The most bytes of a legacy workbook that are read.
const MAX_XLS_BYTES: u64 = 512 * 1024 * 1024;
