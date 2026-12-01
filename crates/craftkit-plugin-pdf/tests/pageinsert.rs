//! The **blank page**: a page with nothing on it, put where it was
//! asked for.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-pdfpageinsert-{name}-{}", std::process::id()))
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

/// A file of **two pages**, of two different sizes.
fn two_pages() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_string()),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>".to_string()),
        (4, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>".to_string()),
    ])
}

/// A file of **two pages**, and neither of them has a box.
fn pages_without_boxes() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_string()),
        (3, "<< /Type /Page /Parent 2 0 R >>".to_string()),
        (4, "<< /Type /Page /Parent 2 0 R >>".to_string()),
    ])
}

/// A file of **three pages**, in a tree that has a node below the root.
///
/// The node holds two of the pages, and a **box** of its own that the
/// pages under it inherit.
fn nested_pages() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R 8 0 R] /Count 3 /MediaBox [0 0 595 842] >>".to_string()),
        (
            3,
            "<< /Type /Pages /Parent 2 0 R /Kids [4 0 R 5 0 R] /Count 2 /MediaBox [0 0 200 200] >>"
                .to_string(),
        ),
        (4, "<< /Type /Page /Parent 3 0 R >>".to_string()),
        (5, "<< /Type /Page /Parent 3 0 R >>".to_string()),
        (8, "<< /Type /Page /Parent 2 0 R >>".to_string()),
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

