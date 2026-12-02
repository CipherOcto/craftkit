//! The **pages of a document** are extracted into files of their own,
//! and each file holds the page it was made from.
//!
//! The extracted file is a PDF: it is loaded back, and it holds the
//! page it was made from — its content, its resources and its
//! annotations.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-extract-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A file with **two pages**, and a font they both draw with.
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

/// Load a file into a document, and give the **text** its pages draw.
fn load(session: &mut Session, path: &str, into: &str) -> String {
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    let mut text = String::new();
    for node in session.document().walk() {
        if node.kind != "pdf.stream" {
            continue;
        }
        let Some(path) = node.stream.clone() else { continue };
        let Ok(bytes) = std::fs::read(&path) else { continue };
        text.push_str(&String::from_utf8_lossy(&bytes));
    }
    text
}

/// Write the file into the document, and give the **directory** it is
/// in.
fn a_document(session: &mut Session, name: &str) -> String {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file()).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    directory
}

/// A page extracted is a **file that holds that page**.
#[test]
fn a_page_extracted_is_a_file_that_holds_that_page() {
    let mut session = a_session();
    let directory = a_document(&mut session, "extract");
    let into = format!("{directory}/out");
    let outcome =
        session.execute("pdf.pages.extract", &json!({ "directory": into })).expect("the pages are extracted");
    let files = outcome.data["files"].as_array().expect("the files are listed");
    assert_eq!(files.len(), 2, "two files are written: {outcome:?}");
    let first = files[0]["file"].as_str().expect("it has a file");
    assert!(first.ends_with("page_1.pdf"), "and the first is the first page: {first}");
    let second = files[1]["file"].as_str().expect("it has a file");
    assert!(second.ends_with("page_2.pdf"), "and the second is the second: {second}");
    // The **file** holds the page it was made from.
    let mut back = a_session();
    let text = load(&mut back, first, &format!("{directory}/back1"));
    assert!(text.contains("PAGE ONE"), "and it holds the first page: {text}");
    assert!(!text.contains("PAGE TWO"), "and only that page: {text}");
    let mut back = a_session();
    let text = load(&mut back, second, &format!("{directory}/back2"));
    assert!(text.contains("PAGE TWO"), "and the second file the second: {text}");
}

/// The file that is written holds the **content** of the page it was
/// made from.
#[test]
fn the_file_holds_the_content_of_the_page_it_was_made_from() {
    let mut session = a_session();
    let directory = a_document(&mut session, "content");
    let into = format!("{directory}/out");
    let outcome =
        session.execute("pdf.pages.extract", &json!({ "directory": into })).expect("the pages are extracted");
    let files = outcome.data["files"].as_array().expect("the files are listed");
    let first = files[0]["file"].as_str().expect("it has a file");
    // The **content** of the page, in the document it came from.
    let mut content = String::new();
    for node in session.document().walk() {
        if node.kind != "pdf.stream" {
            continue;
        }
        let Some(path) = node.stream.clone() else { continue };
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let text = String::from_utf8_lossy(&bytes).to_string();
        if text.contains("PAGE ONE") {
            content = text;
        }
    }
    assert!(content.contains("PAGE ONE"), "the page draws its words: {content}");
    // The **content** of the file, in the file that was written.
    let mut back = a_session();
    load(&mut back, first, &format!("{directory}/back"));
    let mut written = String::new();
    for node in back.document().walk() {
        if node.kind != "pdf.stream" {
            continue;
        }
        let Some(path) = node.stream.clone() else { continue };
        let Ok(bytes) = std::fs::read(&path) else { continue };
        written.push_str(&String::from_utf8_lossy(&bytes));
    }
    assert!(written.contains("PAGE ONE"), "and the file draws the same words: {written}");
}

/// A **range** of pages is extracted, and it is the range that was
/// asked for.
#[test]
fn a_range_of_pages_is_extracted() {
    let mut session = a_session();
    let directory = a_document(&mut session, "range");
    let into = format!("{directory}/out");
    let outcome = session
        .execute("pdf.pages.extract", &json!({ "directory": into, "from": 2, "to": 2 }))
        .expect("the page is extracted");
    let files = outcome.data["files"].as_array().expect("the files are listed");
    assert_eq!(files.len(), 1, "one file is written: {outcome:?}");
    let file = files[0]["file"].as_str().expect("it has a file");
    assert!(file.ends_with("page_2.pdf"), "and it is the second page: {file}");
}

/// A range past the end of the document is **refused**, and not
/// clamped.
#[test]
fn a_range_past_the_end_of_the_document_is_refused() {
    let mut session = a_session();
    let directory = a_document(&mut session, "past");
    let into = format!("{directory}/out");
    let outcome = session.execute("pdf.pages.extract", &json!({ "directory": into, "from": 1, "to": 5 }));
    assert!(outcome.is_err(), "the range is refused: {outcome:?}");
    let message = outcome.err().map(|error| error.to_string()).unwrap_or_default();
    assert!(message.contains("2 page"), "and it says how many there are: {message}");
}
