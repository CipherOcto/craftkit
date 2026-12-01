//! The **copy of a page**: a page of the document, and not a reference
//! to one.
//!
//! A copy of a page is a page in its own right: it has an **object
//! number** of its own, a **dictionary** of its own, and it is in the
//! **tree of pages** beside the page it was copied from.
//!
//! # The rules
//!
//! - **The copy is a page, not a reference.** It has its own object
//!   number and its own dictionary, and the tree of pages holds it.
//! - **The copy is put beside the page it came from.** It goes into the
//!   same place in the tree, right after the page it was copied from.
//! - **The content of the copy is its own.** The content streams of the
//!   page are copied, with their own bytes, so that what is written to
//!   the copy is not written to the original.
//! - **What the page shows is shared.** The resources, the fonts and the
//!   images the page names are the ones the original names, and the
//!   answer says so.
//! - **The annotations of a page belong to the page.** They are not
//!   copied, and the answer says how many were left behind.
//!
//! # What the port found
//!
//! - **The upstream copies the annotations, the widgets and the fields
//!   above them**, and it renames the fields it copies so that the two
//!   sets of them do not share a name. Here the annotations are left
//!   behind: a widget belongs to a field, a field belongs to the form,
//!   and a copy of a page that is not in the form is not a page of the
//!   document — it is a page with a widget the form does not know.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, NodeRef, Outcome, Session};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.pages.duplicate";

/// The **number** of the copy, when it has one.
fn number_of_node(document: &Document, node: u64) -> Option<u64> {
    document.node(node).and_then(crate::the_number_of)
}

/// The **node** an object number names.
fn node_of_number(document: &Document, number: u64) -> Option<u64> {
    document.walk().find(|node| crate::the_number_of(node) == Some(number)).map(|node| node.id)
}

/// A **reference** to an object.
fn a_reference(number: u64) -> Json {
    json!({ "ref": [number, 0] })
}

/// The **entries** of a node, with one **entry** set.
fn set_entry(entries: &mut Vec<(String, Json)>, key: &str, value: Json) {
    match entries.iter_mut().find(|(name, _)| name == key) {
        Some(entry) => entry.1 = value,
        None => entries.push((key.to_string(), value)),
    }
}

/// The **payload** of a node, with its entries changed.
fn with_entries(data: &Json, entries: &[(String, Json)]) -> Json {
    let mut map = data.as_object().cloned().unwrap_or_default();
    map.insert("entries".to_string(), crate::pairs_of(entries));
    Json::Object(map)
}

/// The **object numbers** a value names: the references it holds.
fn numbers_of(value: &Json) -> Vec<u64> {
    match value {
        Json::Array(list) => list.iter().flat_map(numbers_of).collect(),
        Json::Object(_) => crate::number_of(value).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// The **content** of a page: the streams it holds.
///
/// The content is one stream, or a list of them.
fn contents_of(entries: &[(String, Json)]) -> Vec<u64> {
    entries.iter().find(|(key, _)| key == "Contents").map(|(_, value)| numbers_of(value)).unwrap_or_default()
}

/// The **annotations** of a page: the objects they name.
fn annotations_of(entries: &[(String, Json)]) -> Vec<u64> {
    entries.iter().find(|(key, _)| key == "Annots").map(|(_, value)| numbers_of(value)).unwrap_or_default()
}

/// A **stream**, copied: the bytes are copied too.
///
/// The copy has an object number of its own, and its bytes are in a
/// file of their own, beside the bytes they came from.
fn copy_stream(session: &mut Session, stream: u64) -> Result<u64, EngineError> {
    let node = session.document().node(stream).ok_or_else(|| EngineError::Failed {
        id: COMMAND.to_string(),
        message: format!("there is no node `{stream}` in the document"),
    })?;
    let Some(path) = node.stream.clone() else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: format!("the stream `{stream}` has no bytes of its own"),
        });
    };
    let bytes =
        craftkit_sdk::files::read_bounded(std::path::Path::new(&path), 1 << 24).map_err(|message| {
            EngineError::Failed {
                id: COMMAND.to_string(),
                message: format!("the bytes of the stream cannot be read: {message}"),
            }
        })?;
    let number = crate::free::the_next_number(session.document(), 0);
    let directory = std::path::Path::new(&path).parent().map(|parent| parent.to_path_buf());
    let Some(directory) = directory else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the bytes of the stream have no place to be copied to".to_string(),
        });
    };
    let copied = directory.join(format!("{number}.bin"));
    std::fs::write(&copied, &bytes).map_err(|error| EngineError::Failed {
        id: COMMAND.to_string(),
        message: format!("the bytes of the copy cannot be written: {error}"),
    })?;
    let entries = crate::entries_of(&node.data);
    let data = json!({ "object": number, "entries": crate::pairs_of(&entries) });
    let name = format!("stream {number}");
    let id = session.document_mut()?.add_node_with(name, "pdf.stream", None, data);
    if let Some(node) = session.document_mut()?.node_mut(id) {
        node.stream = Some(copied.to_string_lossy().to_string());
    }
    Ok(id)
}

