//! **Pages can be placed on a sheet**, several to a page, and the sheet
//! is the page that is written.
//!
//! A count that does not fit the sheet is refused, and the sheet is
//! read back as the placement that was written.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-impose-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A file with **two pages** that say something.
fn a_file() -> Vec<u8> {
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    let one = "BT /F1 24 Tf 72 720 Td (PAGE ONE) Tj ET";
    let two = "BT /F1 24 Tf 72 720 Td (PAGE TWO) Tj ET";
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

/// Load the file into the document, and give the **directory** it is in.
fn a_document(session: &mut Session, name: &str) -> String {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file()).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    directory
}

/// The pages are placed on the sheet, in the order they are given.
#[test]
fn the_pages_are_placed_on_the_sheet_in_the_order_and_the_count_asked_for() {
    let mut session = a_session();
    let _directory = a_document(&mut session, "placed");
    let outcome = session
        .execute("pdf.impose", &json!({ "columns": 2, "rows": 1, "width": 595, "height": 842 }))
        .expect("the pages are placed");
    assert_eq!(outcome.data["pages"], json!(2), "two pages are placed: {outcome:?}");
    let sheet = outcome.data["sheet"].as_u64().expect("the sheet is there");
    // The **sheet** is a page of the document.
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
        .count();
    assert_eq!(pages, 3, "and the document holds the sheet as well: {pages}");
    // The **sheet** draws the two forms, one in each cell.
    let node = session.document().node(sheet).expect("the sheet is there");
    let entries = node.data["entries"].as_array().expect("the entries are there");
    let contents = entries
        .iter()
        .filter_map(|entry| entry.as_array())
        .find(|pair| pair.first().and_then(|key| key.as_str()) == Some("Contents"))
        .and_then(|pair| pair.get(1).cloned())
        .expect("the sheet has content");
    let number = contents["ref"][0].as_u64().expect("the content is an object");
    let stream = session
        .document()
        .walk()
        .find(|node| node.data["object"].as_u64() == Some(number))
        .expect("the stream is there");
    let path = stream.stream.clone().expect("the stream has a file");
    let text = std::fs::read_to_string(path).expect("the stream is there");
    assert!(text.contains("/Fm0 Do"), "and it draws the first page: {text}");
    assert!(text.contains("/Fm1 Do"), "and the second: {text}");
}

/// A count that does not fit the sheet is refused.
#[test]
fn a_count_that_does_not_fit_the_sheet_is_refused() {
    let mut session = a_session();
    let _directory = a_document(&mut session, "refused");
    let outcome =
        session.execute("pdf.impose", &json!({ "columns": 1, "rows": 1, "width": 595, "height": 842 }));
    assert!(outcome.is_err(), "the count is refused: {outcome:?}");
    let message = outcome.err().map(|error| error.to_string()).unwrap_or_default();
    assert!(message.contains("holds 1 page"), "and it says how many the sheet holds: {message}");
}
