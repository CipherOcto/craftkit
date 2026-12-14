//! The **OpenDocument workbook**: the office spreadsheet, read into the
//! tree's sheets.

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

/// A **file** in the scratch, with the bytes given to it.
fn a_file(bytes: Vec<u8>, name: &str) -> String {
    let path = craftkit_scratch::file(name).expect("the scratch is made");
    std::fs::write(&path, bytes).expect("the file is written");
    path.to_string_lossy().to_string()
}

/// **An OpenDocument workbook is read, and its sheets hold their
/// values.**
#[test]
fn an_opendocument_workbook_is_read() {
    let mut session = session();
    let path = a_file(a_workbook(), "craftkit-v2-grid-office.ods");
    let outcome = session.execute("grid.import.ods", &json!({ "path": path })).expect("the workbook is read");
    assert_eq!(outcome.data["sheets"].as_u64(), Some(1), "one sheet is read: {outcome:?}");
    assert_eq!(outcome.data["cells"].as_u64(), Some(3), "and its cells: {outcome:?}");
    let workbook = outcome.data["id"].as_u64().expect("the workbook has an id");
    let sheet = session.document().node(workbook).expect("the workbook is there").children[0].id;
    let node = session.document().node(sheet).expect("the sheet is there");
    assert_eq!(node.name, "Sheet1", "the sheet is named as the file names it");
    let cells = node.data["cells"].as_object().expect("the cells are there");
    assert_eq!(cells["A1"]["value"], json!(3.5), "the number is read");
    assert_eq!(cells["B1"]["value"], json!("kept"), "the text is read");
    assert_eq!(cells["C1"]["value"], json!(true), "the boolean is read");
}

/// **A file that is not an OpenDocument workbook is refused by name.**
#[test]
fn a_file_that_is_not_an_opendocument_workbook_is_refused() {
    let mut session = session();
    let path = a_file(b"not a workbook at all".to_vec(), "craftkit-v2-grid-not-office.ods");
    let failure =
        session.execute("grid.import.ods", &json!({ "path": path })).expect_err("the file is refused");
    let message = failure.to_string();
    assert!(message.contains("OpenDocument workbook"), "the refusal says what the file is not: {message}");
}

/// A **workbook**: a package with a spreadsheet in it.
fn a_workbook() -> Vec<u8> {
    let content = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "<office:document-content",
        " xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\"",
        " xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\"",
        " xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\">",
        "<office:body><office:spreadsheet>",
        "<table:table table:name=\"Sheet1\"><table:table-row>",
        "<table:table-cell office:value-type=\"float\" office:value=\"3.5\"><text:p>3.5</text:p></table:table-cell>",
        "<table:table-cell office:value-type=\"string\"><text:p>kept</text:p></table:table-cell>",
        "<table:table-cell office:value-type=\"boolean\" office:boolean-value=\"true\"><text:p>TRUE</text:p></table:table-cell>",
        "</table:table-row></table:table>",
        "</office:spreadsheet></office:body></office:document-content>"
    );
    a_package(&[
        ("mimetype", b"application/vnd.oasis.opendocument.spreadsheet".as_slice()),
        ("content.xml", content.as_bytes()),
    ])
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
