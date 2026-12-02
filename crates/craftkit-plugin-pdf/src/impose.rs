//! **Pages can be placed on a sheet**, several to a page, and the sheet
//! is the page that is written.
//!
//! A page that is placed on a sheet becomes a **form**: the content of
//! the page, its resources, and the box it is drawn in. The sheet
//! draws each of the forms where the grid says.
//!
//! # The rules
//!
//! - **The grid is the grid that is asked for.** The sheet is as wide
//!   and as high as the caller says, and it holds so many columns and
//!   so many rows; every page is given a cell of its own.
//! - **A count that does not fit the sheet is refused.** The grid has
//!   so many cells, and a page that does not fit in one is refused and
//!   not squeezed in.
//! - **The pages are placed in the order they are given.** The first
//!   page is in the first cell, and the last one is in the last cell
//!   that is used.
//! - **The sheet is a page of the document.** It is written under the
//!   tree of pages, with the forms it draws in its resources.
//!
//! # What the port found
//!
//! - **The upstream imposes on a sheet of its own**: it asks for the
//!   paper, the number of pages on it and the order, and it writes a
//!   **new document** of sheets. Here the sheet is a **page of the
//!   document**, and the pages it holds are still the pages of the
//!   document.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Number, Outcome, Session};

/// The name of the command, in the messages.
const COMMAND: &str = "pdf.impose";

/// The most **pages** a sheet may hold.
const MAX_CELLS: u64 = 4096;

/// The **content** of a page: the node of the stream that holds it.
///
/// The tree's own rule: a page's content is one stream, and a page
/// whose content is in several streams is refused — the form of a page
/// holds one stream, and the tree will not join two files into one
/// behind the caller's back.
fn content_of(document: &Document, page: u64) -> Option<u64> {
    let node = document.node(page)?;
    let entries = crate::entries_of(&node.data);
    let contents = entries.iter().find(|(key, _)| key == "Contents").map(|(_, value)| value.clone())?;
    match contents {
        Json::Array(list) => {
            if list.len() != 1 {
                return None;
            }
            crate::preflight::node_of(document, &list[0]).map(|node| node.id)
        }
        one => crate::preflight::node_of(document, &one).map(|node| node.id),
    }
}

/// The **box** of a page: the media box it has, or the one it inherits.
fn box_of(document: &Document, page: u64) -> [f64; 4] {
    let Some(value) = crate::pageorder::the_value_of_the_page(document, page, "MediaBox") else {
        return [0.0, 0.0, 0.0, 0.0];
    };
    crate::boxes::rect_of(&value).unwrap_or([0.0, 0.0, 0.0, 0.0])
}

/// The **resources** of a page: the ones it has, or the ones it
/// inherits.
fn resources_of(document: &Document, page: u64) -> Option<Json> {
    crate::pageorder::the_value_of_the_page(document, page, "Resources")
}

/// A **stream** of the document: a node with bytes of its own.
fn stream_of(session: &mut Session, name: &str, number: u64, bytes: &[u8]) -> Result<u64, EngineError> {
    let path = std::env::temp_dir().join(format!("craftkit-impose-{name}-{number}-{}", std::process::id()));
    std::fs::write(&path, bytes).map_err(|error| EngineError::Failed {
        id: COMMAND.to_string(),
        message: format!("the content cannot be written: {error}"),
    })?;
    let data = json!({ "object": number, "entries": [] });
    let id = session.document_mut()?.add_node_with(name.to_string(), "pdf.stream", None, data);
    if let Some(node) = session.document_mut()?.node_mut(id) {
        node.stream = Some(path.to_string_lossy().to_string());
    }
    Ok(id)
}

