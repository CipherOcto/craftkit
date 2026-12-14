//! The **binary workbook**: the file whose parts are records, read into
//! the tree's sheets.

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_grid::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the grid battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A session over the battery's own contributions.
fn session() -> Session {
    let ecosystem = ecosystem();
    Session::with_formats(
        ecosystem.commands,
        ecosystem.kinds,
        ecosystem.formats,
        ecosystem.migrations,
        ecosystem.evaluators,
    )
}

/// The **records** of the binary workbook that this test writes.
mod record {
    pub const ROW_HEADER: u16 = 0;
    pub const CELL_RK: u16 = 2;
    pub const CELL_BOOL: u16 = 4;
    pub const CELL_REAL: u16 = 5;
    pub const CELL_SHARED: u16 = 7;
    pub const SHARED_ITEM: u16 = 19;
    pub const SHEET: u16 = 156;
    pub const BEGIN_SHARED: u16 = 159;
    pub const END_SHARED: u16 = 160;
    pub const BEGIN_BOOK: u16 = 131;
    pub const END_BOOK: u16 = 132;
    pub const BEGIN_SHEET: u16 = 129;
    pub const END_SHEET: u16 = 130;
}

/// A **file** in the scratch, with the bytes given to it.
fn a_file(bytes: Vec<u8>, name: &str) -> String {
    let path = craftkit_scratch::file(name).expect("the scratch is made");
    std::fs::write(&path, bytes).expect("the file is written");
    path.to_string_lossy().to_string()
}

/// **A binary workbook is read, and its sheets hold their values.**
#[test]
fn a_binary_workbook_is_read() {
    let mut session = session();
    let path = a_file(a_workbook(), "craftkit-v2-grid-binary.xlsb");
    let outcome =
        session.execute("grid.import.xlsb", &json!({ "path": path })).expect("the workbook is read");
    assert_eq!(outcome.data["sheets"].as_u64(), Some(1), "one sheet is read: {outcome:?}");
    assert_eq!(outcome.data["cells"].as_u64(), Some(4), "and its cells: {outcome:?}");
    let workbook = outcome.data["id"].as_u64().expect("the workbook has an id");
    let sheet = session.document().node(workbook).expect("the workbook is there").children[0].id;
    let node = session.document().node(sheet).expect("the sheet is there");
    assert_eq!(node.name, "Sheet1", "the sheet is named as the file names it");
    let cells = node.data["cells"].as_object().expect("the cells are there");
    assert_eq!(cells["A1"]["value"], json!(2.5), "the number is read");
    assert_eq!(cells["B1"]["value"], json!(7.0), "the number of the RK way is read");
    assert_eq!(cells["C1"]["value"], json!("hello"), "the text of the shared table is read");
    assert_eq!(cells["D1"]["value"], json!(true), "the boolean is read");
}

/// **A file that is not a binary workbook is refused by name.**
#[test]
fn a_file_that_is_not_a_binary_workbook_is_refused() {
    let mut session = session();
    let path = a_file(b"not a workbook at all".to_vec(), "craftkit-v2-grid-not-binary.xlsb");
    let failure =
        session.execute("grid.import.xlsb", &json!({ "path": path })).expect_err("the file is refused");
    let message = failure.to_string();
    assert!(message.contains("binary workbook"), "the refusal says what the file is not: {message}");
}

