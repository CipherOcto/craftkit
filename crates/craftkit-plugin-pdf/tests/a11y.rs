//! The **accessibility** of a document: what a screen reader would miss.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-pdfa11y-{name}-{}", std::process::id()))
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

/// A file that is **tagged**, with a figure that has no alternate text,
/// and a page that has text.
fn a_tagged_file() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R >>".to_string()),
        (4, "<< /Length 5 >>\nstream\nBT (hi) Tj ET\nendstream".to_string()),
        (5, "<< /K [6 0 R] >>".to_string()),
        (6, "<< /S /Document /K [7 0 R] >>".to_string()),
        (7, "<< /S /Figure /Pg 3 0 R >>".to_string()),
    ])
}

/// A file that is **not tagged**, and whose page has no text.
fn a_plain_file() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>".to_string()),
    ])
}

/// Load a file into the document.
fn load(session: &mut Session, name: &str, file: Vec<u8>) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, file).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
}

/// The **report**, as the command gives it.
fn report(session: &mut Session) -> Json {
    let outcome = session.execute("pdf.a11y.check", &json!({})).expect("the document is checked");
    outcome.data.clone()
}

/// The **rule** of that name, as the report gives it.
fn rule(report: &Json, name: &str) -> Json {
    report["rules"]
        .as_array()
        .expect("the rules are a list")
        .iter()
        .find(|rule| rule["rule"] == json!(name))
        .cloned()
        .expect("the rule is there")
}

/// The check is a **report**: every rule is reported, and the document
/// is not changed.
#[test]
fn the_check_is_a_report() {
    let mut session = session();
    load(&mut session, "report", a_tagged_file());
    let before = session.document().nodes.len();
    let report = report(&mut session);
    assert_eq!(
        report["rules"].as_array().expect("the rules are a list").len(),
        3,
        "and every rule is reported"
    );
    assert_eq!(report["pages"], json!(1), "and the answer says how many pages were checked");
    assert_eq!(session.document().nodes.len(), before, "and the document is not changed");
}

/// A document that is **not tagged** is reported.
#[test]
fn a_document_that_is_not_tagged_is_reported() {
    let mut session = session();
    load(&mut session, "untagged", a_plain_file());
    let report = report(&mut session);
    let tagged = rule(&report, "tagged");
    assert_eq!(tagged["status"], json!("fail"), "and the rule of the tagging fails");
    let findings = tagged["findings"].as_array().expect("the findings are a list");
    assert_eq!(findings.len(), 1, "and it says what is wrong, once");
    assert!(
        findings[0]["message"].as_str().unwrap_or_default().contains("not tagged"),
        "and the finding says the content is not tagged"
    );
}

/// A **figure** without alternate text is reported.
#[test]
fn a_figure_without_alternate_text_is_reported() {
    let mut session = session();
    load(&mut session, "figure", a_tagged_file());
    let report = report(&mut session);
    let rule = rule(&report, "figure-alt");
    assert_eq!(rule["status"], json!("fail"), "and the rule of the alternate text fails");
    let findings = rule["findings"].as_array().expect("the findings are a list");
    assert_eq!(findings.len(), 1, "and it says what is wrong, once");
    assert!(
        findings[0]["message"].as_str().unwrap_or_default().contains("alternate text"),
        "and the finding says the figure has none"
    );
    assert!(findings[0]["object"].is_u64(), "and it names the figure");
}

/// A **page** without text is reported.
#[test]
fn a_page_without_text_is_reported() {
    let mut session = session();
    load(&mut session, "notext", a_plain_file());
    let report = report(&mut session);
    let rule = rule(&report, "page-text");
    assert_eq!(rule["status"], json!("fail"), "and the rule of the text fails");
    let findings = rule["findings"].as_array().expect("the findings are a list");
    assert_eq!(findings.len(), 1, "and it says what is wrong, once");
    assert!(
        findings[0]["message"].as_str().unwrap_or_default().contains("no text"),
        "and the finding says the page has no text"
    );
}

/// A document that is **tagged**, with alternate text and text, passes
/// every rule.
#[test]
fn a_document_that_is_tagged_passes_every_rule() {
    let mut session = session();
    load(&mut session, "tagged", a_tagged_file());
    let report = report(&mut session);
    assert_eq!(rule(&report, "tagged")["status"], json!("pass"), "and the tagging passes");
    assert_eq!(rule(&report, "page-text")["status"], json!("pass"), "and the text passes");
    assert_eq!(report["failed"], json!(1), "and the answer says how many rules failed");
    assert_eq!(report["passed"], json!(2), "and how many passed");
}
