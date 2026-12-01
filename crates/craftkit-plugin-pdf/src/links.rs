//! The **links** of a document: the annotations that go somewhere.
//!
//! A link is an annotation whose kind is `Link`: it has a **rectangle**
//! — the area that can be clicked — and it goes **somewhere**: a page
//! of this document, or a web address.
//!
//! # The rules
//!
//! - **A link goes to one place.** A page of this document is the
//!   `/Dest` of the link, and a web address is the `/A` of it: an
//!   action, which is an object of its own, so that a third party may
//!   make one of its own.
//! - **A link is on a page.** The page names it in its `/Annots`, and
//!   the link names the page it is on.
//! - **A link that is not a link is refused.** The rule is by name: a
//!   node that is not an annotation of the kind `Link` is not a link.
//! - **A link that is taken away is gone.** It leaves the page's
//!   `/Annots`, its object leaves the document, and its number becomes
//!   **free** — it is not used again.
//!
//! # What the port found
//!
//! - **The upstream finds the web addresses in the text of a page** and
//!   makes a link for each. Here a link is a link: it is made by a
//!   command that names where it goes, and the text of a page is read
//!   by `pdf.page.text`.
//! - **The upstream gives every link an appearance** — a border and a
//!   colour — and it writes them as its own drawing. Here a link has
//!   no appearance of its own: the reader draws it.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Outcome, Session, Text};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.links.add";

/// The **flag** of an annotation that prints: the tree's editor prints
/// its links, and so does this one.
const PRINTS: i64 = 4;

/// The **entries** a destination writes, and the nodes it names: the
/// page it goes to, and the action it holds.
pub type DestinationEntries = (Vec<(String, Json)>, Option<u64>, Option<u64>);

/// Where a **link** goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Destination {
    /// A page of this document.
    Page(u64),
    /// A web address.
    Uri(String),
}

/// A **web address**: not empty, and 7-bit ASCII.
pub fn a_web_address(text: &str, id: &str) -> Result<String, EngineError> {
    let address = text.trim().to_string();
    if address.is_empty() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a web address is not empty".to_string(),
        });
    }
    if !address.is_ascii() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a web address is 7-bit ASCII".to_string(),
        });
    }
    Ok(address)
}

/// The **entries** of a link that goes somewhere: the `Dest` of a page
/// of this document, or the `A` of a web address.
///
/// The action is an object of its own: the annotation refers to it, so
/// that a third party may make one of its own.
pub fn the_destination(
    session: &mut Session,
    destination: &Destination,
    after: u64,
    id: &str,
) -> Result<DestinationEntries, EngineError> {
    match destination {
        Destination::Page(target) => {
            let node = session.document().node(*target).ok_or_else(|| EngineError::Failed {
                id: id.to_string(),
                message: format!("there is no node `{target}` in the document"),
            })?;
            let number = crate::the_number_of(node).ok_or_else(|| EngineError::Failed {
                id: id.to_string(),
                message: format!("the node `{target}` has no object number"),
            })?;
            let entries = vec![("Dest".to_string(), json!([{ "ref": [number, 0] }, "Fit"]))];
            Ok((entries, Some(*target), None))
        }
        Destination::Uri(address) => {
            let action_number = crate::the_next_number(session.document(), after);
            let action_entries: Vec<(String, Json)> =
                vec![("S".to_string(), json!("URI")), ("URI".to_string(), json!({ "string": address }))];
            let action_data = json!({ "object": action_number, "entries": crate::pairs_of(&action_entries) });
            let name = format!("action {action_number}");
            let action = session.document_mut()?.add_node_with(name, "pdf.object", None, action_data);
            let entries = vec![("A".to_string(), json!({ "ref": [action_number, 0] }))];
            Ok((entries, None, Some(action)))
        }
    }
}

/// Whether a node is a **link**: an annotation of the kind `Link`.
pub fn is_a_link(node: &Node) -> bool {
    is_a_link_data(&node.data)
}

/// Whether a **payload** is a link: an annotation of the kind `Link`.
pub fn is_a_link_data(data: &Json) -> bool {
    crate::entries_of(data).iter().any(|(key, value)| key == "Subtype" && value.as_str() == Some("Link"))
}

