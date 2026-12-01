//! The **copy of a page**: a page of the document, and not a reference
//! to one.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-pdfpagecopy-{name}-{}", std::process::id()))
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
    for (number, _) in objects {
        let offset = offsets[objects.iter().position(|(held, _)| held == number).unwrap_or(0)];
        file.extend_from_slice(format!("{offset:010} 00000 n\r\n").as_bytes());
    }
    file.extend_from_slice(b"trailer\n<< /Size ");
    file.extend_from_slice(size.to_string().as_bytes());
    file.extend_from_slice(b" /Root 1 0 R >>\nstartxref\n");
    file.extend_from_slice(table_at.to_string().as_bytes());
    file.extend_from_slice(b"\n%%EOF\n");
    file
}

/// A file of **two pages**, the first of them with an annotation.
fn two_pages() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>".to_string()),
        (
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Annots [7 0 R] >>"
                .to_string(),
        ),
        (4, "<< /Length 5 >>\nstream\nBT (one) Tj ET\nendstream".to_string()),
        (5, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 6 0 R >>".to_string()),
        (6, "<< /Length 5 >>\nstream\nBT (two) Tj ET\nendstream".to_string()),
        (7, "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /P 3 0 R >>".to_string()),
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

/// The **object number** a node holds.
fn object_of(session: &Session, node: u64) -> u64 {
    session
        .document()
        .node(node)
        .and_then(|node| node.data.get("object").and_then(|number| number.as_u64()))
        .expect("the node has an object number")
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

/// The **object number** a reference names.
fn ref_number(value: &Json) -> u64 {
    value["ref"][0].as_f64().expect("the reference is a number") as u64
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

/// The **node** of the page with the given **object number**.
fn page_node(session: &Session, number: u64) -> u64 {
    session
        .document()
        .walk()
        .find(|node| node.data.get("object").and_then(|number| number.as_u64()) == Some(number))
        .expect("the page is there")
        .id
}

/// The copy is a **page of the document**, and not a reference to one.
#[test]
fn the_copy_is_a_page_of_the_document() {
    let mut session = session();
    load(&mut session, "copy");
    let page = page_node(&session, 3);
    let outcome =
        session.execute("pdf.pages.duplicate", &json!({ "page": page })).expect("the page is copied");
    let copy = outcome.data["copy"].as_u64().expect("the copy is a node");
    assert_ne!(copy, page, "and the copy is a node of its own");
    assert_ne!(
        outcome.data["object"].as_u64(),
        Some(object_of(&session, page)),
        "and it has an object number of its own"
    );
    assert_eq!(outcome.data["number"], json!(2), "and it is the second page of the document");
    // The copy is in the **tree of pages**, right after the page it
    // came from.
    let kids = kids(&session);
    assert_eq!(kids.len(), 3, "and the tree holds three pages");
    assert_eq!(kids[0], object_of(&session, page), "and the page it came from is the first");
    assert_eq!(kids[1], object_of(&session, copy), "and the copy is the second");
    // The copy is a **page**: it says so.
    assert_eq!(
        entry(&session, copy, "Type"),
        Some(Json::String("Page".to_string())),
        "and the copy says what it is"
    );
    assert_eq!(
        entry(&session, copy, "Parent").and_then(|parent| parent["ref"][0].as_f64()),
        Some(2.0),
        "and it is under the tree of pages"
    );
}

/// The **content** of the copy is its own.
#[test]
fn the_content_of_the_copy_is_its_own() {
    let mut session = session();
    load(&mut session, "content");
    let page = page_node(&session, 3);
    let outcome =
        session.execute("pdf.pages.duplicate", &json!({ "page": page })).expect("the page is copied");
    let copy = outcome.data["copy"].as_u64().expect("the copy is a node");
    assert_eq!(outcome.data["streams"], json!(1), "and the answer says how many streams were copied");
    let original_content = entry(&session, page, "Contents").expect("the page holds its content");
    let copied_content = entry(&session, copy, "Contents").expect("the copy holds its content");
    assert_ne!(
        original_content["ref"][0].as_f64(),
        copied_content["ref"][0].as_f64(),
        "and the copy names a stream of its own"
    );
    // The **bytes** are the same, and they are in files of their own.
    let original_stream = page_node(&session, ref_number(&original_content));
    let copied_stream = page_node(&session, ref_number(&copied_content));
    let original_path = session.document().node(original_stream).and_then(|node| node.stream.clone());
    let copied_path = session.document().node(copied_stream).and_then(|node| node.stream.clone());
    let (original_path, copied_path) =
        (original_path.expect("the stream has bytes"), copied_path.expect("the copy has bytes"));
    assert_ne!(original_path, copied_path, "and the bytes are in a file of their own");
    assert_eq!(
        std::fs::read(&original_path).expect("the bytes are read"),
        std::fs::read(&copied_path).expect("the bytes are read"),
        "and they are the bytes of the page they came from"
    );
}

/// The **annotations** of a page belong to the page.
#[test]
fn the_annotations_of_a_page_belong_to_the_page() {
    let mut session = session();
    load(&mut session, "annots");
    let page = page_node(&session, 3);
    let outcome =
        session.execute("pdf.pages.duplicate", &json!({ "page": page })).expect("the page is copied");
    let copy = outcome.data["copy"].as_u64().expect("the copy is a node");
    assert_eq!(outcome.data["annotations"], json!(1), "and the answer says how many were left behind");
    assert_eq!(entry(&session, copy, "Annots"), None, "and the copy has no annotations");
    assert!(entry(&session, page, "Annots").is_some(), "and the page keeps the ones it had");
}

/// A page that is **not in a tree** has no place for its copy.
#[test]
fn a_page_that_is_not_in_a_tree_has_no_place_for_its_copy() {
    let mut session = session();
    let directory = directory("notree");
    let path = format!("{directory}/file.pdf");
    let file = a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string()),
        (3, "<< /Type /Page /MediaBox [0 0 595 842] >>".to_string()),
    ]);
    std::fs::write(&path, file).expect("the file is written");
    let into = format!("{directory}/streams");
    session.execute("pdf.file.load", &json!({ "path": path, "into": into })).expect("the file is loaded");
    let page = page_node(&session, 3);
    let error = session
        .execute("pdf.pages.duplicate", &json!({ "page": page }))
        .expect_err("a page that is not in a tree has no place for its copy");
    assert!(error.to_string().contains("not in a tree of pages"), "and the error says why: {error}");
}

/// A node that is **not a page** is refused.
#[test]
fn a_node_that_is_not_a_page_is_refused() {
    let mut session = session();
    load(&mut session, "notapage");
    let tree = root(&session);
    let error =
        session.execute("pdf.pages.duplicate", &json!({ "page": tree })).expect_err("the root is not a page");
    assert!(error.to_string().contains("is not a page of the document"), "and the error says why: {error}");
}
