//! Artifacts: running headers and footers, and untagged content, marked as
//! artifacts.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-artifacts-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A file of the given **objects**, numbered from one.
fn a_file(objects: &[(u32, String)]) -> Vec<u8> {
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    for (number, body) in objects {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let table_at = file.len();
    file.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(
        format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table_at}\n%%EOF\n", objects.len() + 1)
            .as_bytes(),
    );
    file
}

/// Load a file into the document.
fn load(session: &mut Session, name: &str, file: &[u8]) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, file).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
}

/// The **pages** of the document, in order.
fn pages(session: &Session) -> Vec<u64> {
    session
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
        .collect()
}

/// The **content** of one page, by its node.
fn content_of(session: &Session, page: u64) -> String {
    let node = session.document().node(page).expect("the page is there");
    let entries = node.data["entries"].as_array().expect("the entries are there");
    let pair = entries
        .iter()
        .filter_map(|entry| entry.as_array())
        .find(|pair| pair.first().and_then(|key| key.as_str()) == Some("Contents"))
        .expect("the page has content");
    let number = pair
        .get(1)
        .and_then(|value| value.get("ref"))
        .and_then(|reference| reference.as_array())
        .and_then(|reference| reference.first())
        .and_then(Json::as_f64)
        .expect("the content is a reference");
    let stream = session
        .document()
        .walk()
        .find(|node| node.data.get("object").and_then(Json::as_f64) == Some(number))
        .expect("the content stream is there");
    let path = stream.stream.clone().expect("the stream has a file");
    std::fs::read_to_string(path).expect("the content is readable")
}

/// A two-page file whose page contents are given, with Helvetica.
fn a_two_page_file(first: &str, second: &str) -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 7 0 R >> >> /Contents 5 0 R >>"
                .to_string(),
        ),
        (
            4,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 7 0 R >> >> /Contents 6 0 R >>"
                .to_string(),
        ),
        (5, format!("<< /Length {} >>\nstream\n{first}\nendstream", first.len())),
        (6, format!("<< /Length {} >>\nstream\n{second}\nendstream", second.len())),
        (7, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string()),
    ])
}

/// Running headers are marked as artifacts, and the body is left alone.
#[test]
fn running_headers_are_marked_as_artifacts() {
    let mut session = session();
    let body = "BT /F1 11 Tf 1 0 0 1 72 400 Tm (Body text of the page) Tj ET";
    let first = format!("BT /F1 20 Tf 1 0 0 1 72 800 Tm (CONFIDENTIAL REPORT) Tj ET\n{body}");
    let second = format!("BT /F1 20 Tf 1 0 0 1 72 800 Tm (CONFIDENTIAL REPORT) Tj ET\n{body}");
    load(&mut session, "running", &a_two_page_file(&first, &second));
    let outcome =
        session.execute("pdf.a11y.artifacts.running", &json!({})).expect("the running artifacts are marked");
    assert_eq!(outcome.data["sequences"], json!(2), "both headers are marked");
    assert_eq!(outcome.data["inferred"], json!(true), "and the answer says it was inferred");
    assert_eq!(outcome.data["marked"].as_array().expect("marked is a list").len(), 2, "two pages named");
    let pages = pages(&session);
    for page in pages {
        let content = content_of(&session, page);
        assert_eq!(content.matches("BDC").count(), 1, "the header is wrapped once: {content}");
        assert!(content.contains("/Subtype /Header"), "as a header: {content}");
        assert!(content.contains("(Body text of the page) Tj"), "and the body is there: {content}");
    }
}

/// Page numbers that change from page to page repeat as running text.
#[test]
fn page_numbers_are_running_text() {
    let mut session = session();
    let body = "BT /F1 11 Tf 1 0 0 1 72 400 Tm (Body text of the page) Tj ET";
    let first = format!("BT /F1 10 Tf 1 0 0 1 280 40 Tm (Page 1 of 2) Tj ET\n{body}");
    let second = format!("BT /F1 10 Tf 1 0 0 1 280 40 Tm (Page 2 of 2) Tj ET\n{body}");
    load(&mut session, "numbers", &a_two_page_file(&first, &second));
    let outcome =
        session.execute("pdf.a11y.artifacts.running", &json!({})).expect("the running artifacts are marked");
    assert_eq!(outcome.data["sequences"], json!(2), "both footers are marked");
    for page in pages(&session) {
        let content = content_of(&session, page);
        assert!(content.contains("/Subtype /Footer"), "as footers: {content}");
    }
}

