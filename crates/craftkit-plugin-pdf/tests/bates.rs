//! Bates numbers alone can be taken away, leaving the other header/footer
//! text in place.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-bates-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// A file of one page with a content stream.
fn a_file() -> Vec<u8> {
    let content = "q Q";
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    for (number, body) in [
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R >>".to_string()),
        (4, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len())),
    ] {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let table_at = file.len();
    file.extend_from_slice(b"xref\n0 5\n");
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(b"trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n");
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    file
}

/// Load the file and give the **page**.
fn a_page(session: &mut Session, name: &str) -> u64 {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file()).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    session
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
        .expect("the page is there")
}

/// The **bytes** of the page's content.
fn the_content(session: &Session) -> String {
    let stream =
        session.document().walk().find(|node| node.kind == "pdf.stream").expect("the content is there");
    std::fs::read_to_string(stream.stream.clone().expect("the stream has a file"))
        .expect("the bytes are there")
}

/// A **Bates number is taken away alone**; the other header stays.
#[test]
fn bates_numbers_are_taken_away_and_the_rest_stays() {
    let mut session = session();
    let page = a_page(&mut session, "alone");
    session
        .execute("pdf.page.header", &json!({ "page": page, "left": "CONFIDENTIAL" }))
        .expect("the header is drawn");
    session
        .execute("pdf.page.footer", &json!({ "page": page, "right": "<<Bates Number#6#100#ABC#-X>>" }))
        .expect("the Bates footer is drawn");
    let before = the_content(&session);
    assert!(before.contains("(CONFIDENTIAL) Tj"), "the header is there: {before}");
    assert!(before.contains("(ABC000100-X) Tj"), "and the Bates number: {before}");
    let outcome = session
        .execute("pdf.page.marks.bates.remove", &json!({ "page": page }))
        .expect("the Bates marks are taken away");
    assert_eq!(outcome.data["removed"], json!(1), "one Bates mark is removed: {outcome:?}");
    let after = the_content(&session);
    assert!(after.contains("(CONFIDENTIAL) Tj"), "the other header is kept: {after}");
    assert!(!after.contains("(ABC000100-X) Tj"), "and the Bates number is gone: {after}");
    assert_eq!(after.matches("/PCMark /HeaderFooter").count(), 1, "one header/footer mark stays");
}

/// A header/footer that draws **no Bates number** is left as it is.
#[test]
fn a_plain_header_is_left_alone() {
    let mut session = session();
    let page = a_page(&mut session, "plain");
    session
        .execute("pdf.page.footer", &json!({ "page": page, "centre": "<<1>> of <<n>>" }))
        .expect("the footer is drawn");
    let before = the_content(&session);
    let outcome =
        session.execute("pdf.page.marks.bates.remove", &json!({ "page": page })).expect("the command runs");
    assert_eq!(outcome.data["removed"], json!(0), "nothing is removed: {outcome:?}");
    assert_eq!(the_content(&session), before, "and the content is unchanged");
}

/// Both a **Bates header and a Bates footer** are taken away.
#[test]
fn both_bates_marks_are_taken_away() {
    let mut session = session();
    let page = a_page(&mut session, "both");
    let bates = "<<Bates Number#4#1#B#>>";
    session.execute("pdf.page.header", &json!({ "page": page, "left": bates })).expect("the header is drawn");
    session
        .execute("pdf.page.footer", &json!({ "page": page, "right": bates }))
        .expect("the footer is drawn");
    let outcome = session
        .execute("pdf.page.marks.bates.remove", &json!({ "page": page }))
        .expect("the Bates marks are taken away");
    assert_eq!(outcome.data["removed"], json!(2), "both marks are removed: {outcome:?}");
    let after = the_content(&session);
    assert!(!after.contains("Tj"), "and no text of them is left: {after}");
}
