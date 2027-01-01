//! A **suggested outline**: the headings of a document, proposed and not written.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-outlinesuggest-{name}-{}", std::process::id()))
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

/// Load a file into the document, and give the **page** it holds.
fn load(session: &mut Session, name: &str, file: &[u8]) -> u64 {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, file).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    the_page(session)
}

/// The **page** of the document: the node whose type is `Page`.
fn the_page(session: &Session) -> u64 {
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

/// A file of one page whose **content** is given, with Helvetica and
/// Helvetica-Bold as its fonts.
fn a_page_file(content: &str) -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R /F2 5 0 R >> >> /Contents 6 0 R >>"
                .to_string(),
        ),
        (4, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string()),
        (5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_string()),
        (6, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len())),
    ])
}

/// The suggestion, as the command reads it.
fn suggest(session: &mut Session) -> Json {
    let outcome = session.execute("pdf.outline.suggest", &json!({})).expect("the outline is suggested");
    outcome.data.clone()
}

/// The **entries** of a suggestion, as `(level, title, page)`.
fn entries_of(suggestion: &Json) -> Vec<(u64, String, u64)> {
    suggestion["entries"]
        .as_array()
        .expect("the entries are a list")
        .iter()
        .map(|entry| {
            (
                entry["level"].as_u64().expect("the level is a number"),
                entry["title"].as_str().expect("the title is text").to_string(),
                entry["page"].as_u64().expect("the page is a node"),
            )
        })
        .collect()
}

/// The **layout** gives the headings by size and weight, joins a wrapped
/// heading and leaves a caption out.
#[test]
fn the_layout_suggests_a_nested_outline() {
    let mut session = session();
    let content = "\
BT /F1 20 Tf 1 0 0 1 72 760 Tm (Getting started) Tj ET\n\
BT /F1 20 Tf 1 0 0 1 72 738 Tm (with the toolkit) Tj ET\n\
BT /F1 11 Tf 1 0 0 1 72 700 Tm (Body text that runs on for a good many characters) Tj ET\n\
BT /F1 11 Tf 1 0 0 1 72 684 Tm (and more of the same paragraph in the body style) Tj ET\n\
BT /F1 11 Tf 1 0 0 1 72 668 Tm (which carries the most characters of the page) Tj ET\n\
BT /F1 11 Tf 1 0 0 1 72 652 Tm (so the body is eleven point regular text) Tj ET\n\
BT /F2 11 Tf 1 0 0 1 72 620 Tm (Installing) Tj ET\n\
BT /F2 16 Tf 1 0 0 1 72 580 Tm (Figure 3: The toolkit) Tj ET\n";
    let page = load(&mut session, "layout", &a_page_file(content));
    let suggestion = suggest(&mut session);
    assert_eq!(suggestion["source"], json!("layout"), "the headings came from the layout");
    assert_eq!(suggestion["inferred"], json!(true), "and the answer says they were inferred");
    assert_eq!(suggestion["pages"], json!(1), "one page was read");
    assert_eq!(suggestion["pages_read"], json!(1), "and its text was read");
    assert_eq!(suggestion["truncated"], json!(false), "nothing was capped");
    assert_eq!(
        entries_of(&suggestion),
        vec![(1, "Getting started with the toolkit".to_string(), page), (2, "Installing".to_string(), page),],
        "the wrapped heading is one level-1 bookmark and the bold one is level 2"
    );
    assert_eq!(
        suggestion["entries"][0]["top"],
        json!(780.0),
        "the bookmark goes to the top of its first line"
    );
}

/// The **tagged** headings are suggested when the document has a
/// structure tree, and the layout is not guessed at.
#[test]
fn the_structure_suggests_the_headings_and_wins_over_the_layout() {
    let mut session = session();
    let content = "BT /F1 24 Tf 1 0 0 1 72 760 Tm (A layout heading) Tj ET\n";
    let file = a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 4 0 R >> >> /Contents 6 0 R >>"
                .to_string(),
        ),
        (4, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string()),
        (5, "<< /Type /StructTreeRoot /K 7 0 R >>".to_string()),
        (6, format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len())),
        (7, "<< /S /Document /K [8 0 R 9 0 R] >>".to_string()),
        (8, "<< /S /H1 /T (the heading) /Pg 3 0 R >>".to_string()),
        (9, "<< /S /H2 /T (a section) /Pg 3 0 R >>".to_string()),
    ]);
    let page = load(&mut session, "tagged", &file);
    let suggestion = suggest(&mut session);
    assert_eq!(suggestion["source"], json!("structure"), "the headings came from the tree");
    assert_eq!(suggestion["inferred"], json!(false), "and nothing was inferred");
    assert_eq!(
        entries_of(&suggestion),
        vec![(1, "the heading".to_string(), page), (2, "a section".to_string(), page)],
        "the tagged headings are proposed"
    );
}

/// Reading a suggestion **changes nothing**: the document is the same
/// and no outline is written.
#[test]
fn reading_a_suggestion_changes_nothing() {
    let mut session = session();
    let content = "BT /F1 20 Tf 1 0 0 1 72 760 Tm (A heading) Tj ET\n\
BT /F1 11 Tf 1 0 0 1 72 700 Tm (Body text that runs on for a good many characters) Tj ET\n";
    load(&mut session, "quiet", &a_page_file(content));
    let before = session.revision();
    let document = session.document().to_json();
    let first = suggest(&mut session);
    let second = suggest(&mut session);
    assert_eq!(first, second, "the suggestion is the same twice");
    assert_eq!(session.revision(), before, "the revision did not move");
    assert_eq!(session.document().to_json(), document, "the document is unchanged");
    let error =
        session.execute("pdf.outline.read", &json!({})).expect_err("the document still has no outline");
    assert!(error.to_string().contains("no outline"), "the error says so: {error}");
}

/// A document with **no heading** suggests nothing, and says where it
/// looked.
#[test]
fn a_document_with_no_heading_suggests_nothing() {
    let mut session = session();
    let content = "BT /F1 11 Tf 1 0 0 1 72 700 Tm (Just body text in one regular style) Tj ET\n";
    load(&mut session, "none", &a_page_file(content));
    let suggestion = suggest(&mut session);
    assert_eq!(suggestion["source"], json!("layout"), "it looked at the layout");
    assert_eq!(suggestion["entries"], json!([]), "and found no heading");
    assert_eq!(suggestion["inferred"], json!(true), "the answer is an inference");
}
