//! The **OpenDocument workbook**: the office spreadsheet, read as a
//! workbook.
//!
//! The file in these tests is written by hand: a package with a
//! `content.xml` in it, and the XML put together part by part.

use craftkit_ods::{MAX_CELLS, MAX_CONTENT_BYTES, read};

/// A **workbook**: a package with a spreadsheet in it.
fn a_workbook(content: &str) -> Vec<u8> {
    a_package(&[
        ("mimetype", b"application/vnd.oasis.opendocument.spreadsheet"),
        ("content.xml", content.as_bytes()),
    ])
}

/// **The values of an OpenDocument workbook are read.**
#[test]
fn the_values_of_an_opendocument_workbook_are_read() {
    let content = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "<office:document-content",
        " xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\"",
        " xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\"",
        " xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\">",
        "<office:body><office:spreadsheet>",
        "<table:table table:name=\"Sheet1\">",
        "<table:table-row>",
        "<table:table-cell office:value-type=\"float\" office:value=\"3.5\"><text:p>3.5</text:p></table:table-cell>",
        "<table:table-cell office:value-type=\"string\"><text:p>kept</text:p></table:table-cell>",
        "<table:table-cell office:value-type=\"boolean\" office:boolean-value=\"true\"><text:p>TRUE</text:p></table:table-cell>",
        "<table:table-cell office:value-type=\"date\" office:date-value=\"2024-01-31\"><text:p>31/01/2024</text:p></table:table-cell>",
        "</table:table-row>",
        "<table:table-row>",
        "<table:table-cell table:number-columns-repeated=\"2\" office:value-type=\"float\" office:value=\"7\"/>",
        "</table:table-row>",
        "</table:table>",
        "</office:spreadsheet></office:body></office:document-content>"
    );
    let book = read(&a_workbook(content)).expect("the workbook is read");
    assert_eq!(book.sheets.len(), 1, "one sheet is read: {book:?}");
    let sheet = &book.sheets[0];
    assert_eq!(sheet.name, "Sheet1", "the sheet is named as the file names it");
    assert_eq!(sheet.cells.len(), 6, "every cell is read: {sheet:?}");
    assert_eq!(sheet.cells[0].value, craftkit_ods::Value::Number(3.5));
    assert_eq!(sheet.cells[1].value, craftkit_ods::Value::Text("kept".to_string()));
    assert_eq!(sheet.cells[2].value, craftkit_ods::Value::Bool(true));
    assert_eq!(sheet.cells[3].value, craftkit_ods::Value::Date("2024-01-31".to_string()));
    // The **repeated** cell stands in two columns.
    assert_eq!(sheet.cells[4].column, 0);
    assert_eq!(sheet.cells[4].row, 1);
    assert_eq!(sheet.cells[4].value, craftkit_ods::Value::Number(7.0));
    assert_eq!(sheet.cells[5].column, 1);
}

/// **A file that is not an OpenDocument workbook is refused.**
#[test]
fn a_file_that_is_not_an_opendocument_workbook_is_refused() {
    let failure = read(b"not a workbook at all").expect_err("the file is refused");
    assert!(format!("{failure}").contains("could not be read"), "{failure}");
    // A **package** that holds no spreadsheet is refused by name.
    let package = a_package(&[("content.xml", b"<office:document-content/>".as_slice())]);
    let failure = read(&package).expect_err("the package is refused");
    assert!(format!("{failure}").contains("spreadsheet"), "{failure}");
}

/// **The cells of an OpenDocument workbook are read within the tree's
/// own bounds.**
#[test]
fn the_cells_of_an_opendocument_workbook_are_read_within_the_bounds() {
    let content = concat!(
        "<office:document-content",
        " xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\"",
        " xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\">",
        "<office:body><office:spreadsheet>",
        "<table:table table:name=\"Sheet1\"><table:table-row>",
        "<table:table-cell office:value-type=\"float\" office:value=\"1\"/>",
        "</table:table-row></table:table>",
        "</office:spreadsheet></office:body></office:document-content>"
    );
    let package = a_workbook(content);
    let book = read(&package).expect("the workbook is read");
    let cells = book.sheets.iter().map(|sheet| sheet.cells.len()).sum::<usize>();
    assert!(cells <= MAX_CELLS, "{cells} cells are read within the bound");
    let held = package.len() as u64;
    assert!(held <= MAX_CONTENT_BYTES, "{held} bytes are read within the bound of the part");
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
