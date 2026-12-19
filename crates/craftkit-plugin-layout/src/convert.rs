//! The **conversion** of one structure into another: text into a table, and
//! documents into a book.
//!
//! A **text** may be converted into a table: its lines are the rows and the
//! tabs divide the cells. The table holds the text that was converted, and a
//! text that cannot be a table — an empty text, or rows with a different
//! number of cells — is refused rather than padded or cut.
//!
//! A **book** is built from documents: the documents it was built from are
//! held in the order they were given, and a document that is not in the
//! tree, or a node that is not a document, is refused.
//!
//! Both rewrite the document's structure rather than a fact of one thing:
//! the table and the book are nodes under the document, and their facts are
//! derived when they are read.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Outcome, Session, Text};

/// The kind of a **table** node.
const TABLE_KIND: &str = "layout.table";

/// The kind of a **book** node.
const BOOK_KIND: &str = "layout.book";

/// The **document** a command is about.
fn document_of(session: &Session, command: &str, document: u64) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(document) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no document `{document}`"),
        });
    };
    if node.kind != "layout.document" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{document}` is a `{}` and not a document", node.kind),
        });
    }
    Ok(node.clone())
}

/// The **rows** a text makes: its lines are the rows and the tabs divide
/// the cells, and every row has the same number of cells.
fn rows_of(text: &str, id: &str) -> Result<Vec<Vec<String>>, EngineError> {
    if text.trim().is_empty() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "there is no text to convert: a table is made of rows".to_string(),
        });
    }
    let normalized = text.replace("\r\n", "\n");
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut width: Option<usize> = None;
    for (index, line) in normalized.lines().enumerate() {
        let cells: Vec<String> = line.split('\t').map(|cell| cell.trim().to_string()).collect();
        match width {
            None => width = Some(cells.len()),
            Some(width) if width != cells.len() => {
                return Err(EngineError::Failed {
                    id: id.to_string(),
                    message: format!(
                        "row {} has {} cell(s) and the first row has {width}: a table's rows have the same number of cells",
                        index + 1,
                        cells.len()
                    ),
                });
            }
            Some(_) => {}
        }
        rows.push(cells);
    }
    if rows.is_empty() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "there is no text to convert: a table is made of rows".to_string(),
        });
    }
    Ok(rows)
}

/// The **facts** of a table: its rows, its columns and its cells.
pub fn table_facts(node: &Node) -> Json {
    let rows = node.data.get("rows").cloned().unwrap_or_else(|| json!([]));
    let list = rows.as_array();
    let columns =
        list.and_then(|rows| rows.first()).and_then(|row| row.as_array()).map(|row| row.len()).unwrap_or(0);
    let count = list.map(|rows| rows.len()).unwrap_or(0);
    json!({
        "rows": rows,
        "columns": columns,
        "cells": count * columns,
    })
}

/// The **facts** of a book: the documents it was built from, in order, and
/// how many there are.
pub fn book_facts(node: &Node) -> Json {
    let documents = node.data.get("documents").cloned().unwrap_or_else(|| json!([]));
    let count = documents.as_array().map(|documents| documents.len()).unwrap_or(0);
    json!({
        "documents": documents,
        "count": count,
    })
}

commands! {
    /// **Convert** a text into a table.
    ///
    /// The lines of the text are the rows and the tabs divide the cells. An
    /// empty text and rows with a different number of cells are refused.
    layout.text.to.table {
        area: "layout",
        layer: "layout",
        icon: "list",
        mutates,
        undoable,
        params: {
            /// The document the table goes in.
            document: NodeRef,
            /// What to call the table.
            name: Text,
            /// The text to convert: its lines are the rows and its tabs
            /// divide the cells.
            text: Text,
        },
        run: {
            let id = "layout.text.to.table".to_string();
            let document = self.document.0;
            document_of(session, &id, document)?;
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed { id, message: "a table has a name".to_string() });
            }
            let rows = rows_of(&self.text.0, &id)?;
            let columns = rows.first().map(|row| row.len()).unwrap_or(0);
            let cells = rows.len() * columns;
            let table = session.document_mut()?.add_node_with_under(
                Some(document),
                name.clone(),
                TABLE_KIND,
                None,
                json!({ "rows": rows.clone() }),
            );
            Ok(Outcome::changed(format!("converted the text into the table `{name}`")).with_data(json!({
                "document": document,
                "id": table,
                "name": name,
                "rows": rows,
                "columns": columns,
                "cells": cells,
            })))
        }
    }

    /// **Build** a book from documents.
    ///
    /// The book holds the documents it was built from, in the order they
    /// were given; a document that is not in the tree and a node that is not
    /// a document are refused.
    layout.book.build {
        area: "layout",
        layer: "layout",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The document the book goes in.
            document: NodeRef,
            /// What to call the book.
            name: Text,
            /// The documents the book is built from, in order.
            documents: Json,
        },
        run: {
            let id = "layout.book.build".to_string();
            let document = self.document.0;
            document_of(session, &id, document)?;
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed { id, message: "a book has a name".to_string() });
            }
            let Some(list) = self.documents.as_array() else {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "{} is not a list of documents: a book is built from a list of documents",
                        self.documents
                    ),
                });
            };
            if list.is_empty() {
                return Err(EngineError::Failed { id, message: "a book has documents".to_string() });
            }
            let mut documents: Vec<u64> = Vec::with_capacity(list.len());
            for entry in list {
                let Some(document_id) = entry.as_u64() else {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("{entry} is not a document: a document is named by its id"),
                    });
                };
                let Some(node) = session.document().node(document_id) else {
                    return Err(EngineError::Failed {
                        id,
                        message: format!("there is no document `{document_id}`"),
                    });
                };
                if node.kind != "layout.document" {
                    return Err(EngineError::Failed {
                        id,
                        message: format!(
                            "the node `{document_id}` is a `{}` and not a document",
                            node.kind
                        ),
                    });
                }
                documents.push(document_id);
            }
            let book = session.document_mut()?.add_node_with_under(
                Some(document),
                name.clone(),
                BOOK_KIND,
                None,
                json!({ "documents": documents.clone() }),
            );
            Ok(Outcome::changed(format!("built the book `{name}`")).with_data(json!({
                "document": document,
                "id": book,
                "name": name,
                "documents": documents.clone(),
                "count": documents.len(),
            })))
        }
    }
}
