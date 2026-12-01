//! The **search** of a document: the pages that hold what was looked
//! for.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-pdffind-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A file of **two pages**, each with the content given.
fn a_file(first: &str, second: &str) -> Vec<u8> {
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    for (number, body) in [
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>".to_string()),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R >>".to_string()),
        (4, format!("<< /Length {} >>\nstream\n{first}\nendstream", first.len())),
        (5, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 6 0 R >>".to_string()),
        (6, format!("<< /Length {} >>\nstream\n{second}\nendstream", second.len())),
    ] {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let table_at = file.len();
    file.extend_from_slice(b"xref\n0 7\n");
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(b"trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n");
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    file
}

/// Load a file into the document.
fn load(session: &mut Session, name: &str, first: &str, second: &str) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file(first, second)).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
}

/// The **search**, as the command answers it.
fn find(session: &mut Session, text: &str, ignore_case: Option<bool>) -> Json {
    let mut params = json!({ "text": text });
    if let Some(ignore_case) = ignore_case {
        params["ignore_case"] = json!(ignore_case);
    }
    session.execute("pdf.find.text", &params).expect("the document is searched").data.clone()
}

/// The search answers with the **pages it matched on**.
#[test]
fn the_search_answers_with_the_pages_it_matched_on() {
    let mut session = session();
    load(&mut session, "matched", "BT (the first page) Tj ET", "BT (the second page) Tj ET");
    let found = find(&mut session, "second", None);
    let matched = found["matched"].as_array().expect("the pages are a list");
    assert_eq!(matched.len(), 1, "one page holds the word");
    assert_eq!(matched[0]["number"], json!(2), "and it is the second page");
    assert_eq!(found["count"], json!(1), "and the answer says how many matched");
    assert_eq!(found["pages"], json!(2), "and how many pages the document has");
    assert_eq!(found["read"], json!(2), "and how many were read");
}

/// A search that matches **nothing** answers with no pages.
#[test]
fn a_search_that_matches_nothing_answers_with_no_pages() {
    let mut session = session();
    load(&mut session, "nothing", "BT (the first page) Tj ET", "BT (the second page) Tj ET");
    let found = find(&mut session, "the third", None);
    assert_eq!(found["count"], json!(0), "no page holds the word");
    assert_eq!(found["matched"].as_array().expect("the pages are a list").len(), 0, "and none is named");
    assert_eq!(found["read"], json!(2), "and the pages were still read");
}

/// The **case** is the case, unless the caller says otherwise.
#[test]
fn the_case_is_the_case_unless_the_caller_says_otherwise() {
    let mut session = session();
    load(&mut session, "case", "BT (Hello) Tj ET", "BT (world) Tj ET");
    let found = find(&mut session, "hello", None);
    assert_eq!(found["count"], json!(0), "and the case is the case by default");
    assert_eq!(found["ignore_case"], json!(false), "and the answer says so");
    let found = find(&mut session, "hello", Some(true));
    assert_eq!(found["count"], json!(1), "and the case is ignored when the caller says so");
    assert_eq!(found["ignore_case"], json!(true), "and the answer says so too");
}

/// A search for **nothing** is refused.
#[test]
fn a_search_for_nothing_is_refused() {
    let mut session = session();
    load(&mut session, "empty", "BT (the first page) Tj ET", "BT (the second page) Tj ET");
    let error = session
        .execute("pdf.find.text", &json!({ "text": "" }))
        .expect_err("a search for nothing is not a search");
    assert!(error.to_string().contains("not a search"), "and the error says why: {error}");
}
