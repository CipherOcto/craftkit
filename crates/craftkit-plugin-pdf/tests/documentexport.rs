//! A document may be **exported to another format**, and the format it was
//! exported to is the format that was asked for.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-documentexport-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A file with **two pages** that say something.
///
/// When the file is **broken**, the content of the second page is
/// filtered: its bytes are not the content, and the tree cannot undo
/// the filter.
fn a_file(broken: bool) -> Vec<u8> {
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
        (
            7,
            if broken {
                format!("<< /Length {} /Filter /FlateDecode >>\nstream\nnot a stream\nendstream", 12)
            } else {
                format!("<< /Length {} >>\nstream\n{two}\nendstream", two.len())
            },
        ),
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
fn a_document(session: &mut Session, name: &str, broken: bool) -> String {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file(broken)).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    directory
}

/// The **exported document** is the document that was exported, and the
/// format is the format that was asked for.
#[test]
fn the_exported_document_is_the_document_that_was_exported_and_the_format_asked_for() {
    let mut session = a_session();
    let directory = a_document(&mut session, "format", false);
    let path = format!("{directory}/export.txt");
    let outcome = session
        .execute("pdf.document.export", &json!({ "path": path, "format": "md" }))
        .expect("the document is exported as Markdown");
    assert_eq!(outcome.data["format"], json!("md"), "the format is the one asked for: {outcome:?}");
    assert_eq!(outcome.data["pages"], json!(2), "both pages are exported: {outcome:?}");
    let text = std::fs::read_to_string(&path).expect("the export is there");
    assert!(text.contains("PAGE ONE"), "it holds the first page: {text}");
    assert!(text.contains("PAGE TWO"), "and the second page: {text}");
    let path = format!("{directory}/export.md");
    let outcome = session
        .execute("pdf.document.export", &json!({ "path": path, "format": "html" }))
        .expect("the document is exported as HTML");
    assert_eq!(outcome.data["format"], json!("html"), "the format asked for wins over the extension");
    let text = std::fs::read_to_string(&path).expect("the export is there");
    assert!(text.contains("<html"), "it is HTML: {text}");
    assert!(text.contains("PAGE ONE"), "and it holds the first page: {text}");
    assert!(text.contains("PAGE TWO"), "and the second page: {text}");
}

/// A **format the tree cannot write** is refused by name, and a page that
/// cannot be read stops the export with nothing written.
#[test]
fn a_format_the_tree_cannot_write_is_refused_by_name() {
    let mut session = a_session();
    let directory = a_document(&mut session, "refused", false);
    let path = format!("{directory}/export.docx");
    let refused = session
        .execute("pdf.document.export", &json!({ "path": path, "format": "docx" }))
        .expect_err("a format the tree cannot write is refused");
    assert!(refused.to_string().contains("is not a format the tree writes"), "the refusal says: {refused}");
    assert!(refused.to_string().contains("docx"), "and it names the format: {refused}");
    assert!(!std::path::Path::new(&path).exists(), "nothing is written by a refused export");
    let refused = session
        .execute("pdf.document.export", &json!({ "path": path, "format": " " }))
        .expect_err("an empty format is refused");
    assert!(refused.to_string().contains("is not a format the tree writes"), "the refusal says: {refused}");
    let refused = session
        .execute("pdf.document.export", &json!({ "path": " ", "format": "md" }))
        .expect_err("an export with no path is refused");
    assert!(refused.to_string().contains("an export has a path"), "the refusal says: {refused}");
    let mut broken_session = a_session();
    let directory = a_document(&mut broken_session, "broken", true);
    let path = format!("{directory}/export.md");
    let refused = broken_session
        .execute("pdf.document.export", &json!({ "path": path, "format": "md" }))
        .expect_err("a page that cannot be read stops the export");
    assert!(refused.to_string().contains("cannot be read"), "the refusal says: {refused}");
    assert!(!std::path::Path::new(&path).exists(), "nothing is written by a refused export");
}