commands! {
    /// **Place** pages on a sheet, several to a page.
    ///
    /// The sheet is a **page of the document**: it is written under the
    /// tree of pages, and it draws the pages it holds.
    ///
    /// The **columns** and the **rows** are the grid of the sheet, and
    /// the **width** and the **height** are its size in points. A count
    /// that does not fit the sheet is refused.
    ///
    /// The **pages** are the pages that are placed, counted from one;
    /// every page of the document when they are not named.
    pdf.impose {
        area: "pdf",
        layer: "pdf",
        icon: "grid",
        mutates,
        undoable,
        params: {
            /// How many pages are across the sheet.
            columns: Number,
            /// How many pages are down the sheet.
            rows: Number,
            /// The width of the sheet, in points.
            width: Number,
            /// The height of the sheet, in points.
            height: Number,
            /// The pages that are placed, counted from one; every page
            /// of the document when they are not named.
            pages: Option<Json>,
        },
        run: {
            let id = COMMAND.to_string();
            let columns = self.columns.0;
            let rows = self.rows.0;
            let width = self.width.0;
            let height = self.height.0;
            for (name, value) in [("columns", columns), ("rows", rows)] {
                if !value.is_finite() || value.fract() != 0.0 || value < 1.0 {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the {name} of the grid is a whole number of one or more"),
                    });
                }
            }
            if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the size of the sheet is a width and a height".to_string(),
                });
            }
            let cells = (columns as u64) * (rows as u64);
            if cells > MAX_CELLS {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the grid holds {cells} cells, and the bound is {MAX_CELLS}"),
                });
            }
            // The **pages**: the pages of the document, in their order.
            let Some(tree) = crate::pageorder::the_tree(session.document()) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the document has no tree of pages, and there is nothing to place"
                        .to_string(),
                });
            };
            if tree.truncated {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the tree of pages is deeper than the reader reads".to_string(),
                });
            }
            let chosen: Vec<u64> = match &self.pages {
                None => tree.pages.clone(),
                Some(value) => {
                    let list = value.as_array().ok_or_else(|| EngineError::Failed {
                        id: id.clone(),
                        message: "the pages are a list of their numbers".to_string(),
                    })?;
                    let mut out: Vec<u64> = Vec::with_capacity(list.len());
                    for item in list {
                        let number = item.as_f64().filter(|number| {
                            number.is_finite() && number.fract() == 0.0 && *number >= 1.0
                        });
                        let Some(number) = number else {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: "a page of the list is not a number of a page".to_string(),
                            });
                        };
                        let Some(page) = tree.pages.get((number as usize) - 1) else {
                            return Err(EngineError::Failed {
                                id: id.clone(),
                                message: format!("the document has no page {number}"),
                            });
                        };
                        out.push(*page);
                    }
                    out
                }
            };
            if chosen.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "there is no page to place on the sheet".to_string(),
                });
            }
            if chosen.len() as u64 > cells {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the sheet holds {cells} page(s), and {} were asked for",
                        chosen.len()
                    ),
                });
            }
            // The **root** of the tree of pages: the sheet goes under it.
            let root = tree.root;
            // The **forms**: each page is a form of its own.
            let cell_width = width / columns;
            let cell_height = height / rows;
            let mut forms: Vec<Json> = Vec::new();
            let mut content = String::new();
            let mut number = crate::free::the_next_number(session.document(), 0);
            for (at, page) in chosen.iter().enumerate() {
                let Some(content_node) = content_of(session.document(), *page) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "the page {} has no content the tree can place on a sheet",
                            at + 1
                        ),
                    });
                };
                let Some(resources) = resources_of(session.document(), *page) else {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the page {} has no resources to draw with", at + 1),
                    });
                };
                let box_ = box_of(session.document(), *page);
                let page_width = (box_[2] - box_[0]).max(1.0);
                let page_height = (box_[3] - box_[1]).max(1.0);
                let scale = (cell_width / page_width).min(cell_height / page_height);
                let column = (at as u64) % (columns as u64);
                let row = (at as u64) / (columns as u64);
                let x = column as f64 * cell_width;
                let y = height - (row as f64 + 1.0) * cell_height;
                // The **form**: the content of the page, its resources,
                // and the box it is drawn in.
                let entries = vec![
                    json!(["Type", "XObject"]),
                    json!(["Subtype", "Form"]),
                    json!(["BBox", json!([box_[0], box_[1], box_[2], box_[3]])]),
                    json!(["Resources", resources]),
                    json!(["Contents", crate::a_reference(session, content_node, 0, COMMAND)?]),
                ];
                let data = json!({ "object": number, "entries": entries });
                let form = session
                    .document_mut()?
                    .add_node_with(format!("form {number}"), "pdf.object", None, data);
                forms.push(json!([
                    format!("Fm{at}"),
                    crate::a_reference(session, form, 0, COMMAND)?,
                ]));
                content.push_str(&format!(
                    "q {scale} 0 0 {scale} {x} {y} cm /Fm{at} Do Q\n"
                ));
                number += 1;
            }
            // The **content** of the sheet.
            let _stream = stream_of(session, "sheet", number, content.as_bytes())?;
            let stream_number = number;
            let entries = vec![
                json!(["Type", "Page"]),
                json!(["MediaBox", json!([0.0, 0.0, width, height])]),
                json!(["Resources", json!({ "entries": [
                    ["XObject", json!({ "entries": forms })]
                ] })]),
                json!(["Contents", json!({ "ref": [stream_number, 0] })]),
            ];
            let sheet_number = number + 1;
            let sheet = crate::add_a_page(session, sheet_number, entries, Some(root), COMMAND)?;
            Ok(Outcome::changed(format!("placed {} page(s) on the sheet", chosen.len())).with_data(
                json!({
                    "sheet": sheet,
                    "pages": chosen.len(),
                    "columns": columns,
                    "rows": rows,
                    "width": width,
                    "height": height,
                }),
            ))
        }
    }
}