/// The **object number** a payload holds.
fn the_number_of_data(data: &Json) -> Option<u64> {
    data.get("object").and_then(|number| number.as_u64())
}

/// The **annotations** of a page: the objects they name.
fn annots_of(data: &Json) -> Vec<u64> {
    crate::entries_of(data)
        .iter()
        .find(|(key, _)| key == "Annots")
        .and_then(|(_, value)| value.as_array())
        .map(|list| list.iter().filter_map(crate::number_of).collect())
        .unwrap_or_default()
}

/// The **rectangle** of a link.
fn rect_of_data(data: &Json) -> Option<[f64; 4]> {
    let value = crate::entries_of(data).into_iter().find(|(key, _)| key == "Rect").map(|(_, value)| value)?;
    let list = value.as_array()?;
    if list.len() != 4 {
        return None;
    }
    let numbers: Vec<f64> = list.iter().filter_map(|item| item.as_f64()).collect();
    if numbers.len() != 4 {
        return None;
    }
    Some([numbers[0], numbers[1], numbers[2], numbers[3]])
}

/// The **web address** a link goes to, if it goes to one.
fn uri_of(document: &Document, data: &Json) -> Option<String> {
    let action = crate::entries_of(data)
        .into_iter()
        .find(|(key, _)| key == "A")
        .and_then(|(_, value)| crate::number_of(&value))?;
    let action_node = document.walk().find(|held| crate::the_number_of(held) == Some(action))?;
    crate::entries_of(&action_node.data).into_iter().find(|(key, _)| key == "URI").and_then(|(_, value)| {
        value.get("string").and_then(|text| text.as_str()).map(|text| text.to_string())
    })
}

/// The **page** a link goes to, if it goes to one.
fn page_of(document: &Document, data: &Json) -> Option<u64> {
    let dest = crate::entries_of(data).into_iter().find(|(key, _)| key == "Dest").map(|(_, value)| value)?;
    let first = dest.as_array()?.first()?;
    let number = crate::number_of(first)?;
    document.walk().find(|held| crate::the_number_of(held) == Some(number)).map(|held| held.id)
}

/// The **links** of a document, or of one page of it.
fn links_of(document: &Document, page: Option<u64>) -> Vec<(u64, u64)> {
    let mut out: Vec<(u64, u64)> = Vec::new();
    for node in document.walk() {
        if node.kind != "pdf.object" && node.kind != "pdf.stream" {
            continue;
        }
        let is_page = crate::entries_of(&node.data)
            .iter()
            .any(|(key, value)| key == "Type" && value.as_str() == Some("Page"));
        if !is_page {
            continue;
        }
        if let Some(page) = page
            && page != node.id
        {
            continue;
        }
        for annot in annots_of(&node.data) {
            let Some(annot_node) = document.walk().find(|held| crate::the_number_of(held) == Some(annot))
            else {
                continue;
            };
            if is_a_link(annot_node) {
                out.push((node.id, annot_node.id));
            }
        }
    }
    out
}

