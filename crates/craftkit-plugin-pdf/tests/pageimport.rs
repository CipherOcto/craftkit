//! The **pages of another document**: they can be put into this one, and
//! they are pages of this one afterwards.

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

/// A directory of this test's own, so that the files do not mix.
fn directory(name: &str) -> String {
    let path = craftkit_scratch::dir(&format!("craftkit-v2-pdfpageimport-{name}-{}", std::process::id()))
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

/// A file of **two pages**, of two different sizes.
fn two_pages() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_string()),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>".to_string()),
        (4, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>".to_string()),
    ])
}

/// A file of **two pages**, with the content of each of them.
fn two_pages_with_content() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>".to_string()),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R >>".to_string()),
        (4, "<< /Length 5 >>\nstream\nBT (one) Tj ET\nendstream".to_string()),
        (5, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Contents 6 0 R >>".to_string()),
        (6, "<< /Length 5 >>\nstream\nBT (two) Tj ET\nendstream".to_string()),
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

/// The **entries** of a node.
fn entries(session: &Session, node: u64) -> Vec<(String, Json)> {
    let data = &session.document().node(node).expect("the node is there").data;
    data.get("entries")
        .and_then(|list| list.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|entry| {
                    let pair = entry.as_array()?;
                    Some((pair.first()?.as_str()?.to_string(), pair.get(1)?.clone()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The **entry** of a node, if it has one.
fn entry(session: &Session, node: u64, key: &str) -> Option<Json> {
    entries(session, node).into_iter().find(|(name, _)| name == key).map(|(_, value)| value)
}

/// The **root** of the tree of pages: the node the catalog names.
fn root(session: &Session) -> u64 {
    let catalog = session
        .document()
        .walk()
        .find(|node| {
            entries(session, node.id)
                .iter()
                .any(|(key, value)| key == "Type" && value.as_str() == Some("Catalog"))
        })
        .expect("the catalog is there");
    let pages = entry(session, catalog.id, "Pages").expect("the catalog names the tree of pages");
    let number = pages["ref"][0].as_f64().expect("the reference is a number") as u64;
    session
        .document()
        .walk()
        .find(|node| node.data.get("object").and_then(|number| number.as_u64()) == Some(number))
        .expect("the root is there")
        .id
}

/// The **object numbers** the root's kids hold.
fn kids(session: &Session) -> Vec<u64> {
    entry(session, root(session), "Kids")
        .and_then(|kids| kids.as_array().cloned())
        .expect("the root holds kids")
        .iter()
        .filter_map(|kid| kid["ref"][0].as_f64().map(|number| number as u64))
        .collect()
}

/// The imported pages are **pages of this document**.
#[test]
fn the_imported_pages_are_pages_of_this_document() {
    let mut session = session();
    let directory = load(&mut session, "imported", two_pages());
    let other = format!("{directory}/other.pdf");
    std::fs::write(&other, two_pages_with_content()).expect("the other file is written");
    let into = format!("{directory}/imported");
    let outcome = session
        .execute("pdf.pages.import", &json!({ "path": other, "into": into, "pages": [1] }))
        .expect("the pages are imported");
    assert_eq!(outcome.data["pages"], json!(1), "and the answer says how many pages came in");
    let imported = outcome.data["imported"][0]["page"].as_u64().expect("the page is a node");
    // The **tree** holds the imported page.
    let kids = kids(&session);
    assert_eq!(kids.len(), 3, "and the document has three pages");
    assert_eq!(
        kids[2],
        outcome.data["imported"][0]["object"].as_u64().expect("the page has an object number"),
        "and the imported page is the third"
    );
    // The imported page is a **page**: it says so, and it has a box of
    // its own.
    assert_eq!(
        entry(&session, imported, "Type"),
        Some(Json::String("Page".to_string())),
        "and the imported page says what it is"
    );
    assert_eq!(
        entry(&session, imported, "MediaBox"),
        Some(json!([0.0, 0.0, 595.0, 842.0])),
        "and it keeps the box it had"
    );
    // Its **content** was copied: a stream of this document, with the
    // bytes of the other file.
    let content = entry(&session, imported, "Contents").expect("the imported page holds its content");
    let number = content["ref"][0].as_f64().expect("the reference is a number") as u64;
    let stream = session
        .document()
        .walk()
        .find(|node| node.data.get("object").and_then(|held| held.as_u64()) == Some(number))
        .expect("the stream is here");
    let path = stream.stream.clone().expect("the stream has bytes");
    assert!(path.contains("imported"), "and the bytes are in this document's own directory");
    assert!(
        std::fs::read_to_string(&path).expect("the bytes are read").contains("one"),
        "and they are the bytes of the page they came from"
    );
}

/// The pages of the other file are named by their **number**.
#[test]
fn the_pages_of_the_other_file_are_named_by_their_number() {
    let mut session = session();
    let directory = load(&mut session, "named", two_pages());
    let other = format!("{directory}/other.pdf");
    std::fs::write(&other, two_pages_with_content()).expect("the other file is written");
    let into = format!("{directory}/imported");
    let outcome = session
        .execute("pdf.pages.import", &json!({ "path": other, "into": into, "pages": [2] }))
        .expect("the pages are imported");
    let imported = outcome.data["imported"][0]["page"].as_u64().expect("the page is a node");
    assert_eq!(
        entry(&session, imported, "MediaBox"),
        Some(json!([0.0, 0.0, 200.0, 300.0])),
        "and the second page of the other file is the one that came in"
    );
}

/// Every page of the other file is imported when **none is named**.
#[test]
fn every_page_of_the_other_file_is_imported_when_none_is_named() {
    let mut session = session();
    let directory = load(&mut session, "all", two_pages());
    let other = format!("{directory}/other.pdf");
    std::fs::write(&other, two_pages_with_content()).expect("the other file is written");
    let into = format!("{directory}/imported");
    let outcome = session
        .execute("pdf.pages.import", &json!({ "path": other, "into": into }))
        .expect("the pages are imported");
    assert_eq!(outcome.data["pages"], json!(2), "and both pages came in");
    assert_eq!(kids(&session).len(), 4, "and the document has four pages");
}

/// The imported pages land **where they were asked for**.
#[test]
fn the_imported_pages_land_where_they_were_asked_for() {
    let mut session = session();
    let directory = load(&mut session, "at", two_pages());
    let other = format!("{directory}/other.pdf");
    std::fs::write(&other, two_pages_with_content()).expect("the other file is written");
    let into = format!("{directory}/imported");
    session
        .execute("pdf.pages.import", &json!({ "path": other, "into": into, "at": 1, "pages": [1] }))
        .expect("the pages are imported");
    let kids = kids(&session);
    assert_eq!(kids.len(), 3, "and the document has three pages");
    assert_eq!(kids[0], 5, "and the imported page is the first");
}

/// A page the other file **does not have** is refused.
#[test]
fn a_page_the_other_file_does_not_have_is_refused() {
    let mut session = session();
    let directory = load(&mut session, "nopage", two_pages());
    let other = format!("{directory}/other.pdf");
    std::fs::write(&other, two_pages_with_content()).expect("the other file is written");
    let into = format!("{directory}/imported");
    let error = session
        .execute("pdf.pages.import", &json!({ "path": other, "into": into, "pages": [9] }))
        .expect_err("the file has no ninth page");
    assert!(error.to_string().contains("no page 9"), "and the error says why: {error}");
}

/// A file that is **not a file** is refused.
#[test]
fn a_file_that_is_not_a_file_is_refused() {
    let mut session = session();
    let directory = load(&mut session, "notafile", two_pages());
    let other = format!("{directory}/other.pdf");
    std::fs::write(&other, b"this is not a PDF file").expect("the file is written");
    let into = format!("{directory}/imported");
    let error = session
        .execute("pdf.pages.import", &json!({ "path": other, "into": into }))
        .expect_err("a file that is not a file has no pages");
    assert!(error.to_string().contains("cannot be loaded"), "and the error says why: {error}");
}
