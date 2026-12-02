//! The **number of a page**, stamped on the page.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-pdfpagenumbers-{name}-{}", std::process::id()))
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

/// A file of **two pages**, each with content of its own.
fn two_pages() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>".to_string()),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R >>".to_string()),
        (4, "<< /Length 5 >>\nstream\nBT (one) Tj ET\nendstream".to_string()),
        (5, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 6 0 R >>".to_string()),
        (6, "<< /Length 5 >>\nstream\nBT (two) Tj ET\nendstream".to_string()),
    ])
}

/// Load a file into the document.
fn load(session: &mut Session, name: &str) {
    let directory = directory(name);
    let path = format!("{directory}/file.pdf");
    std::fs::write(&path, two_pages()).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
}

/// The **node** of the page with the given **object number**.
fn page_node(session: &Session, number: u64) -> u64 {
    session
        .document()
        .walk()
        .find(|node| node.data.get("object").and_then(|held| held.as_u64()) == Some(number))
        .expect("the page is there")
        .id
}

/// The **content** of a page, as it is written.
fn content_of(session: &Session, page: u64) -> String {
    let node = session.document().node(page).expect("the page is there");
    let entries = crate_entries(session, page);
    let content = entries
        .iter()
        .find(|(key, _)| key == "Contents")
        .map(|(_, value)| value.clone())
        .expect("the page has content");
    let number = content["ref"][0].as_f64().expect("the reference is a number") as u64;
    let stream = session
        .document()
        .walk()
        .find(|held| held.data.get("object").and_then(|held| held.as_u64()) == Some(number))
        .expect("the stream is there");
    let path = stream.stream.clone().expect("the stream has bytes");
    let _ = node;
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

/// The pages are **numbered**, and the number is stamped on the page.
#[test]
fn the_pages_are_numbered_and_the_number_is_stamped_on_the_page() {
    let mut session = session();
    load(&mut session, "numbered");
    let outcome = session.execute("pdf.marks.number", &json!({})).expect("the pages are numbered");
    assert_eq!(outcome.data["count"], json!(2), "and both pages are numbered");
    let pages = outcome.data["pages"].as_array().expect("the pages are a list");
    assert_eq!(pages[0]["number"], json!("1"), "and the first page takes the first number");
    assert_eq!(pages[1]["number"], json!("2"), "and the second page takes the second");
    // The number is **in the content** of the page.
    let first = page_node(&session, 3);
    let content = content_of(&session, first);
    assert!(content.contains("(1) Tj"), "and the number is written into the page");
    assert!(content.contains("PCHelv"), "and the font of the tree is named");
    // And the page has the **font** in its resources.
    let resources = crate_entries(&session, first)
        .into_iter()
        .find(|(key, _)| key == "Resources")
        .map(|(_, value)| value)
        .expect("the page has resources");
    let fonts = resources["entries"]
        .as_array()
        .expect("the resources have entries")
        .iter()
        .filter_map(|entry| entry.as_array())
        .find(|pair| pair.first().and_then(|key| key.as_str()) == Some("Font"))
        .cloned()
        .expect("the resources have fonts");
    let fonts = fonts[1]["entries"].as_array().expect("the fonts are a list").clone();
    assert!(
        fonts
            .iter()
            .filter_map(|entry| entry.as_array())
            .any(|pair| pair.first().and_then(|key| key.as_str()) == Some("PCHelv")),
        "and the page has the font of the tree"
    );
}

/// The **first number** may be chosen.
#[test]
fn the_first_number_may_be_chosen() {
    let mut session = session();
    load(&mut session, "start");
    let outcome =
        session.execute("pdf.marks.number", &json!({ "start": 5 })).expect("the pages are numbered");
    let pages = outcome.data["pages"].as_array().expect("the pages are a list");
    assert_eq!(pages[0]["number"], json!("5"), "and the first page takes the number asked for");
    assert_eq!(pages[1]["number"], json!("6"), "and the page after it is one more");
}

/// One page may be **named**, and only that page is numbered.
#[test]
fn one_page_may_be_named() {
    let mut session = session();
    load(&mut session, "one");
    let second = page_node(&session, 5);
    let outcome =
        session.execute("pdf.marks.number", &json!({ "page": second })).expect("the page is numbered");
    assert_eq!(outcome.data["count"], json!(1), "and one page is numbered");
    let pages = outcome.data["pages"].as_array().expect("the pages are a list");
    assert_eq!(pages[0]["number"], json!("2"), "and the number is the one the page has");
    let first = page_node(&session, 3);
    assert!(!content_of(&session, first).contains("(1) Tj"), "and the other page is left alone");
}

/// A place that is **not two numbers** is refused.
#[test]
fn a_place_that_is_not_two_numbers_is_refused() {
    let mut session = session();
    load(&mut session, "place");
    let error = session
        .execute("pdf.marks.number", &json!({ "at": [10] }))
        .expect_err("the place of the number is two numbers");
    assert!(error.to_string().contains("two numbers"), "and the error says why: {error}");
}