/// The **entries** of a node.
fn entries(session: &Session, node: u64) -> Vec<(String, Json)> {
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

/// The **entry** of a node, if it has one.
fn entry(session: &Session, node: u64, key: &str) -> Option<Json> {
    entries(session, node).into_iter().find(|(name, _)| name == key).map(|(_, value)| value)
}

/// The **root** of the tree of pages: the node the catalog names.
fn root(session: &Session) -> u64 {
    let catalog = session
        .document()
        .walk()
        .find(|node| {
            entries(session, node.id)
                .iter()
                .any(|(key, value)| key == "Type" && value.as_str() == Some("Catalog"))
        })
        .expect("the catalog is there");
    let pages = entry(session, catalog.id, "Pages").expect("the catalog names the tree of pages");
    let number = pages["ref"][0].as_f64().expect("the reference is a number") as u64;
    session
        .document()
        .walk()
        .find(|node| node.data.get("object").and_then(|number| number.as_u64()) == Some(number))
        .expect("the root is there")
        .id
}

/// The **object numbers** the root's kids hold.
fn kids(session: &Session) -> Vec<u64> {
    entry(session, root(session), "Kids")
        .and_then(|kids| kids.as_array().cloned())
        .expect("the root holds kids")
        .iter()
        .filter_map(|kid| kid["ref"][0].as_f64().map(|number| number as u64))
        .collect()
}

/// The blank page takes the number it was asked for.
#[test]
fn the_blank_page_takes_the_number_it_was_asked_for() {
    let mut session = session();
    load(&mut session, "at", two_pages());
    let outcome =
        session.execute("pdf.page.blank.insert", &json!({ "at": 2 })).expect("the blank page is inserted");
    assert_eq!(outcome.data["at"], json!(2), "and the answer says where it was asked for");
    assert_eq!(outcome.data["number"], json!(2), "and that is the number it takes");
    let kids = kids(&session);
    assert_eq!(kids.len(), 3, "and the document has three pages");
    assert_eq!(kids[0], 3, "and the first page is the first");
    assert_eq!(
        kids[1],
        outcome.data["object"].as_u64().expect("the page has an object number"),
        "and the blank page is the second"
    );
    assert_eq!(kids[2], 4, "and the page that was second is the third");
}

/// The size of the blank page is the size of the page **next to it**.
#[test]
fn the_size_of_the_blank_page_is_the_size_of_the_page_next_to_it() {
    let mut session = session();
    load(&mut session, "size", two_pages());
    let outcome =
        session.execute("pdf.page.blank.insert", &json!({ "at": 3 })).expect("the blank page is inserted");
    assert_eq!(outcome.data["width"], json!(200.0), "and the width is the width of the page before it");
    assert_eq!(outcome.data["height"], json!(300.0), "and the height is the height of the page before it");
    let copy = outcome.data["page"].as_u64().expect("the page is a node");
    assert_eq!(
        entry(&session, copy, "MediaBox"),
        Some(json!([0.0, 0.0, 200.0, 300.0])),
        "and the box of the blank page says so"
    );
}

/// A size that is **asked for** is the size the caller wanted.
#[test]
fn a_size_that_is_asked_for_is_the_size_the_caller_wanted() {
    let mut session = session();
    load(&mut session, "asked", two_pages());
    let outcome = session
        .execute("pdf.page.blank.insert", &json!({ "at": 1, "width": 100, "height": 200 }))
        .expect("the blank page is inserted");
    assert_eq!(outcome.data["width"], json!(100.0), "and the width is the one asked for");
    assert_eq!(outcome.data["height"], json!(200.0), "and the height is the one asked for");
    let copy = outcome.data["page"].as_u64().expect("the page is a node");
    assert_eq!(
        entry(&session, copy, "MediaBox"),
        Some(json!([0.0, 0.0, 100.0, 200.0])),
        "and the box of the blank page says so"
    );
}

/// A size that is **not a size** is refused.
#[test]
fn a_size_that_is_not_a_size_is_refused() {
    let mut session = session();
    load(&mut session, "notsize", two_pages());
    let error = session
        .execute("pdf.page.blank.insert", &json!({ "at": 1, "width": 0, "height": 200 }))
        .expect_err("a page of no width is not a page");
    assert!(error.to_string().contains("between 1 and 14400"), "and the error says why: {error}");
    let error = session
        .execute("pdf.page.blank.insert", &json!({ "at": 1, "width": 100 }))
        .expect_err("a page has a width and a height, or neither");
    assert!(error.to_string().contains("a width and a height"), "and the error says why: {error}");
}

/// A number that is **not one of the pages** is refused.
#[test]
fn a_number_that_is_not_one_of_the_pages_is_refused() {
    let mut session = session();
    load(&mut session, "outside", two_pages());
    let error = session
        .execute("pdf.page.blank.insert", &json!({ "at": 0 }))
        .expect_err("there is no page before the first one");
    assert!(error.to_string().contains("cannot land at 0"), "and the error says why: {error}");
    let error = session
        .execute("pdf.page.blank.insert", &json!({ "at": 99 }))
        .expect_err("the blank page cannot land outside the pages");
    assert!(error.to_string().contains("cannot land at 99"), "and the error says why: {error}");
}

/// A document whose pages have **no box** has no size to give.
#[test]
fn a_document_whose_pages_have_no_box_has_no_size_to_give() {
    let mut session = session();
    load(&mut session, "nobox", pages_without_boxes());
    let error = session
        .execute("pdf.page.blank.insert", &json!({ "at": 1 }))
        .expect_err("a blank page has no size of its own");
    assert!(error.to_string().contains("no box"), "and the error says why: {error}");
}

/// The blank page goes into the **tree of pages**, and the tree is
/// written flat afterwards.
#[test]
fn the_blank_page_goes_into_the_tree_of_pages() {
    let mut session = session();
    load(&mut session, "flat", nested_pages());
    let outcome =
        session.execute("pdf.page.blank.insert", &json!({ "at": 2 })).expect("the blank page is inserted");
    let kids = kids(&session);
    assert_eq!(kids.len(), 4, "and the root holds every page");
    assert_eq!(kids[0], 4, "and the first page is the first");
    assert_eq!(
        kids[1],
        outcome.data["object"].as_u64().expect("the page has an object number"),
        "and the blank page is the second"
    );
    assert_eq!(kids[2], 5, "and the page that was second is the third");
    assert_eq!(kids[3], 8, "and the page that was third is the fourth");
    // The size was taken from the page next to it, and that page had
    // no box of its own: it inherited one.
    assert_eq!(outcome.data["width"], json!(200.0), "and the width is the width it inherited");
    assert_eq!(outcome.data["height"], json!(200.0), "and the height is the height it inherited");
}
