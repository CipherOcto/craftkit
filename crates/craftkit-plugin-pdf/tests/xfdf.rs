//! The **XFDF** the battery writes carries the comments as well as the
//! field values.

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

/// A directory of this test's own, so that the files do not mix.
fn directory(name: &str) -> String {
    let path = craftkit_scratch::dir(&format!("craftkit-v2-pdfxfdf-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A **file** of the objects given.
fn a_file(objects: &[(u32, String)]) -> Vec<u8> {
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    for (number, body) in objects {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let table_at = file.len();
    let size = objects.iter().map(|(number, _)| *number).max().unwrap_or(0) as usize + 1;
    file.extend_from_slice(format!("xref\n0 {size}\n").as_bytes());
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for number in 1..size {
        let offset = objects.iter().position(|(held, _)| *held == number as u32).map(|at| offsets[at]);
        match offset {
            Some(offset) => file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes()),
            None => file.extend_from_slice(b"0000000000 65535 f\r\n"),
        }
    }
    file.extend_from_slice(b"trailer\n<< /Size ");
    file.extend_from_slice(size.to_string().as_bytes());
    file.extend_from_slice(b" /Root 1 0 R >>\nstartxref\n");
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    file
}

/// A file of **one page**, with a **field** on it and a **note**.
fn a_file_with_a_field_and_a_note() -> Vec<u8> {
    a_file(&[
        (
            1,
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] >> >>".to_string(),
        ),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Annots [4 0 R 5 0 R] >>"
                .to_string(),
        ),
        (
            4,
            "<< /Type /Annot /Subtype /Text /Rect [100 700 120 720] /Contents (the first note) /T (the reader) /NM (note-1) /P 3 0 R /F 4 >>"
                .to_string(),
        ),
        (
            5,
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (who) /V (me) /Rect [10 10 110 40] /P 3 0 R >>"
                .to_string(),
        ),
    ])
}

/// Load a file into the document.
fn load(session: &mut Session, name: &str, file: Vec<u8>) -> String {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, file).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    directory
}

/// The **comments** of the document, as the command reads them.
fn comments(session: &mut Session) -> Vec<Json> {
    let outcome = session.execute("pdf.comment.read", &json!({})).expect("the comments are read");
    outcome.data["comments"].as_array().expect("the comments are a list").clone()
}

/// The XFDF the battery writes carries the **comments** as well as the
/// field values.
#[test]
fn the_xfdf_carries_the_comments_as_well_as_the_field_values() {
    let mut session = a_session();
    let directory = load(&mut session, "written", a_file_with_a_field_and_a_note());
    let path = format!("{directory}/data.xfdf");
    let outcome =
        session.execute("pdf.form.data.export", &json!({ "path": path })).expect("the data is written");
    assert_eq!(outcome.data["comments"], json!(1), "and the answer says how many comments went in");
    let text = std::fs::read_to_string(&path).expect("the file is read");
    assert!(text.contains("<fields>"), "and the file carries the fields");
    assert!(text.contains("<value>me</value>"), "and the value of the field");
    assert!(text.contains("<annots>"), "and the file carries the comments");
    assert!(text.contains("<contents>the first note</contents>"), "and what the note says");
    assert!(text.contains("page=\"0\""), "and the page it is on");
    assert!(text.contains("title=\"the reader\""), "and who wrote it");
}

/// The comments of the file are read **back** into the document.
#[test]
fn the_comments_of_the_file_are_read_back_into_the_document() {
    let mut session = a_session();
    let directory = load(&mut session, "read", a_file_with_a_field_and_a_note());
    let path = format!("{directory}/data.xfdf");
    session.execute("pdf.form.data.export", &json!({ "path": path })).expect("the data is written");
    // Another document: the one the file is read into.
    let mut other = a_session();
    load(&mut other, "into", a_file_with_a_field_and_a_note());
    let before = comments(&mut other).len();
    let outcome = other.execute("pdf.form.data.import", &json!({ "path": path })).expect("the data is read");
    assert_eq!(outcome.data["comments"], json!(1), "and the answer says how many comments were written");
    let read = comments(&mut other);
    assert_eq!(read.len(), before + 1, "and the document has one more comment");
    let note = read
        .into_iter()
        .find(|comment| comment["contents"] == json!("the first note"))
        .expect("the note is there");
    assert_eq!(note["author"], json!("the reader"), "and it says who wrote it");
}

/// A file with **no comments** carries none.
#[test]
fn a_file_with_no_comments_carries_none() {
    let mut session = a_session();
    let directory = load(&mut session, "none", a_file_with_a_field_and_a_note());
    let path = format!("{directory}/data.xfdf");
    session
        .execute("pdf.form.data.export", &json!({ "path": path, "format": "csv" }))
        .expect("the data is written");
    let text = std::fs::read_to_string(&path).expect("the file is read");
    assert!(!text.contains("<annots>"), "and the file carries no comments");
    assert!(text.contains("who"), "and it carries the values of the fields");
}