/// A **workbook**: a package with the parts of a binary workbook in it.
fn a_workbook() -> Vec<u8> {
    let mut book: Vec<u8> = Vec::new();
    book.extend(record(record::BEGIN_BOOK, &[]));
    // The **sheet**: its state, its id, the relationship that holds it
    // and its name.
    let mut sheet = Vec::new();
    sheet.extend_from_slice(&0u32.to_le_bytes());
    sheet.extend_from_slice(&1u32.to_le_bytes());
    sheet.extend(a_wide("rId1"));
    sheet.extend(a_wide("Sheet1"));
    book.extend(record(record::SHEET, &sheet));
    book.extend(record(record::END_BOOK, &[]));

    let mut strings: Vec<u8> = Vec::new();
    strings.extend(record(record::BEGIN_SHARED, &[]));
    let mut item = vec![0x00u8];
    item.extend(a_wide("hello"));
    strings.extend(record(record::SHARED_ITEM, &item));
    strings.extend(record(record::END_SHARED, &[]));

    let mut worksheet: Vec<u8> = Vec::new();
    worksheet.extend(record(record::BEGIN_SHEET, &[]));
    worksheet.extend(record(record::ROW_HEADER, &a_row(1)));
    worksheet.extend(record(record::CELL_REAL, &a_cell(0, &2.5f64.to_le_bytes())));
    worksheet.extend(record(record::CELL_RK, &a_cell(1, &((7u32 << 2) | 0x02).to_le_bytes())));
    worksheet.extend(record(record::CELL_SHARED, &a_cell(2, &0u32.to_le_bytes())));
    worksheet.extend(record(record::CELL_BOOL, &a_cell(3, &[1u8])));
    worksheet.extend(record(record::END_SHEET, &[]));

    a_package(&[
        ("xl/workbook.bin", book.as_slice()),
        ("xl/_rels/workbook.bin.rels", RELS.as_bytes()),
        ("xl/sharedStrings.bin", strings.as_slice()),
        ("xl/worksheets/sheet1.bin", worksheet.as_slice()),
    ])
}

/// The **relationships** of the workbook: the sheet's part.
const RELS: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
    "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    "<Relationship Id=\"rId1\"",
    " Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\"",
    " Target=\"worksheets/sheet1.bin\"/>",
    "</Relationships>"
);

/// A **row**: the row of the file, counted from one, and the rest of
/// the record.
fn a_row(index: u32) -> Vec<u8> {
    let mut bytes = index.to_le_bytes().to_vec();
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&0u16.to_le_bytes());
    bytes.extend_from_slice(&[0u8; 12]);
    bytes
}

/// A **cell**: the column it is in, the style it wears, and what it
/// holds.
fn a_cell(column: u32, value: &[u8]) -> Vec<u8> {
    let mut bytes = column.to_le_bytes().to_vec();
    bytes.extend_from_slice(&[0u8; 4]);
    bytes.extend_from_slice(value);
    bytes
}

/// A **text**: the number of its characters, and then the characters.
fn a_wide(text: &str) -> Vec<u8> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut bytes = (units.len() as u32).to_le_bytes().to_vec();
    for unit in units {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}

/// A **record**: what it is, how long it is, and what it holds.
fn record(kind: u16, payload: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    if kind < 0x80 {
        bytes.push(kind as u8);
    } else {
        bytes.push((kind as u8 & 0x7F) | 0x80);
        bytes.push((kind >> 7) as u8);
    }
    let mut size = payload.len();
    loop {
        let mut byte = (size & 0x7F) as u8;
        size >>= 7;
        if size > 0 {
            byte |= 0x80;
        }
        bytes.push(byte);
        if size == 0 {
            break;
        }
    }
    bytes.extend_from_slice(payload);
    bytes
}

/// A **package** of parts, written by hand.
fn a_package(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut directory: Vec<u8> = Vec::new();
    for (name, data) in parts {
        let name = name.as_bytes();
        let checksum = craftkit_zip::crc32(data);
        let offset = out.len() as u32;
        out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&checksum.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(data);
        directory.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        directory.extend_from_slice(&20u16.to_le_bytes());
        directory.extend_from_slice(&20u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&checksum.to_le_bytes());
        directory.extend_from_slice(&(data.len() as u32).to_le_bytes());
        directory.extend_from_slice(&(data.len() as u32).to_le_bytes());
        directory.extend_from_slice(&(name.len() as u16).to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u16.to_le_bytes());
        directory.extend_from_slice(&0u32.to_le_bytes());
        directory.extend_from_slice(&offset.to_le_bytes());
        directory.extend_from_slice(name);
    }
    let directory_at = out.len() as u32;
    out.extend_from_slice(&directory);
    out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(parts.len() as u16).to_le_bytes());
    out.extend_from_slice(&(parts.len() as u16).to_le_bytes());
    out.extend_from_slice(&(directory.len() as u32).to_le_bytes());
    out.extend_from_slice(&directory_at.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}
