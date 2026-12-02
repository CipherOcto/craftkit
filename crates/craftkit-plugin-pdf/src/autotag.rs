//! A document can be **auto-tagged**, and the structure tree written is
//! the tree the battery reads.
//!
//! The tree hangs from the catalog's `/StructTreeRoot`: the document
//! is below it, every page is a **part**, and the words and the
//! pictures of the page are the elements of the part.
//!
//! # The rules
//!
//! - **The tree is written into the document.** The catalog names the
//!   root of the tree, and the root holds the element of the document.
//! - **Every page is a part.** The part says which page it is — its
//!   `/Pg` — and holds the elements of that page.
//! - **The words of a page are paragraphs**, one for each line the
//!   page shows: the tree reads the lines of the page with its own
//!   text rule, and it does not guess where a paragraph ends.
//! - **The pictures of a page are figures.** A picture the page draws
//!   is an element of the kind `Figure`, and it may be given its
//!   **alternative text** by the command that sets the text of a
//!   figure.
//! - **A document that cannot be tagged is refused.** A document with
//!   no catalog, or with no pages, has no tree to write.
//!
//! # What the port found
//!
//! - **The upstream tags by recognising the layout**: it finds the
//!   headings, the lists and the tables of a page and writes the
//!   elements of each. Here the tree writes the parts, the lines and
//!   the figures — the elements the tree can find without a model.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Outcome};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.autotag";

/// The **lines** of a page: the pieces of its text, and where a line
/// ends.
///
/// The tree's own rule: a piece whose operator moved to the next line
/// is followed by a line break.
fn lines_of(document: &Document, page: u64) -> Vec<String> {
    let Ok(text) = crate::pagetext::text_of_page(document, page) else { return Vec::new() };
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for piece in &text.pieces {
        current.push_str(&piece.text);
        if piece.break_after {
            lines.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// The **pictures** of a page: the images its resources hold.
fn pictures_of(document: &Document, page: u64) -> Vec<u64> {
    crate::image::xobjects_of(document, page)
        .into_iter()
        .filter(|(_, xobject)| crate::image::is_an_image(document, *xobject))
        .map(|(_, xobject)| xobject)
        .collect()
}

commands! {
    /// **Tag** a document: write the structure tree of it.
    ///
    /// The tree hangs from the catalog's `/StructTreeRoot`: every page
    /// is a **part**, the words of a page are paragraphs and the
    /// pictures of a page are figures.
    ///
    /// The document is **changed**: the tree is written into it.
    pdf.autotag {
        area: "pdf",
        layer: "pdf",
        icon: "list",
        mutates,
        undoable,
        params: {
        },
        run: {
            let id = COMMAND.to_string();
            // The **catalog**: the tree hangs from it.
            let Some(catalog) = crate::preflight::the_catalog(session.document()).cloned() else {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no catalog, and there is no tree to write into it"
                        .to_string(),
                });
            };
            // The **pages**: the pages of the document, in their order.
            let Some(tree) = crate::pageorder::the_tree(session.document()) else {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no tree of pages, and there is nothing to tag"
                        .to_string(),
                });
            };
            if tree.truncated {
                return Err(EngineError::Failed {
                    id,
                    message: "the tree of pages is deeper than the reader reads".to_string(),
                });
            }
            if tree.pages.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "the document has no page, and there is nothing to tag".to_string(),
                });
            }
            let mut number = crate::free::the_next_number(session.document(), 0);
            // The **parts**: one for every page.
            let mut parts: Vec<Json> = Vec::new();
            let mut figures = 0usize;
            let mut paragraphs = 0usize;
            for page in &tree.pages {
                let mut children: Vec<Json> = Vec::new();
                // The **words** of the page: a paragraph for each line.
                for line in lines_of(session.document(), *page) {
                    if line.trim().is_empty() {
                        continue;
                    }
                    let entries = vec![
                        json!(["S", "P"]),
                        json!(["T", line.clone()]),
                    ];
                    let node = session.document_mut()?.add_node_with(
                        format!("paragraph {number}"),
                        "pdf.object",
                        None,
                        json!({ "object": number, "entries": entries }),
                    );
                    children.push(crate::a_reference(session, node, 0, COMMAND)?);
                    paragraphs += 1;
                    number += 1;
                }
                // The **pictures** of the page: a figure for each one.
                for picture in pictures_of(session.document(), *page) {
                    let entries = vec![json!(["S", "Figure"])];
                    let node = session.document_mut()?.add_node_with(
                        format!("figure {number}"),
                        "pdf.object",
                        None,
                        json!({ "object": number, "entries": entries }),
                    );
                    let _ = picture;
                    children.push(crate::a_reference(session, node, 0, COMMAND)?);
                    figures += 1;
                    number += 1;
                }
                // The **part**: the page it is, and the elements of it.
                let entries = vec![
                    json!(["S", "Part"]),
                    json!(["Pg", crate::a_reference(session, *page, 0, COMMAND)?]),
                    json!(["K", children]),
                ];
                let node = session.document_mut()?.add_node_with(
                    format!("part {number}"),
                    "pdf.object",
                    None,
                    json!({ "object": number, "entries": entries }),
                );
                parts.push(crate::a_reference(session, node, 0, COMMAND)?);
                number += 1;
            }
            // The **document**: the element every part is below.
            let entries = vec![json!(["S", "Document"]), json!(["K", parts])];
            let document_node = session.document_mut()?.add_node_with(
                format!("document {number}"),
                "pdf.object",
                None,
                json!({ "object": number, "entries": entries }),
            );
            number += 1;
            // The **root** of the tree: the element of the document is
            // below it.
            let entries = vec![
                json!(["Type", "StructTreeRoot"]),
                json!(["K", vec![crate::a_reference(session, document_node, 0, COMMAND)?]]),
            ];
            let root = session.document_mut()?.add_node_with(
                format!("structure {number}"),
                "pdf.object",
                None,
                json!({ "object": number, "entries": entries }),
            );
            // The **catalog** names the root of the tree, and the
            // document says that it is tagged.
            let to_root = crate::a_reference(session, root, 0, COMMAND)?;
            crate::add_reference(session, catalog.id, "StructTreeRoot", to_root, false)?;
            crate::add_reference(
                session,
                catalog.id,
                "MarkInfo",
                json!({ "entries": [["Marked", true]] }),
                false,
            )?;
            Ok(Outcome::changed(format!("tagged {} page(s)", tree.pages.len())).with_data(json!({
                "root": root,
                "document": document_node,
                "pages": tree.pages.len(),
                "figures": figures,
                "paragraphs": paragraphs,
            })))
        }
    }
}
