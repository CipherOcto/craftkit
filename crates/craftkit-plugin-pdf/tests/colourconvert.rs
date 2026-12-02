//! The **colours of a page**: they can be converted, and the
//! conversion is written into the document.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-pdfcolourconvert-{name}-{}", std::process::id()))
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

/// A file of **one page** that paints in red, in gray and in black.
fn a_page_that_paints() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R >>".to_string()),
        (4, "<< /Length 28 >>\nstream\n1 0 0 rg 0.5 g 0 0 0 1 k\nendstream".to_string()),
    ])
}

/// Load a file into the document.
fn load(session: &mut Session, name: &str) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, a_page_that_paints()).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
}

/// The **content** of the page, as it is written.
fn content_of(session: &Session) -> String {
    let page = session
        .document()
        .walk()
        .find(|node| {
            crate_entries(session, node.id)
                .iter()
                .any(|(key, value)| key == "Type" && value.as_str() == Some("Page"))
        })
        .expect("the page is there");
    let content = crate_entries(session, page.id)
        .into_iter()
        .find(|(key, _)| key == "Contents")
        .map(|(_, value)| value)
        .expect("the page has content");
    let number = content["ref"][0].as_f64().expect("the reference is a number") as u64;
    let stream = session
        .document()
        .walk()
        .find(|held| held.data.get("object").and_then(|held| held.as_u64()) == Some(number))
        .expect("the stream is there");
    let path = stream.stream.clone().expect("the stream has bytes");
    std::fs::read_to_string(path).expect("the bytes are read")
}

/// The **entries** of a node.
fn crate_entries(session: &Session, node: u64) -> Vec<(String, Json)> {
    let data = &session.document().node(node).expect("the node is there").data;
    data.get("entries")
        .and_then(|list| list.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|entry| {
                    let pair = entry.as_array()?;
                    Some((pair.first()?.as_str()?.to_string(), pair.get(1)?.clone()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The colours of a page can be converted into **gray**.
#[test]
fn the_colours_of_a_page_can_be_converted_into_gray() {
    let mut session = session();
    load(&mut session, "gray");
    let outcome =
        session.execute("pdf.colour.convert", &json!({ "to": "gray" })).expect("the colours are converted");
    assert_eq!(outcome.data["colours"], json!(2), "and the answer says how many were converted");
    assert_eq!(outcome.data["pages"], json!(1), "and on how many pages");
    let content = content_of(&session);
    assert!(!content.contains(" rg"), "and the page paints in no red, green and blue");
    assert!(!content.contains(" k"), "and in no CMYK");
    assert!(content.contains(" g"), "and it paints in gray");
}

/// The colours of a page can be converted into **CMYK**.
#[test]
fn the_colours_of_a_page_can_be_converted_into_cmyk() {
    let mut session = session();
    load(&mut session, "cmyk");
    session.execute("pdf.colour.convert", &json!({ "to": "cmyk" })).expect("the colours are converted");
    let content = content_of(&session);
    assert!(!content.contains(" rg"), "and the page paints in no red, green and blue");
    assert!(content.contains(" k"), "and it paints in CMYK");
    assert!(content.contains("0 0 0 1 k"), "and black stays black");
}

/// The colours of a page can be converted into **red, green and blue**.
#[test]
fn the_colours_of_a_page_can_be_converted_into_rgb() {
    let mut session = session();
    load(&mut session, "rgb");
    session.execute("pdf.colour.convert", &json!({ "to": "rgb" })).expect("the colours are converted");
    let content = content_of(&session);
    assert!(!content.contains(" g\n"), "and the page paints in no gray");
    assert!(content.contains(" rg"), "and it paints in red, green and blue");
}

/// A target that is **not one of the three** is refused.
#[test]
fn a_target_that_is_not_one_of_the_three_is_refused() {
    let mut session = session();
    load(&mut session, "target");
    let error = session
        .execute("pdf.colour.convert", &json!({ "to": "sepia" }))
        .expect_err("sepia is not a colour the tree names");
    assert!(error.to_string().contains("not a colour the tree names"), "and the error says why: {error}");
}
