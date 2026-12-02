//! The **text of a document** can be replaced across its pages, and the
//! replacement is written into the document.
//!
//! A term that is nowhere is reported as no matches, and a document the
//! replacement would break is refused — and nothing is written.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-replace-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A file with **two pages**: the first shows a sentence, and the second
/// holds a content that cannot be read.
fn a_file() -> Vec<u8> {
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    let one = "BT /F1 24 Tf 72 720 Td (Hello World) Tj ET";
    let two = "BT /F1 24 Tf 72 720 Td (Hello Again) Tj ET";
    for (number, body) in [
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R 6 0 R] /Count 2 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_string(),
        ),
        (4, format!("<< /Length {} >>\nstream\n{one}\nendstream", one.len())),
        (5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string()),
        (
            6,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 7 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_string(),
        ),
        (7, format!("<< /Length {} >>\nstream\n{two}\nendstream", two.len())),
    ] {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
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

/// Write the file into the document, and give the **pages** it holds.
fn a_document(session: &mut Session, name: &str) -> (Vec<u64>, String) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file()).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    let pages = session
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
        .map(|node| node.id)
        .collect();
    (pages, directory)
}

/// The **text** a page shows, as the battery reads it.
fn text_of(session: &mut Session, page: u64) -> String {
    let outcome = session.execute("pdf.page.text", &json!({ "page": page })).expect("the text is read");
    outcome.data["text"].as_str().unwrap_or_default().to_string()
}

/// The text replaced is the text that was found.
#[test]
fn the_text_replaced_is_the_text_that_was_found() {
    let mut session = a_session();
    let (pages, _directory) = a_document(&mut session, "found");
    assert!(
        text_of(&mut session, pages[0]).contains("Hello World"),
        "the page says it: {}",
        text_of(&mut session, pages[0])
    );
    let outcome = session
        .execute("pdf.text.replace", &json!({ "text": "World", "to": "Tree" }))
        .expect("the text is replaced");
    assert_eq!(outcome.data["replaced"], json!(1), "one word is replaced: {outcome:?}");
    let text = text_of(&mut session, pages[0]);
    assert!(text.contains("Hello Tree"), "and the page says the new word: {text}");
    assert!(!text.contains("Hello World"), "and not the old one: {text}");
}

/// A term that is **nowhere** is reported as no matches, and the
/// document is left as it was.
#[test]
fn a_term_that_is_nowhere_is_reported_as_no_matches() {
    let mut session = a_session();
    let (pages, _directory) = a_document(&mut session, "nowhere");
    let before = text_of(&mut session, pages[0]);
    let outcome = session
        .execute("pdf.text.replace", &json!({ "text": "Nothing", "to": "Something" }))
        .expect("the replacement is answered");
    assert_eq!(outcome.data["replaced"], json!(0), "nothing is replaced: {outcome:?}");
    assert!(outcome.message.contains("no page holds"), "and it says that no page holds it: {outcome:?}");
    assert_eq!(text_of(&mut session, pages[0]), before, "and the page is as it was: {before}");
}

/// A document the replacement would **break** is refused, and nothing
/// is written.
#[test]
fn a_document_the_replacement_would_break_is_refused() {
    let mut session = a_session();
    let (_pages, directory) = a_document(&mut session, "broken");
    // The **content** of the first page, before the change.
    let before = std::fs::read(format!("{directory}/streams/4.bin")).expect("the stream is there");
    // The **content** of the second page is broken: it is not a
    // content stream at all.
    std::fs::write(format!("{directory}/streams/7.bin"), b"BT { (unbalanced").expect("it is written");
    let outcome = session.execute("pdf.text.replace", &json!({ "text": "Hello", "to": "Goodbye" }));
    assert!(outcome.is_err(), "the document is refused: {outcome:?}");
    // And **nothing** is written: the first page is as it was.
    let after = std::fs::read(format!("{directory}/streams/4.bin")).expect("the stream is there");
    assert_eq!(after, before, "and the page that was fine is untouched: {after:?}");
}