/// Marking running text **twice** marks nothing the second time.
#[test]
fn running_artifacts_are_marked_once() {
    let mut session = session();
    let content = "BT /F1 10 Tf 1 0 0 1 72 800 Tm (SAME HEADER) Tj ET";
    load(&mut session, "twice", &a_two_page_file(content, content));
    session.execute("pdf.a11y.artifacts.running", &json!({})).expect("the running artifacts are marked");
    let before: Vec<String> = pages(&session).into_iter().map(|page| content_of(&session, page)).collect();
    let again = session.execute("pdf.a11y.artifacts.running", &json!({})).expect("the command runs again");
    assert_eq!(again.data["sequences"], json!(0), "nothing is marked the second time");
    let after: Vec<String> = pages(&session).into_iter().map(|page| content_of(&session, page)).collect();
    assert_eq!(before, after, "and the content is unchanged");
}

/// A tagged page's **untagged** content is wrapped in an artifact.
#[test]
fn untagged_content_is_marked_as_an_artifact() {
    let mut session = session();
    let content = "BT /F1 12 Tf 1 0 0 1 72 700 Tm (hello) Tj ET";
    let file = a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 8 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /StructParents 0 /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"
                .to_string(),
        ),
        (4, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len())),
        (5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string()),
        (8, "<< /Type /StructTreeRoot /K 9 0 R >>".to_string()),
        (9, "<< /S /Document /K [10 0 R] >>".to_string()),
        (10, "<< /S /P /Pg 3 0 R >>".to_string()),
    ]);
    load(&mut session, "untagged", &file);
    let page = pages(&session)[0];
    let outcome =
        session.execute("pdf.a11y.artifacts.untagged", &json!({})).expect("the untagged content is marked");
    assert_eq!(outcome.data["sequences"], json!(1), "one sequence is marked");
    assert_eq!(outcome.data["items"], json!(1), "holding one item");
    assert_eq!(outcome.data["inferred"], json!(true), "the marking is an inference");
    let marked = content_of(&session, page);
    assert!(marked.contains("/Artifact BMC"), "the content is an artifact: {marked}");
    assert_eq!(marked.matches("EMC").count(), 1, "and the sequence is closed: {marked}");
    let again = session.execute("pdf.a11y.artifacts.untagged", &json!({})).expect("the command runs again");
    assert_eq!(again.data["sequences"], json!(0), "nothing more is marked");
}

/// A page whose content is **already an artifact** is left as it is.
#[test]
fn an_artifact_already_is_not_marked_again() {
    let mut session = session();
    let content = "/Artifact BMC\nBT /F1 12 Tf 1 0 0 1 72 700 Tm (hello) Tj ET\nEMC";
    let file = a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 7 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /StructParents 0 /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"
                .to_string(),
        ),
        (4, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len())),
        (5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string()),
        (7, "<< /Type /StructTreeRoot /K 8 0 R >>".to_string()),
        (8, "<< /S /Document /K [9 0 R] >>".to_string()),
        (9, "<< /S /P /Pg 3 0 R >>".to_string()),
    ]);
    load(&mut session, "already", &file);
    let outcome = session.execute("pdf.a11y.artifacts.untagged", &json!({})).expect("the command runs");
    assert_eq!(outcome.data["sequences"], json!(0), "nothing is marked");
}

/// An **untagged document** has no untagged content of a tagged page.
#[test]
fn an_untagged_document_is_refused() {
    let mut session = session();
    let content = "BT /F1 12 Tf 1 0 0 1 72 700 Tm (hello) Tj ET";
    let file = a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"
                .to_string(),
        ),
        (4, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len())),
        (5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string()),
    ]);
    load(&mut session, "notags", &file);
    let error = session.execute("pdf.a11y.artifacts.untagged", &json!({})).expect_err("there are no tags");
    assert!(error.to_string().contains("no tags"), "the error says so: {error}");
}