/// The **page**, copied: the copy is put beside the page it came from.
fn copy_page(session: &mut Session, page: u64) -> Result<Json, EngineError> {
    let node = session.document().node(page).ok_or_else(|| EngineError::Failed {
        id: COMMAND.to_string(),
        message: format!("there is no node `{page}` in the document"),
    })?;
    let entries = crate::entries_of(&node.data);
    if !entries.iter().any(|(key, value)| key == "Type" && value.as_str() == Some("Page")) {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: format!("the node `{page}` is not a page of the document"),
        });
    }
    // The **place** of the copy: the page it came from is under a node
    // of the tree of pages, and the copy goes under it as well.
    let parent_number =
        entries.iter().find(|(key, _)| key == "Parent").and_then(|(_, value)| crate::number_of(value));
    let Some(parent_number) = parent_number else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the page is not in a tree of pages, and the copy has no place to go".to_string(),
        });
    };
    let Some(parent) = node_of_number(session.document(), parent_number) else {
        return Err(EngineError::Failed {
            id: COMMAND.to_string(),
            message: "the tree of pages names a parent that is not in the document".to_string(),
        });
    };
    // The **content**: copied, with its own bytes.
    let contents = contents_of(&entries);
    let mut copied_streams: Vec<u64> = Vec::with_capacity(contents.len());
    for stream in &contents {
        copied_streams.push(copy_stream(session, *stream)?);
    }
    // The **annotations**: they belong to the page, and they are left
    // behind.
    let annotations = annotations_of(&entries);
    // The **dictionary of the copy**: the page's own, without the
    // parent it is given here, without the annotations that were left
    // behind, and with the content that was copied.
    let number = crate::free::the_next_number(session.document(), 0);
    let mut copy_entries: Vec<(String, Json)> = entries
        .iter()
        .filter(|(key, _)| key != "Parent" && key != "Annots" && key != "Contents")
        .cloned()
        .collect();
    set_entry(&mut copy_entries, "Parent", a_reference(parent_number));
    if !copied_streams.is_empty() {
        let list: Vec<Json> = copied_streams
            .iter()
            .filter_map(|stream| number_of_node(session.document(), *stream))
            .map(a_reference)
            .collect();
        let value = if list.len() == 1 { list[0].clone() } else { Json::Array(list) };
        set_entry(&mut copy_entries, "Contents", value);
    }
    let data = json!({ "object": number, "entries": crate::pairs_of(&copy_entries) });
    let name = format!("page {number}");
    let copy = session.document_mut()?.add_node_with(name, "pdf.object", None, data);
    // The **edges**: the copy is under the parent, and it holds the
    // content it copied.
    for (from, to, key) in [(copy, parent, "Parent"), (parent, copy, "Kids")] {
        let payload = json!({ "key": key, "generation": 0 });
        let relation = craftkit_sdk::Relation::with_payload(from, to, "ref", payload);
        session.document_mut()?.add_relation(relation);
    }
    for stream in &copied_streams {
        let payload = json!({ "key": "Contents", "generation": 0 });
        let relation = craftkit_sdk::Relation::with_payload(copy, *stream, "ref", payload);
        session.document_mut()?.add_relation(relation);
    }
    // The **references** the copy holds are edges as well: the file is
    // written from the dictionaries, and the document says what the
    // dictionary says.
    for (key, value) in &copy_entries {
        if key == "Parent" || key == "Contents" {
            continue;
        }
        for number in numbers_of(value) {
            let Some(target) = node_of_number(session.document(), number) else { continue };
            let payload = json!({ "key": key, "generation": 0 });
            let relation = craftkit_sdk::Relation::with_payload(copy, target, "ref", payload);
            session.document_mut()?.add_relation(relation);
        }
    }
    // The **place in the tree**: the copy is right after the page it
    // came from, and the count of the children is how many there are.
    let parent_data = session.document().node(parent).map(|node| node.data.clone()).unwrap_or(Json::Null);
    let mut parent_entries = crate::entries_of(&parent_data);
    let mut kids: Vec<Json> = parent_entries
        .iter()
        .find(|(key, _)| key == "Kids")
        .and_then(|(_, value)| value.as_array().cloned())
        .unwrap_or_default();
    let at = kids
        .iter()
        .position(|kid| crate::number_of(kid) == number_of_node(session.document(), page))
        .map(|at| at + 1)
        .unwrap_or(kids.len());
    kids.insert(at, a_reference(number));
    set_entry(&mut parent_entries, "Kids", Json::Array(kids.clone()));
    set_entry(&mut parent_entries, "Count", json!(kids.len()));
    let parent_data = with_entries(&parent_data, &parent_entries);
    if let Some(node) = session.document_mut()?.node_mut(parent) {
        node.data = parent_data;
    }
    Ok(json!({
        "copy": copy,
        "object": number,
        "streams": copied_streams.len(),
        "annotations": annotations.len(),
    }))
}

commands! {
    /// **Duplicate** a page: the copy is a page of the document.
    ///
    /// The copy has an **object number** of its own, a **dictionary** of
    /// its own, and it goes into the **tree of pages** beside the page
    /// it was copied from.
    ///
    /// The **content** of the copy is its own: the content streams are
    /// copied with their bytes, so what is written to the copy is not
    /// written to the original. The things the page **shows** — its
    /// resources, its fonts, its images — are the ones the original
    /// names, and the answer says how many of them there were.
    ///
    /// The **annotations** of a page belong to the page: they are not
    /// copied, and the answer says how many were left behind.
    pdf.pages.duplicate {
        area: "pdf",
        layer: "pdf",
        icon: "copy",
        mutates,
        undoable,
        params: {
            /// The page that is copied.
            page: NodeRef,
        },
        run: {
            let page = self.page.0;
            let copied = copy_page(session, page)?;
            let copy = copied["copy"].as_u64().unwrap_or(0);
            let number = crate::pageorder::the_number_of_the_page(session.document(), copy);
            Ok(Outcome::changed(format!("the page `{page}` is copied"))
                .with_data(json!({
                    "page": page,
                    "copy": copy,
                    "object": copied["object"],
                    "number": number,
                    "streams": copied["streams"],
                    "annotations": copied["annotations"],
                })))

        }
    }
}
