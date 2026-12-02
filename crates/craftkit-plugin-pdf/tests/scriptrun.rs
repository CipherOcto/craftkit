//! The **scripts** a document carries are run, and what they write is
//! the document's own.
//!
//! A script is a list of the tree's own commands: the script turns the
//! page, and the page is turned. A script that fails is a failure, and
//! the document is left as it was.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-scriptrun-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A file with **one page** and a script that turns it.
fn a_file(script: Option<&str>) -> Vec<u8> {
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    let content = "BT /F1 24 Tf 72 720 Td (PAGE ONE) Tj ET";
    let catalog = match script {
        Some(_) => "<< /Type /Catalog /Pages 2 0 R /Names << /JavaScript << /Names [(Setup) 6 0 R] >> >> >>"
            .to_string(),
        None => "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
    };
    for (number, body) in [
        (1, catalog),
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
    // The **script**: the text of it is the tree's own JSON.
    if let Some(script) = script {
        offsets.push(file.len());
        file.extend_from_slice(
            format!("6 0 obj\n<< /Length {} >>\nstream\n{script}\nendstream", script.len()).as_bytes(),
        );
        file.extend_from_slice(b"endobj\n");
    }
    let table_at = file.len();
    let size = offsets.len() + 1;
    file.extend_from_slice(format!("xref\n0 {size}\n").as_bytes());
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n").as_bytes());
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    file
}

/// Load a file into the document, and give the **page** it holds.
fn a_document(session: &mut Session, name: &str, script: Option<&str>) -> (u64, String) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file(script)).expect("the file is written");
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
    (page, directory)
}

/// The **rotation** of a page, as the battery reads it.
fn rotation_of(session: &mut Session, page: u64) -> i64 {
    let outcome =
        session.execute("pdf.page.rotation", &json!({ "page": page })).expect("the rotation is read");
    outcome.data["rotate"].as_i64().unwrap_or_default()
}

/// The scripts that ran are the scripts the document carried, and what
/// they wrote is the document's own.
#[test]
fn the_scripts_that_ran_are_the_scripts_the_document_carried() {
    let mut session = a_session();
    let (page, _directory) = a_document(
        &mut session,
        "ran",
        Some(r#"[{"id":"pdf.page.rotate","params":{"page":1,"degrees":90}}]"#),
    );
    assert_eq!(rotation_of(&mut session, page), 0, "the page is straight: {page}");
    let outcome = session.execute("pdf.scripts.run", &json!({})).expect("the script runs");
    assert_eq!(outcome.data["commands"], json!(1), "one command ran: {outcome:?}");
    let scripts = outcome.data["scripts"].as_array().expect("the scripts are listed");
    assert_eq!(scripts.len(), 1, "one script ran: {outcome:?}");
    assert_eq!(scripts[0]["name"], json!("Setup"), "and it is the one the file carried: {outcome:?}");
    assert_eq!(rotation_of(&mut session, page), 90, "and the page is turned: {page}");
}

/// A document with **no script** says so.
#[test]
fn a_document_with_no_script_says_so() {
    let mut session = a_session();
    // A file with **no script** in it: the catalog names no tree of
    // scripts.
    let (_page, _directory) = a_document(&mut session, "none", None);
    let outcome = session.execute("pdf.scripts.run", &json!({})).expect("the answer is given");
    assert!(outcome.message.contains("no script"), "and it says so: {outcome:?}");
    assert_eq!(outcome.data["commands"], json!(0), "and nothing ran: {outcome:?}");
}

/// A script that **fails** is a failure, and the document is left as it
/// was.
#[test]
fn a_script_that_fails_is_a_failure_and_the_document_is_left_as_it_was() {
    let mut session = a_session();
    let (page, _directory) = a_document(
        &mut session,
        "fails",
        Some(
            r#"[{"id":"pdf.page.rotate","params":{"page":1,"degrees":90}},
            {"id":"pdf.page.rotate","params":{"page":1,"degrees":45}}]"#,
        ),
    );
    let outcome = session.execute("pdf.scripts.run", &json!({}));
    assert!(outcome.is_err(), "the script fails: {outcome:?}");
    assert_eq!(rotation_of(&mut session, page), 0, "and the page is as it was: {page}");
}
