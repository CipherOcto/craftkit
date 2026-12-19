//! The **sections** of a document.
//!
//! A document's pages are numbered, and a **section** is a range of them
//! that carries a number of its own: the pages of the range run from the
//! number the section is given, in the order they stand in the document.
//!
//! The rules:
//!
//! - a page is counted from **one**, in the order the document holds its
//!   pages: the spreads in order, and the pages of a spread in order;
//! - a **range** is a first page and a last page, each one of the
//!   document's pages, and a range that runs **backwards** — a last page
//!   before the first — is refused, not reordered;
//! - a **number** is a whole number above zero, and it is the section's
//!   own: setting it changes nothing else in the document;
//! - a page belongs to **one** section: a new range that overlaps one
//!   that is already there is refused.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Number, Outcome};

/// The **most** a section's number may be.
const MAX_SECTION_NUMBER: u32 = 99_999;

/// The **pages** of a document, counted from one: the spreads in order,
/// and the pages of a spread in order.
fn pages_of(document: &Document, document_id: u64) -> Vec<u64> {
    let Some(node) = document.node(document_id) else { return Vec::new() };
    let mut pages = Vec::new();
    for spread in node.children.iter().filter(|child| child.kind == "layout.spread") {
        for page in spread.children.iter().filter(|child| child.kind == "layout.page") {
            pages.push(page.id);
        }
    }
    pages
}

/// The **sections** of a document, in the order they stand in: by their
/// first page.
pub fn sections_of(node: &Node) -> Json {
    let Some(sections) = node.data.get("sections").and_then(|sections| sections.as_array()) else {
        return Json::Array(Vec::new());
    };
    let mut sections: Vec<&Json> = sections.iter().collect();
    sections.sort_by_key(|section| section.get("first").and_then(|first| first.as_u64()).unwrap_or(0));
    Json::Array(sections.into_iter().cloned().collect())
}

/// A **section** as it is kept: its range and its number.
fn section_of(first: usize, last: usize, number: u32) -> Json {
    json!({ "first": first, "last": last, "number": number })
}

/// A **page** given as a parameter: a whole number from one to the count
/// of the document's pages, or the refusal.
fn page_number(value: Number, count: usize, id: &str, what: &str) -> Result<usize, EngineError> {
    let number = value.0;
    if !number.is_finite() || number.fract() != 0.0 || number < 1.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("a page is a whole number from one, and {what} {number} is not one"),
        });
    }
    let number = number as usize;
    if number > count {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no page {number}: the document has {count} page(s)"),
        });
    }
    Ok(number)
}

/// A **section's number** given as a parameter: a whole number from one to
/// the tree's own bound, or the refusal.
fn section_number(value: Number, id: &str) -> Result<u32, EngineError> {
    let number = value.0;
    if !number.is_finite() || number.fract() != 0.0 || !(1.0..=MAX_SECTION_NUMBER as f64).contains(&number) {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!(
                "{number} is not a section's number: it is a whole number from one to {MAX_SECTION_NUMBER}"
            ),
        });
    }
    Ok(number as u32)
}

/// The **sections** of a document as a list of entries, in the order they
/// stand in.
fn section_list(node: &Node) -> Vec<Json> {
    let Some(sections) = node.data.get("sections").and_then(|sections| sections.as_array()) else {
        return Vec::new();
    };
    let mut list: Vec<Json> = sections.clone();
    list.sort_by_key(|section| section.get("first").and_then(|first| first.as_u64()).unwrap_or(0));
    list
}

/// The **first** page and the **last** page a section entry says.
fn range_of(section: &Json) -> (u64, u64) {
    (
        section.get("first").and_then(|first| first.as_u64()).unwrap_or(0),
        section.get("last").and_then(|last| last.as_u64()).unwrap_or(0),
    )
}

commands! {
    /// **Add** a section: a range of the document's pages with a number of
    /// its own.
    ///
    /// A range that runs backwards is refused, not reordered, and so is a
    /// range that overlaps a section that is already there.
    layout.section.add {
        area: "layout",
        layer: "layout",
        icon: "page",
        mutates,
        undoable,
        params: {
            /// The document.
            document: NodeRef,
            /// The first page of the range, counted from one.
            first: Number,
            /// The last page of the range, counted from one.
            last: Number,
            /// The number the section carries.
            number: Number,
        },
        run: {
            let id = "layout.section.add".to_string();
            let document = self.document.0;
            let Some(node) = session.document().node(document).cloned() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no document `{document}`"),
                });
            };
            if node.kind != "layout.document" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{document}` is a `{}` and not a document", node.kind),
                });
            }
            let count = pages_of(session.document(), document).len();
            if count == 0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the document `{document}` has no page"),
                });
            }
            let first = page_number(self.first, count, &id, "the first page")?;
            let last = page_number(self.last, count, &id, "the last page")?;
            if first > last {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the range runs backwards: page {first} is after page {last}"),
                });
            }
            let number = section_number(self.number, &id)?;
            let mut list = section_list(&node);
            for section in &list {
                let (other_first, other_last) = range_of(section);
                if first as u64 <= other_last && last as u64 >= other_first {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the range overlaps the section from page {other_first} to {other_last}"),
                    });
                }
            }
            let entry = section_of(first, last, number);
            list.push(entry.clone());
            list.sort_by_key(|section| section.get("first").and_then(|first| first.as_u64()).unwrap_or(0));
            if let Some(node) = session.document_mut()?.node_mut(document) {
                node.data["sections"] = Json::Array(list.clone());
            }
            Ok(Outcome::changed(format!("the section from page {first} to page {last} carries {number}"))
                .with_data(json!({
                    "document": document,
                    "section": entry,
                    "sections": list,
                })))

        }
    }

    /// **Set** the number a section carries.
    layout.section.number.set {
        area: "layout",
        layer: "layout",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The document.
            document: NodeRef,
            /// The section, counted from one among the document's sections.
            section: Number,
            /// The number the section carries.
            number: Number,
        },
        run: {
            let id = "layout.section.number.set".to_string();
            let document = self.document.0;
            let Some(node) = session.document().node(document).cloned() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no document `{document}`"),
                });
            };
            if node.kind != "layout.document" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{document}` is a `{}` and not a document", node.kind),
                });
            }
            let mut list = section_list(&node);
            let index = self.section.0;
            if !index.is_finite() || index.fract() != 0.0 || index < 1.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("a section is counted from one, and {index} is not one"),
                });
            }
            let index = index as usize;
            if index > list.len() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no section {index}: the document has {} section(s)", list.len()),
                });
            }
            let number = section_number(self.number, &id)?;
            let entry = &mut list[index - 1];
            let (first, last) = range_of(entry);
            *entry = section_of(first as usize, last as usize, number);
            let entry = entry.clone();
            if let Some(node) = session.document_mut()?.node_mut(document) {
                node.data["sections"] = Json::Array(list.clone());
            }
            Ok(Outcome::changed(format!("the section from page {first} to page {last} carries {number}"))
                .with_data(json!({
                    "document": document,
                    "section": entry,
                    "sections": list,
                })))

        }
    }
}
