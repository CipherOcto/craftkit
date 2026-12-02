//! A document can be **signed**, and the signature is a thing the
//! battery can read back.
//!
//! The signature is a **digest** of the bytes it covers: the tree has
//! no key, and it says so.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-sign-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A file with **one page** that says something.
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
    ] {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let table_at = file.len();
    file.extend_from_slice(b"xref\n0 6\n");
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(b"trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n");
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    file
}

/// Load the file, put a **signature field** on the page, and give the
/// node of the field.
fn a_document(session: &mut Session, name: &str) -> (u64, String) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file()).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    let page = session
        .document()
        .walk()
        .find(|node| {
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
        .map(|node| node.id)
        .expect("the page is there");
    session
        .execute("pdf.field.signature.add", &json!({ "page": page, "object": 20, "rect": [10, 10, 110, 60] }))
        .expect("the signature field is put on the page");
    let field = session
        .document()
        .walk()
        .find(|node| {
            node.data["entries"]
                .as_array()
                .map(|entries| {
                    entries.iter().any(|entry| {
                        let Some(pair) = entry.as_array() else { return false };
                        pair.first().and_then(|key| key.as_str()) == Some("FT")
                            && pair.get(1).and_then(|value| value.as_str()) == Some("Sig")
                    })
                })
                .unwrap_or(false)
        })
        .map(|node| node.id)
        .expect("the signature field is there");
    (field, directory)
}

/// The signature is read back as it was written.
#[test]
fn the_signature_is_read_back_as_it_was_written() {
    let mut session = a_session();
    let (field, directory) = a_document(&mut session, "read");
    let path = format!("{directory}/signed.pdf");
    let outcome = session
        .execute(
            "pdf.sign",
            &json!({ "field": field, "path": path, "name": "Ada", "time": "D:20260101000000Z" }),
        )
        .expect("the document is signed");
    assert_eq!(
        outcome.data["sub_filter"],
        json!("craftkit.digest.sha256"),
        "and it says what it is: {outcome:?}"
    );
    let digest = outcome.data["digest"].as_str().expect("there is a digest");
    assert_eq!(digest.len(), 64, "and it is a digest of thirty-two bytes: {digest}");
    // The **signature** is read back.
    let read = session.execute("pdf.signatures.read", &json!({})).expect("the signatures are read");
    let signatures = read.data["signatures"].as_array().expect("the signatures are listed");
    assert_eq!(signatures.len(), 1, "one signature is there: {read:?}");
    assert_eq!(signatures[0]["name"], json!("Ada"), "and it is the name that was given: {read:?}");
    assert_eq!(signatures[0]["time"], json!("D:20260101000000Z"), "and the time: {read:?}");
    assert_eq!(signatures[0]["sub_filter"], json!("craftkit.digest.sha256"), "and the sub-filter: {read:?}");
    assert_eq!(signatures[0]["signed"], json!(true), "and it is signed: {read:?}");
    let range = signatures[0]["byte_range"].as_array().expect("there is a range");
    assert_eq!(range.len(), 4, "and the range has four numbers: {read:?}");
}

/// The content that was signed is the content that is there afterwards.
#[test]
fn the_content_that_was_signed_is_the_content_that_is_there_afterwards() {
    let mut session = a_session();
    let (field, directory) = a_document(&mut session, "content");
    let path = format!("{directory}/signed.pdf");
    session.execute("pdf.sign", &json!({ "field": field, "path": path })).expect("the document is signed");
    // The **file** that was written holds the page it was made from.
    let mut back = a_session();
    let into = format!("{directory}/back");
    back.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    let mut text = String::new();
    for node in back.document().walk() {
        if node.kind != "pdf.stream" {
            continue;
        }
        let Some(path) = node.stream.clone() else { continue };
        let Ok(bytes) = std::fs::read(&path) else { continue };
        text.push_str(&String::from_utf8_lossy(&bytes));
    }
    assert!(text.contains("PAGE ONE"), "and the page says its words: {text}");
}

/// A document that **cannot be signed** is refused, and not signed with
/// nothing.
#[test]
fn a_document_that_cannot_be_signed_is_refused() {
    let mut session = a_session();
    let (_field, directory) = a_document(&mut session, "refused");
    let path = format!("{directory}/signed.pdf");
    // The **page** is not a signature field: there is nothing to sign.
    let page = session
        .document()
        .walk()
        .find(|node| {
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
        .map(|node| node.id)
        .expect("the page is there");
    let outcome = session.execute("pdf.sign", &json!({ "field": page, "path": path }));
    assert!(outcome.is_err(), "the document is refused: {outcome:?}");
    assert!(!std::path::Path::new(&path).exists(), "and no file is written: {path}");
}
