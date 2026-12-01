//! The **order of the pages**: moving a page, and reversing them.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-pdfpageorder-{name}-{}", std::process::id()))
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
    let size = objects.len() as u32 + 1;
    file.extend_from_slice(format!("xref\n0 {size}\n").as_bytes());
    file.extend_from_slice(b"0000000000 65535 f\r\n");
    for offset in &offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(b"trailer\n<< /Size ");
    file.extend_from_slice(size.to_string().as_bytes());
    file.extend_from_slice(b" /Root 1 0 R >>\nstartxref\n");
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    file
}

/// A file of **three pages**, in one tree.
fn three_pages() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R] /Count 3 >>".to_string()),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R >>".to_string()),
        (4, "<< /Length 5 >>\nstream\nBT (one) Tj ET\nendstream".to_string()),
        (5, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 6 0 R >>".to_string()),
        (6, "<< /Length 5 >>\nstream\nBT (two) Tj ET\nendstream".to_string()),
        (7, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 8 0 R >>".to_string()),
        (8, "<< /Length 6 >>\nstream\nBT (three) Tj ET\nendstream".to_string()),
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
        (4, "<< /Type /Page /Parent 3 0 R /Contents 6 0 R >>".to_string()),
        (5, "<< /Type /Page /Parent 3 0 R /Contents 7 0 R >>".to_string()),
        (6, "<< /Length 5 >>\nstream\nBT (one) Tj ET\nendstream".to_string()),
        (7, "<< /Length 5 >>\nstream\nBT (two) Tj ET\nendstream".to_string()),
        (8, "<< /Type /Page /Parent 2 0 R /Contents 9 0 R >>".to_string()),
        (9, "<< /Length 6 >>\nstream\nBT (three) Tj ET\nendstream".to_string()),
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

/// The **object number** a reference names.
fn ref_number(value: &Json) -> Option<u64> {
    let number = value["ref"][0].as_f64()?;
    if !number.is_finite() || number < 0.0 || number.fract() != 0.0 {
        return None;
    }
    Some(number as u64)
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
    let number = ref_number(&pages).expect("the reference is a number");
    session
        .document()
        .walk()
        .find(|node| node.data.get("object").and_then(|number| number.as_u64()) == Some(number))
        .expect("the root is there")
        .id
}

/// The **pages** of the document, in the order of the tree.
fn pages_in_order(session: &Session) -> Vec<u64> {
    let mut out: Vec<u64> = Vec::new();
    walk_pages(session, root(session), &mut out, 0);
    out
}

/// The pages **below** a node, in the order of its kids.
fn walk_pages(session: &Session, node: u64, out: &mut Vec<u64>, depth: usize) {
    if depth > 32 {
        return;
    }
    if entries(session, node).iter().any(|(key, value)| key == "Type" && value.as_str() == Some("Page")) {
        out.push(node);
        return;
    }
    let kids: Vec<u64> = entry(session, node, "Kids")
        .and_then(|kids| kids.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(ref_number)
        .collect();
    for kid in kids {
        let Some(child) = session
            .document()
            .walk()
            .find(|node| node.data.get("object").and_then(|number| number.as_u64()) == Some(kid))
            .map(|node| node.id)
        else {
            continue;
        };
        walk_pages(session, child, out, depth + 1);
    }
}

/// The **node** of the page with the given **object number**.
fn page_node(session: &Session, number: u64) -> u64 {
    session
        .document()
        .walk()
        .find(|node| node.data.get("object").and_then(|number| number.as_u64()) == Some(number))
        .expect("the page is there")
        .id
}

/// A page can be **moved** to another place in the order of the pages.
#[test]
fn a_page_can_be_moved_to_another_place() {
    let mut session = session();
    load(&mut session, "moved", three_pages());
    let pages = pages_in_order(&session);
    assert_eq!(pages.len(), 3, "the document has three pages");
    let outcome =
        session.execute("pdf.pages.move", &json!({ "page": pages[2], "to": 1 })).expect("the page is moved");
    assert_eq!(outcome.data["from"], json!(3), "and the answer says where it was");
    assert_eq!(outcome.data["to"], json!(1), "and where it is");
    let order = pages_in_order(&session);
    assert_eq!(order, vec![pages[2], pages[0], pages[1]], "and the order of the pages is the new one");
}

/// A page cannot land **outside** the pages.
#[test]
fn a_page_cannot_land_outside_the_pages() {
    let mut session = session();
    load(&mut session, "outside", three_pages());
    let pages = pages_in_order(&session);
    let error = session
        .execute("pdf.pages.move", &json!({ "page": pages[0], "to": 9 }))
        .expect_err("a page cannot land outside the pages");
    assert!(error.to_string().contains("cannot land at 9"), "and the error says why: {error}");
    let error = session
        .execute("pdf.pages.move", &json!({ "page": pages[0], "to": 0 }))
        .expect_err("there is no page before the first one");
    assert!(error.to_string().contains("cannot land at 0"), "and the error says why: {error}");
}

/// A place that is not a whole number is refused.
#[test]
fn a_place_that_is_not_a_whole_number_is_refused() {
    let mut session = session();
    load(&mut session, "whole", three_pages());
    let pages = pages_in_order(&session);
    let error = session
        .execute("pdf.pages.move", &json!({ "page": pages[0], "to": 1.5 }))
        .expect_err("a page takes a whole number");
    assert!(error.to_string().contains("whole number"), "and the error says why: {error}");
}

/// A node that is not a page of the document is refused.
#[test]
fn a_node_that_is_not_a_page_is_refused() {
    let mut session = session();
    load(&mut session, "notapage", three_pages());
    let tree = root(&session);
    let error = session
        .execute("pdf.pages.move", &json!({ "page": tree, "to": 1 }))
        .expect_err("the root is not a page");
    assert!(error.to_string().contains("is not a page of the document"), "and the error says why: {error}");
}

/// The tree of pages is written **flat**, and what a page inherited is
/// written on the page.
#[test]
fn the_tree_is_written_flat_and_the_inherited_is_written_down() {
    let mut session = session();
    load(&mut session, "flat", nested_pages());
    let pages = pages_in_order(&session);
    assert_eq!(pages.len(), 3, "the document has three pages");
    let first = page_node(&session, 4);
    let last = page_node(&session, 8);
    session.execute("pdf.pages.move", &json!({ "page": last, "to": 1 })).expect("the page is moved");
    // The root holds every page, in the new order.
    let root = root(&session);
    let kids: Vec<u64> = entry(&session, root, "Kids")
        .and_then(|kids| kids.as_array().cloned())
        .expect("the root holds kids")
        .iter()
        .filter_map(ref_number)
        .collect();
    assert_eq!(kids, vec![8, 4, 5], "and the root holds the pages in the new order");
    // The page that was under the node keeps the box it inherited.
    assert_eq!(
        entry(&session, first, "MediaBox"),
        Some(json!([0.0, 0.0, 200.0, 200.0])),
        "and the box of the node is written on the page"
    );
    // The root keeps its own box: a page under it still inherits it.
    assert_eq!(
        entry(&session, root, "MediaBox"),
        Some(json!([0.0, 0.0, 595.0, 842.0])),
        "and the root keeps the box it holds"
    );
    assert_eq!(
        entry(&session, last, "MediaBox"),
        None,
        "and the page under the root does not have it written on it"
    );
    // Every page names the root as its parent.
    for page in [page_node(&session, 4), page_node(&session, 5), page_node(&session, 8)] {
        let parent = entry(&session, page, "Parent").expect("the page names its parent");
        assert_eq!(parent["ref"][0].as_u64(), Some(2), "and the parent is the root");
    }
    // The node that was in the tree names no pages any more.
    let node = page_node(&session, 3);
    assert_eq!(
        entry(&session, node, "Kids"),
        Some(json!([])),
        "and the node that is gone from the tree holds no pages"
    );
}

/// The pages can be **reversed**.
#[test]
fn the_pages_can_be_reversed() {
    let mut session = session();
    load(&mut session, "reversed", three_pages());
    let pages = pages_in_order(&session);
    let outcome = session.execute("pdf.pages.reverse", &json!({})).expect("the pages are reversed");
    assert_eq!(outcome.data["pages"], json!(3), "and the answer says how many were reversed");
    assert_eq!(
        pages_in_order(&session),
        vec![pages[2], pages[1], pages[0]],
        "and the order is the other one"
    );
}

/// The pages that are named are reversed **among their places**.
#[test]
fn the_pages_that_are_named_are_reversed_among_their_places() {
    let mut session = session();
    load(&mut session, "named", three_pages());
    let pages = pages_in_order(&session);
    session
        .execute("pdf.pages.reverse", &json!({ "pages": [pages[0], pages[2]] }))
        .expect("the pages are reversed");
    assert_eq!(
        pages_in_order(&session),
        vec![pages[2], pages[1], pages[0]],
        "and the pages that were not named stay where they are"
    );
}

/// Reversing **one** page changes nothing, and is refused.
#[test]
fn reversing_one_page_is_refused() {
    let mut session = session();
    load(&mut session, "one", three_pages());
    let pages = pages_in_order(&session);
    let error = session
        .execute("pdf.pages.reverse", &json!({ "pages": [pages[0]] }))
        .expect_err("reversing one page changes nothing");
    assert!(error.to_string().contains("at least two pages"), "and the error says why: {error}");
}

/// A document with **no tree of pages** has no order to move a page in.
#[test]
fn a_document_with_no_tree_of_pages_has_no_order() {
    let mut session = session();
    let directory = directory("notree");
    let path = format!("{directory}/file.pdf");
    let file = a_file(&[(1, "<< /Type /Catalog >>".to_string())]);
    std::fs::write(&path, file).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    let error = session
        .execute("pdf.pages.move", &json!({ "page": 1, "to": 1 }))
        .expect_err("a document with no tree of pages has no order");
    assert!(error.to_string().contains("no tree of pages"), "and the error says why: {error}");
}
