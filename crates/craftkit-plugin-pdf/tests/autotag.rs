//! A document can be **auto-tagged**, and the structure tree written is
//! the tree the battery reads.
//!
//! A tagged figure reads as tagged, and a document that cannot be
//! tagged is refused.

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Ecosystem, Session};

/// The battery's **anchor**: the one name that keeps its commands
/// linked into the program.
#[allow(dead_code)]
static ANCHOR: craftkit_sdk::PluginAnchor = craftkit_plugin_pdf::CRAFTKIT_PLUGIN_ANCHOR;

/// The ecosystem of the pdf battery.
fn ecosystem() -> Ecosystem {
    Ecosystem::from_inventory().expect("the ecosystem is built")
}

/// A session over the battery's own contributions.
fn a_session() -> Session {
    let ecosystem = ecosystem();
    Session::with_formats(
        ecosystem.commands,
        ecosystem.kinds,
        ecosystem.formats,
        ecosystem.migrations,
        ecosystem.evaluators,
    )
}

/// A **directory** of this test's own, so that the files do not mix.
fn directory(name: &str) -> String {
    let path = craftkit_scratch::dir(&format!("craftkit-v2-autotag-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A file with **one page** that says something and draws a picture.
fn a_file() -> Vec<u8> {
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    let content = "BT /F1 24 Tf 72 720 Td (PAGE ONE) Tj ET";
    for (number, body) in [
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> /XObject << /Im1 7 0 R >> >> >>"
                .to_string(),
        ),
        (4, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len())),
        (5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string()),
        (
            7,
            "<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceGray \
             /BitsPerComponent 8 /Length 4 >>"
                .to_string(),
        ),
    ] {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    // The **picture**: two by two, in gray.
    offsets.push(file.len());
    file.extend_from_slice(
        b"6 0 obj\n<< /Type /XObject /Subtype /Image /Width 2 /Height 2 \
          /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 4 >>\nstream\n",
    );
    file.extend_from_slice(&[0x00; 4]);
    file.extend_from_slice(b"\nendstream\nendobj\n");
    let table_at = file.len();
    file.extend_from_slice(b"xref\n0 8\n");
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(b"trailer\n<< /Size 8 /Root 1 0 R >>\nstartxref\n");
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    file
}

/// Load the file into the document, and give the **directory** it is in.
fn a_document(session: &mut Session, name: &str) -> String {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file()).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    directory
}

/// The structure tree the battery reads.
fn structure_of(session: &mut Session) -> Json {
    let outcome = session.execute("pdf.structure.read", &json!({})).expect("the structure is read");
    outcome.data["structure"].clone()
}

/// The structure tree written is the tree the battery reads.
#[test]
fn the_structure_tree_written_is_the_tree_the_battery_reads() {
    let mut session = a_session();
    let _directory = a_document(&mut session, "written");
    let outcome = session.execute("pdf.autotag", &json!({})).expect("the document is tagged");
    assert_eq!(outcome.data["pages"], json!(1), "one page is tagged: {outcome:?}");
    let read = session.execute("pdf.structure.read", &json!({})).expect("the structure is read");
    assert_eq!(read.data["tagged"], json!(true), "and the document is tagged: {read:?}");
    let structure = structure_of(&mut session);
    assert_eq!(structure["kind"], json!("Document"), "and the tree is the document: {structure}");
    let parts = structure["children"].as_array().expect("the parts are there");
    assert_eq!(parts.len(), 1, "with one part: {structure}");
    assert_eq!(parts[0]["kind"], json!("Part"), "and it is a part: {structure}");
}

/// A tagged figure reads as tagged.
#[test]
fn a_tagged_figure_reads_as_tagged() {
    let mut session = a_session();
    let _directory = a_document(&mut session, "figure");
    let outcome = session.execute("pdf.autotag", &json!({})).expect("the document is tagged");
    assert_eq!(outcome.data["figures"], json!(1), "one figure is tagged: {outcome:?}");
    let structure = structure_of(&mut session);
    let parts = structure["children"].as_array().expect("the parts are there");
    let children = parts[0]["children"].as_array().expect("the elements are there");
    let figures: Vec<&Json> = children.iter().filter(|child| child["kind"] == json!("Figure")).collect();
    assert_eq!(figures.len(), 1, "and the picture reads as a figure: {structure}");
}

/// A document that cannot be tagged is refused, and not left untagged.
#[test]
fn a_document_that_cannot_be_tagged_is_refused() {
    let mut session = a_session();
    // A file with **no pages**.
    let directory = directory("nopages");
    let path = format!("{directory}/file.pdf");
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    for (number, body) in [
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [] /Count 0 >>".to_string()),
    ] {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let table_at = file.len();
    file.extend_from_slice(b"xref\n0 3\n");
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(b"trailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n");
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    std::fs::write(&path, file).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    let outcome = session.execute("pdf.autotag", &json!({}));
    assert!(outcome.is_err(), "the document is refused: {outcome:?}");
    let read = session.execute("pdf.structure.read", &json!({})).expect("the structure is read");
    assert_eq!(read.data["tagged"], json!(false), "and it is left untagged: {read:?}");
}
