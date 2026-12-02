//! The **text of a page** can be read as characters, and what is read
//! is the characters on the page.
//!
//! A character the tree cannot map is **uncertain**, and the characters
//! drawn in a picture are not read at all: the tree has no recognition
//! model, and it does not guess.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-ocr-{name}-{}", std::process::id()))
        .expect("the directory is made");
    path.to_string_lossy().to_string()
}

/// The **map** of a font: it says what each code stands for.
fn a_cmap() -> String {
    let mut text = String::new();
    text.push_str("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n");
    text.push_str("/CMapName /A-H def\n1 begincodespacerange\n<00> <ff>\nendcodespacerange\n");
    text.push_str("2 beginbfchar\n<41> <0048>\n<42> <0049>\nendbfchar\n");
    text.push_str("endcmap\nend\nend\n");
    text
}

/// A file with **three pages**: one with a font that has a map, one with
/// a font that has none, and one with nothing at all.
fn a_file() -> Vec<u8> {
    let mut file: Vec<u8> = Vec::new();
    file.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets: Vec<usize> = Vec::new();
    let one = "BT /F1 24 Tf 72 720 Td (AB) Tj ET";
    let two = "BT /F1 24 Tf 72 720 Td (AB) Tj ET";
    let cmap = a_cmap();
    for (number, body) in [
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R 6 0 R 9 0 R] /Count 3 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_string(),
        ),
        (4, format!("<< /Length {} >>\nstream\n{one}\nendstream", one.len())),
        (5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /ToUnicode 11 0 R >>".to_string()),
        (
            6,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 7 0 R \
             /Resources << /Font << /F1 8 0 R >> >> >>"
                .to_string(),
        ),
        (7, format!("<< /Length {} >>\nstream\n{two}\nendstream", two.len())),
        (8, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string()),
        (9, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>".to_string()),
    ] {
        offsets.push(file.len());
        file.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    // The **map** of the font of the first page.
    offsets.push(file.len());
    file.extend_from_slice(
        format!("10 0 obj\n<< /Length {} >>\nstream\n{cmap}endstream", cmap.len()).as_bytes(),
    );
    file.extend_from_slice(b"endobj\n");
    // The **map** is object eleven, as the font says.
    offsets.push(file.len());
    file.extend_from_slice(
        format!("11 0 obj\n<< /Length {} >>\nstream\n{cmap}endstream", cmap.len()).as_bytes(),
    );
    file.extend_from_slice(b"endobj\n");
    let table_at = file.len();
    file.extend_from_slice(b"xref\n0 12\n");
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(b"trailer\n<< /Size 12 /Root 1 0 R >>\nstartxref\n");
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    file
}

/// Load the file, and give the **pages** it holds.
fn a_document(session: &mut Session, name: &str) -> Vec<u64> {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_file()).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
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

/// The characters read are the characters on the page.
#[test]
fn the_characters_read_are_the_characters_on_the_page() {
    let mut session = a_session();
    let pages = a_document(&mut session, "read");
    let outcome =
        session.execute("pdf.text.ocr", &json!({ "page": pages[0] })).expect("the characters are read");
    assert_eq!(outcome.data["characters"], json!(2), "two characters are read: {outcome:?}");
    let pieces = outcome.data["pieces"].as_array().expect("the pieces are listed");
    assert_eq!(pieces.len(), 1, "and they are one piece: {outcome:?}");
    assert_eq!(pieces[0]["text"], json!("HI"), "and they are the characters of the page: {outcome:?}");
}

/// A character the tree cannot map is **uncertain**, and not a fact.
#[test]
fn text_that_cannot_be_read_is_reported_as_uncertain() {
    let mut session = a_session();
    let pages = a_document(&mut session, "uncertain");
    let outcome =
        session.execute("pdf.text.ocr", &json!({ "page": pages[1] })).expect("the characters are read");
    assert_eq!(outcome.data["uncertain"], json!(1), "one piece is uncertain: {outcome:?}");
    assert_eq!(outcome.data["certain"], json!(0), "and none is certain: {outcome:?}");
    let pieces = outcome.data["pieces"].as_array().expect("the pieces are listed");
    assert_eq!(pieces[0]["certain"], json!(false), "and it says so: {outcome:?}");
}

/// A page with **nothing to read** says so, and is not a page of empty
/// text.
#[test]
fn a_page_with_nothing_to_read_says_so() {
    let mut session = a_session();
    let pages = a_document(&mut session, "nothing");
    let outcome = session.execute("pdf.text.ocr", &json!({ "page": pages[2] })).expect("the answer is given");
    assert_eq!(outcome.data["read"], json!(false), "there is nothing to read: {outcome:?}");
    assert_eq!(outcome.data["characters"], json!(0), "and no characters: {outcome:?}");
    assert!(outcome.message.contains("nothing to read"), "and it says so: {outcome:?}");
}
