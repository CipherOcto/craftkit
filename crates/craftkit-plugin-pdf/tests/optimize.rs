//! A document can be **optimized**, and it is smaller afterwards
//! without losing its content.
//!
//! The optimized file holds what the document needs, and the content of
//! the pages is still there.

use craftkit_sdk::serde_json::json;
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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-optimize-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A file with **one page** and an **image nothing draws**: an object
/// the document holds and does not need.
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
             /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_string(),
        ),
        (4, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len())),
        (5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string()),
        (
            6,
            "<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceGray \
             /BitsPerComponent 8 /Length 4 >>"
                .to_string(),
        ),
    ] {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    // The **image nothing draws**.
    offsets.push(file.len());
    file.extend_from_slice(
        b"7 0 obj\n<< /Type /XObject /Subtype /Image /Width 2 /Height 2 \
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

/// The optimized document is smaller than it was.
#[test]
fn the_optimized_document_is_smaller_than_it_was() {
    let mut session = a_session();
    let directory = a_document(&mut session, "smaller");
    // The **file** as the document writes it.
    let before = format!("{directory}/before.pdf");
    session.execute("pdf.file.write", &json!({ "path": before })).expect("the document is written");
    let size_before = std::fs::metadata(&before).expect("the file is there").len();
    // The **optimized** file.
    let after = format!("{directory}/after.pdf");
    let outcome =
        session.execute("pdf.optimize", &json!({ "path": after })).expect("the document is optimized");
    let size_after = std::fs::metadata(&after).expect("the file is there").len();
    assert!(size_after < size_before, "the optimized file is smaller: {size_after} and {size_before}");
    assert!(outcome.data["objects"].as_u64().unwrap_or(0) < 8, "and it holds fewer objects: {outcome:?}");
}

/// It still holds the same pages and the same text.
#[test]
fn it_still_holds_the_same_pages_and_the_same_text() {
    let mut session = a_session();
    let directory = a_document(&mut session, "content");
    let after = format!("{directory}/after.pdf");
    session.execute("pdf.optimize", &json!({ "path": after })).expect("the document is optimized");
    // The **optimized file** is a document of its own.
    let mut back = a_session();
    let into = format!("{directory}/back");
    back.execute("pdf.file.load", &json!({ "path": after, "into": into })).expect("the file is loaded");
    let pages = back
        .document()
        .walk()
        .filter(|node| {
            node.data["entries"]
                .as_array()
                .map(|entries| {
                    entries.iter().any(|entry| {
                        let Some(pair) = entry.as_array() else { return false };
                        pair.first().and_then(|key| key.as_str()) == Some("Type")
                            && pair.get(1).and_then(|value| value.as_str()) == Some("Page")
                    })
                })
                .unwrap_or(false)
        })
        .count();
    assert_eq!(pages, 1, "and it holds the page: {pages}");
    let mut text = String::new();
    for node in back.document().walk() {
        if node.kind != "pdf.stream" {
            continue;
        }
        let Some(path) = node.stream.clone() else { continue };
        let Ok(bytes) = std::fs::read(&path) else { continue };
        text.push_str(&String::from_utf8_lossy(&bytes));
    }
    assert!(text.contains("PAGE ONE"), "and the text of it: {text}");
}