commands! {
    /// **Say** the links of the document.
    ///
    /// A query: it does not change the document. Every link is named by
    /// the page it is on, by its own node, and by the **area** it
    /// covers and the **place** it goes to.
    ///
    /// The page a link goes to is named by its node and by the
    /// **number** it has in the document — the number is derived from
    /// the order the pages are in.
    pdf.links.list {
        area: "pdf",
        layer: "pdf",
        icon: "list",
        params: {
            /// The page whose links are said. Every page of the
            /// document when it is not named.
            page: Option<NodeRef>,
        },
        run: {
            let id = "pdf.links.list".to_string();
            let page = self.page.map(|page| page.0);
            if let Some(page) = page
                && session.document().node(page).is_none()
            {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no node `{page}` in the document"),
                });
            }
            let mut links: Vec<Json> = Vec::new();
            for (page, link) in links_of(session.document(), page) {
                let Some(node) = session.document().node(link) else { continue };
                let rect = rect_of_data(&node.data);
                let to = page_of(session.document(), &node.data);
                let uri = uri_of(session.document(), &node.data);
                let number = crate::pageorder::the_number_of_the_page(session.document(), page);
                let to_number = to.and_then(|to| {
                    crate::pageorder::the_number_of_the_page(session.document(), to)
                });
                links.push(json!({
                    "page": page,
                    "number": number,
                    "link": link,
                    "object": crate::the_number_of(node),
                    "rect": rect,
                    "to": to,
                    "to_number": to_number,
                    "uri": uri,
                }));
            }
            let count = links.len();
            Ok(Outcome::new(format!("{count} link(s)")).with_data(json!({
                "links": links,
                "count": count,
            })))

        }
    }

    /// **Add** a link to a page.
    ///
    /// The link has an **area** — the rectangle that can be clicked —
    /// and it goes **somewhere**: a page of this document, or a web
    /// address. One of the two, and one of the two only.
    ///
    /// The link is an object of its own, with an object number of its
    /// own, and the page names it in its `/Annots`.
    pdf.links.add {
        area: "pdf",
        layer: "pdf",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The page the link is on.
            page: NodeRef,
            /// The area the link covers: four numbers.
            rect: Json,
            /// The page of this document the link goes to.
            to: Option<NodeRef>,
            /// The web address the link goes to.
            uri: Option<Text>,
        },
        run: {
            let id = COMMAND.to_string();
            let page_data = session
                .document()
                .node(self.page.0)
                .map(|node| node.data.clone())
                .ok_or_else(|| EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{}` in the document", self.page.0),
                })?;
            let is_page = crate::entries_of(&page_data)
                .iter()
                .any(|(key, value)| key == "Type" && value.as_str() == Some("Page"));
            if !is_page {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{}` is not a page of the document", self.page.0),
                });
            }
            let page_number = the_number_of_data(&page_data).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("the node `{}` has no object number", self.page.0),
            })?;
            let rect = crate::the_rect(&self.rect, &id)?;
            // Where it goes: one place, and one place only.
            if self.to.is_some() && self.uri.is_some() {
                return Err(EngineError::Failed {
                    id,
                    message: "a link goes to one place".to_string(),
                });
            }
            let destination = if let Some(target) = self.to {
                let node = session.document().node(target.0).ok_or_else(|| EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{}` in the document", target.0),
                })?;
                let is_page = crate::entries_of(&node.data)
                    .iter()
                    .any(|(key, value)| key == "Type" && value.as_str() == Some("Page"));
                if !is_page {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the node `{}` is not a page of the document", target.0),
                    });
                }
                Destination::Page(target.0)
            } else if let Some(uri) = &self.uri {
                Destination::Uri(a_web_address(&uri.0, &id)?)
            } else {
                return Err(EngineError::Failed {
                    id,
                    message: "a link goes somewhere: to a page, or to a web address".to_string(),
                });
            };
            // The **object number** of the link: one that nothing else
            // has.
            let number = crate::free::the_next_number(session.document(), 0);
            let (destination_entries, to, action) =
                the_destination(session, &destination, number, &id)?;
            let mut entries: Vec<(String, Json)> = vec![
                ("Type".to_string(), json!("Annot")),
                ("Subtype".to_string(), json!("Link")),
                ("Rect".to_string(), json!([rect[0], rect[1], rect[2], rect[3]])),
                ("P".to_string(), json!({ "ref": [page_number, 0] })),
                ("F".to_string(), json!(PRINTS)),
            ];
            entries.extend(destination_entries);
            let data = json!({ "object": number, "entries": crate::pairs_of(&entries) });
            let name = format!("annotation {number}");
            let link = session.document_mut()?.add_node_with(name, "pdf.object", None, data);
            // The page **names** the link: the `/Annots` grows.
            let mut annots = annots_of(&page_data);
            annots.push(number);
            let annots_value = Json::Array(
                annots.into_iter().map(|number| json!({ "ref": [number, 0] })).collect(),
            );
            if let Some(node) = session.document_mut()?.node_mut(self.page.0) {
                node.data = crate::with_entry(&node.data, "Annots", annots_value);
            }
            // And the **edges**.
            let mut edges: Vec<(u64, u64, &str)> = vec![(self.page.0, link, "Annots")];
            if let Some(to) = to {
                edges.push((link, to, "Dest"));
            }
            if let Some(action) = action {
                edges.push((link, action, "A"));
            }
            for (from, to, key) in edges {
                let payload = json!({ "key": key, "generation": 0 });
                let relation = craftkit_sdk::Relation::with_payload(from, to, "ref", payload);
                session.document_mut()?.add_relation(relation);
            }
            Ok(Outcome::changed(format!("the link `{link}` is on the page")).with_data(json!({
                "link": link,
                "object": number,
                "page": self.page.0,
                "rect": [rect[0], rect[1], rect[2], rect[3]],
                "to": to,
                "uri": match &destination { Destination::Uri(address) => Some(address.clone()), _ => None },
            })))

        }
    }

    /// **Change** a link: where it covers, or where it goes.
    ///
    /// What is not named is left as it was, and the link keeps its
    /// place on its page.
    ///
    /// A link goes to **one** place: a page of this document and a web
    /// address are not both of them, and the one that is not wanted is
    /// taken away.
    pdf.links.edit {
        area: "pdf",
        layer: "pdf",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The link that is changed.
            link: NodeRef,
            /// The area the link covers: four numbers.
            rect: Option<Json>,
            /// The page of this document the link goes to.
            to: Option<NodeRef>,
            /// The web address the link goes to.
            uri: Option<Text>,
        },
        run: {
            let id = "pdf.links.edit".to_string();
            let data = session
                .document()
                .node(self.link.0)
                .map(|node| node.data.clone())
                .ok_or_else(|| EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{}` in the document", self.link.0),
                })?;
            if !is_a_link_data(&data) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{}` is not a link", self.link.0),
                });
            }
            if self.to.is_some() && self.uri.is_some() {
                return Err(EngineError::Failed {
                    id,
                    message: "a link goes to one place".to_string(),
                });
            }
            let mut entries = crate::entries_of(&data);
            let mut rect = rect_of_data(&data);
            if let Some(value) = &self.rect {
                let changed = crate::the_rect(value, &id)?;
                rect = Some(changed);
                set_entry(&mut entries, "Rect", json!([changed[0], changed[1], changed[2], changed[3]]));
            }
            // The **place** the link goes: the one that is named, and
            // the one that is not wanted is taken away.
            let mut to = page_of(session.document(), &data);
            let mut uri = uri_of(session.document(), &data);
            let mut action = None;
            if let Some(target) = self.to {
                let target_node =
                    session.document().node(target.0).ok_or_else(|| EngineError::Failed {
                        id: id.clone(),
                        message: format!("there is no node `{}` in the document", target.0),
                    })?;
                let is_page = crate::entries_of(&target_node.data)
                    .iter()
                    .any(|(key, value)| key == "Type" && value.as_str() == Some("Page"));
                if !is_page {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the node `{}` is not a page of the document", target.0),
                    });
                }
                let number = crate::the_number_of(target_node).ok_or_else(|| EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{}` has no object number", target.0),
                })?;
                set_entry(&mut entries, "Dest", json!([{ "ref": [number, 0] }, "Fit"]));
                take_entry(&mut entries, "A");
                to = Some(target.0);
                uri = None;
                action = None;
            }
            if let Some(address) = &self.uri {
                let address = a_web_address(&address.0, &id)?;
                let number = the_number_of_data(&data).unwrap_or(0);
                let (destination_entries, _, made) =
                    the_destination(session, &Destination::Uri(address.clone()), number, &id)?;
                for (key, value) in destination_entries {
                    set_entry(&mut entries, &key, value);
                }
                take_entry(&mut entries, "Dest");
                to = None;
                uri = Some(address);
                action = made;
            }
            let written = with_entries(&data, &entries);
            if let Some(node) = session.document_mut()?.node_mut(self.link.0) {
                node.data = written;
            }
            // The **edges** follow the place the link goes.
            session.document_mut()?.remove_relations(|relation| {
                relation.kind == "ref"
                    && relation.from == self.link.0
                    && relation
                        .payload
                        .get("key")
                        .and_then(|key| key.as_str())
                        .map(|key| key == "Dest" || key == "A")
                        .unwrap_or(false)
            });
            let mut edges: Vec<(u64, u64, &str)> = Vec::new();
            if let Some(to) = to {
                edges.push((self.link.0, to, "Dest"));
            }
            if let Some(action) = action {
                edges.push((self.link.0, action, "A"));
            }
            for (from, to, key) in edges {
                let payload = json!({ "key": key, "generation": 0 });
                let relation = craftkit_sdk::Relation::with_payload(from, to, "ref", payload);
                session.document_mut()?.add_relation(relation);
            }
            Ok(Outcome::changed(format!("the link `{}` is changed", self.link.0)).with_data(json!({
                "link": self.link.0,
                "rect": rect,
                "to": to,
                "uri": uri,
            })))

        }
    }

    /// **Take away** a link.
    ///
    /// The link leaves the page's `/Annots`, its object leaves the
    /// document, and its number becomes **free** — it is not used again.
    pdf.links.delete {
        area: "pdf",
        layer: "pdf",
        icon: "trash",
        mutates,
        undoable,
        params: {
            /// The link that is taken away.
            link: NodeRef,
        },
        run: {
            let id = "pdf.links.delete".to_string();
            let data = session
                .document()
                .node(self.link.0)
                .map(|node| node.data.clone())
                .ok_or_else(|| EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{}` in the document", self.link.0),
                })?;
            if !is_a_link_data(&data) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{}` is not a link", self.link.0),
                });
            }
            let number = the_number_of_data(&data).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("the node `{}` has no object number", self.link.0),
            })?;
            // The **page** the link is on: the one that names it.
            let mut on: Option<u64> = None;
            for page in session.document().walk() {
                if annots_of(&page.data).contains(&number) {
                    on = Some(page.id);
                    break;
                }
            }
            if let Some(page) = on {
                let page_data = session
                    .document()
                    .node(page)
                    .map(|node| node.data.clone())
                    .unwrap_or(Json::Null);
                let annots: Vec<Json> = annots_of(&page_data)
                    .into_iter()
                    .filter(|annot| *annot != number)
                    .map(|annot| json!({ "ref": [annot, 0] }))
                    .collect();
                if let Some(node) = session.document_mut()?.node_mut(page) {
                    node.data = crate::with_entry(&node.data, "Annots", Json::Array(annots));
                }
            }
            // The **action** of the link goes with it.
            if let Some(action) = crate::entries_of(&data)
                .iter()
                .find(|(key, _)| key == "A")
                .and_then(|(_, value)| crate::number_of(value))
                .and_then(|action| {
                    session.document().walk().find(|held| crate::the_number_of(held) == Some(action)).map(|held| held.id)
                })
            {
                session.document_mut()?.remove_node(action);
            }
            // The **link** itself: its object leaves the document, and
            // its number becomes free.
            session.document_mut()?.remove_node(self.link.0);
            crate::free::free_number(session.document_mut()?, number, 0);
            Ok(Outcome::changed(format!("the link `{}` is taken away", self.link.0)).with_data(json!({
                "link": self.link.0,
                "object": number,
                "page": on,
            })))

        }
    }
}

/// The entries of a node, with one **entry** set.
fn set_entry(entries: &mut Vec<(String, Json)>, key: &str, value: Json) {
    match entries.iter_mut().find(|(name, _)| name == key) {
        Some(entry) => entry.1 = value,
        None => entries.push((key.to_string(), value)),
    }
}

/// The entries of a node, with one **entry** taken away.
fn take_entry(entries: &mut Vec<(String, Json)>, key: &str) {
    entries.retain(|(name, _)| name != key);
}

/// The **payload** of a node, with its entries changed.
fn with_entries(data: &Json, entries: &[(String, Json)]) -> Json {
    let mut map = data.as_object().cloned().unwrap_or_default();
    map.insert("entries".to_string(), crate::pairs_of(entries));
    Json::Object(map)
}
