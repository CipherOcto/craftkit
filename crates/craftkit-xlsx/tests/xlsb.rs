//! The **binary workbook**: the file whose parts are records, read as a
//! workbook.
//!
//! The file in these tests is written by hand: a package with the
//! parts of a binary workbook in it, and the records of those parts put
//! together byte by byte.

use craftkit_xlsx::{MAX_XLSB_CELLS, read_xlsb};

/// The **records** of the binary workbook that these tests write.
mod record {
    pub const ROW_HEADER: u16 = 0;
    pub const CELL_RK: u16 = 2;
    pub const CELL_ERROR: u16 = 3;
    pub const CELL_BOOL: u16 = 4;
    pub const CELL_REAL: u16 = 5;
    pub const CELL_TEXT: u16 = 6;
    pub const CELL_SHARED: u16 = 7;
    pub const SHARED_ITEM: u16 = 19;
    pub const WORKBOOK_PROPERTIES: u16 = 153;
    pub const SHEET: u16 = 156;
    pub const BEGIN_SHARED: u16 = 159;
    pub const END_SHARED: u16 = 160;
    pub const BEGIN_BOOK: u16 = 131;
    pub const END_BOOK: u16 = 132;
    pub const BEGIN_SHEET: u16 = 129;
    pub const END_SHEET: u16 = 130;
}

/// **The values of a binary workbook are read.**
#[test]
fn the_values_of_a_binary_workbook_are_read() {
    let file = a_workbook();
    let book = read_xlsb(&file).expect("the workbook is read");
    assert_eq!(book.sheets.len(), 1, "one sheet is read: {book:?}");
    let sheet = &book.sheets[0];
    assert_eq!(sheet.name, "Sheet1", "the sheet is named as the file names it");
    assert_eq!(sheet.state, craftkit_xlsx::xlsb::State::Visible, "the sheet is shown");
    assert!(book.date_1904, "the file says its dates are counted in the 1904 system");

    assert_eq!(sheet.cells.len(), 6, "every cell is read: {sheet:?}");
    // The **number** of the first row.
    assert_eq!(sheet.cells[0].column, 0);
    assert_eq!(sheet.cells[0].row, 0);
    assert_eq!(sheet.cells[0].value, craftkit_xlsx::Value::Number(2.5));
    // The **number** in the RK way.
    assert_eq!(sheet.cells[1].value, craftkit_xlsx::Value::Number(7.0));
    // The **text** of the shared table.
    assert_eq!(sheet.cells[2].value, craftkit_xlsx::Value::Text("hello".to_string()));
    // The **boolean**.
    assert_eq!(sheet.cells[3].value, craftkit_xlsx::Value::Bool(true));
    // The **error**.
    assert_eq!(sheet.cells[4].value, craftkit_xlsx::Value::Error("#DIV/0!".to_string()));
    // The **text** the cell holds itself, in the second row.
    assert_eq!(sheet.cells[5].row, 1);
    assert_eq!(sheet.cells[5].value, craftkit_xlsx::Value::Text("inline".to_string()));
}

/// **A file that is not a binary workbook is refused.**
#[test]
fn a_file_that_is_not_a_binary_workbook_is_refused() {
    let failure = read_xlsb(b"not a workbook at all").expect_err("the file is refused");
    assert!(format!("{failure}").contains("could not be read"), "{failure}");
    // A **package** that holds no workbook part is refused by name.
    let package = a_package(&[("xl/workbook.xml", b"<workbook/>".as_slice())]);
    let failure = read_xlsb(&package).expect_err("the package is refused");
    assert!(format!("{failure}").contains("binary workbook"), "{failure}");
}

/// **The cells of a binary workbook are read within the tree's own
/// bounds.**
#[test]
fn the_cells_of_a_binary_workbook_are_read_within_the_bounds() {
    let file = a_workbook();
    let book = read_xlsb(&file).expect("the workbook is read");
    let cells = book.sheets.iter().map(|sheet| sheet.cells.len()).sum::<usize>();
    assert!(cells <= MAX_XLSB_CELLS, "{cells} cells are read within the bound");
}

/// A **workbook**: a package with the parts of a binary workbook in it.
fn a_workbook() -> Vec<u8> {
    let mut book: Vec<u8> = Vec::new();
    book.extend(record(record::BEGIN_BOOK, &[]));
    // The **properties** of the workbook: the first byte holds the date
    // system.
    let mut properties = vec![0x01u8, 0x00, 0x00];
    properties.extend_from_slice(&0u32.to_le_bytes());
    properties.extend(a_wide(""));
    book.extend(record(record::WORKBOOK_PROPERTIES, &properties));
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
    // The **first row** of the sheet.
    worksheet.extend(record(record::ROW_HEADER, &a_row(1)));
    worksheet.extend(record(record::CELL_REAL, &a_cell(0, &2.5f64.to_le_bytes())));
    worksheet.extend(record(record::CELL_RK, &a_cell(1, &((7u32 << 2) | 0x02).to_le_bytes())));
    worksheet.extend(record(record::CELL_SHARED, &a_cell(2, &0u32.to_le_bytes())));
    worksheet.extend(record(record::CELL_BOOL, &a_cell(3, &[1u8])));
    worksheet.extend(record(record::CELL_ERROR, &a_cell(4, &[0x07u8])));
    // The **second row** of the sheet.
    worksheet.extend(record(record::ROW_HEADER, &a_row(2)));
    let mut text = a_cell(0, &[]);
    text.extend(a_wide("inline"));
    worksheet.extend(record(record::CELL_TEXT, &text));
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
    // The **size**: seven bits in each byte, the high bit saying that
    // another byte follows.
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
