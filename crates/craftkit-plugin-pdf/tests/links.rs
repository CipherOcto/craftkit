//! The **links** of a document: the annotations that go somewhere.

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
    let path = craftkit_scratch::dir(&format!("craftkit-v2-pdflinks-{name}-{}", std::process::id()))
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

/// A file of **two pages**.
fn two_pages() -> Vec<u8> {
    a_file(&[
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (2, "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_string()),
        (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>".to_string()),
        (4, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] >>".to_string()),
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

/// The **node** of the page with the given **object number**.
fn page_node(session: &Session, number: u64) -> u64 {
    session
        .document()
        .walk()
        .find(|node| node.data.get("object").and_then(|held| held.as_u64()) == Some(number))
        .expect("the page is there")
        .id
}

/// The **links** of the document, as the command answers them.
fn links(session: &mut Session) -> Vec<Json> {
    let outcome = session.execute("pdf.links.list", &json!({})).expect("the links are said");
    outcome.data["links"].as_array().expect("the links are a list").clone()
}

/// A link can be **added**, and it is **read** afterwards.
#[test]
fn a_link_can_be_added_and_it_is_read_afterwards() {
    let mut session = session();
    load(&mut session, "added");
    let page = page_node(&session, 3);
    let target = page_node(&session, 4);
    let outcome = session
        .execute("pdf.links.add", &json!({ "page": page, "rect": [10, 20, 110, 40], "to": target }))
        .expect("the link is added");
    let link = outcome.data["link"].as_u64().expect("the link is a node");
    assert_eq!(outcome.data["to"], json!(target), "and the answer says where it goes");
    let found = links(&mut session);
    assert_eq!(found.len(), 1, "and the document has one link");
    assert_eq!(found[0]["link"], json!(link), "and it is the link that was added");
    assert_eq!(found[0]["page"], json!(page), "and it is on the page it was put on");
    assert_eq!(found[0]["number"], json!(1), "and the page is the first of the document");
    assert_eq!(found[0]["to"], json!(target), "and it goes to the page it was told to go to");
    assert_eq!(found[0]["to_number"], json!(2), "and that page is the second of the document");
    assert_eq!(found[0]["rect"], json!([10.0, 20.0, 110.0, 40.0]), "and it covers the area it was given");
}

/// A link to a **web address** is read as a web address.
#[test]
fn a_link_to_a_web_address_is_read_as_a_web_address() {
    let mut session = session();
    load(&mut session, "uri");
    let page = page_node(&session, 3);
    session
        .execute(
            "pdf.links.add",
            &json!({ "page": page, "rect": [0, 0, 100, 20], "uri": "https://example.org/notes" }),
        )
        .expect("the link is added");
    let found = links(&mut session);
    assert_eq!(found.len(), 1, "and the document has one link");
    assert_eq!(found[0]["uri"], json!("https://example.org/notes"), "and it goes to the address");
    assert_eq!(found[0]["to"], json!(null), "and it goes to no page of the document");
}

/// A link goes to **one** place.
#[test]
fn a_link_goes_to_one_place() {
    let mut session = session();
    load(&mut session, "oneplace");
    let page = page_node(&session, 3);
    let target = page_node(&session, 4);
    let error = session
        .execute(
            "pdf.links.add",
            &json!({ "page": page, "rect": [0, 0, 10, 10], "to": target, "uri": "https://example.org/" }),
        )
        .expect_err("a link goes to one place");
    assert!(error.to_string().contains("one place"), "and the error says why: {error}");
    let error = session
        .execute("pdf.links.add", &json!({ "page": page, "rect": [0, 0, 10, 10] }))
        .expect_err("a link goes somewhere");
    assert!(error.to_string().contains("goes somewhere"), "and the error says why: {error}");
}

/// A link can be **changed**.
#[test]
fn a_link_can_be_changed() {
    let mut session = session();
    load(&mut session, "changed");
    let page = page_node(&session, 3);
    let target = page_node(&session, 4);
    let outcome = session
        .execute("pdf.links.add", &json!({ "page": page, "rect": [0, 0, 100, 20], "to": target }))
        .expect("the link is added");
    let link = outcome.data["link"].as_u64().expect("the link is a node");
    session
        .execute(
            "pdf.links.edit",
            &json!({ "link": link, "rect": [5, 5, 55, 25], "uri": "https://example.org/other" }),
        )
        .expect("the link is changed");
    let found = links(&mut session);
    assert_eq!(found.len(), 1, "and the document still has one link");
    assert_eq!(found[0]["rect"], json!([5.0, 5.0, 55.0, 25.0]), "and it covers the area it was changed to");
    assert_eq!(found[0]["uri"], json!("https://example.org/other"), "and it goes where it was changed to go");
    assert_eq!(found[0]["to"], json!(null), "and it goes to no page of the document");
}

/// A link can be **taken away**.
#[test]
fn a_link_can_be_taken_away() {
    let mut session = session();
    load(&mut session, "taken");
    let page = page_node(&session, 3);
    let target = page_node(&session, 4);
    let outcome = session
        .execute("pdf.links.add", &json!({ "page": page, "rect": [0, 0, 100, 20], "to": target }))
        .expect("the link is added");
    let link = outcome.data["link"].as_u64().expect("the link is a node");
    session.execute("pdf.links.delete", &json!({ "link": link })).expect("the link is taken away");
    assert_eq!(links(&mut session).len(), 0, "and the document has no links");
    assert!(session.document().node(link).is_none(), "and the object of the link is gone");
    let annots = entry(&session, page, "Annots").and_then(|annots| annots.as_array().cloned());
    assert_eq!(annots.unwrap_or_default().len(), 0, "and the page names no annotation");
}

/// A node that is **not a link** is refused.
#[test]
fn a_node_that_is_not_a_link_is_refused() {
    let mut session = session();
    load(&mut session, "notalink");
    let page = page_node(&session, 3);
    let error = session
        .execute("pdf.links.edit", &json!({ "link": page, "rect": [0, 0, 10, 10] }))
        .expect_err("a page is not a link");
    assert!(error.to_string().contains("is not a link"), "and the error says why: {error}");
    let error =
        session.execute("pdf.links.delete", &json!({ "link": page })).expect_err("a page is not a link");
    assert!(error.to_string().contains("is not a link"), "and the error says why: {error}");
}
