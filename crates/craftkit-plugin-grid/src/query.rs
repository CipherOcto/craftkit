//! The **connection**: a named link to another file on disk, and the
//! value it last read.
//!
//! A connection is a **node** of its own under the workbook it belongs
//! to. It holds:
//!
//! - the **name** the connection is called by;
//! - the **path** of the file on disk it links to;
//! - the **value** it last read from that file.
//!
//! The value is a **snapshot**: the file may change, and the document
//! cannot know what the file holds now, so what it held when the
//! connection last read it is a fact of the document. It is not
//! derived, and it is not stored as a formula: it is what was read,
//! and a **refresh** reads it again.
//!
//! # The tree fetches nothing from the network
//!
//! A connection names a **file on disk**. A path that names the
//! network — `http:`, `https:` — is refused by name: the tree reads
//! what is on the machine and nothing else.
//!
//! And a file that is **gone** is refused by name too, and the
//! connection keeps the value it last read: a value that was read is a
//! value the document holds, and a file that has gone does not take it
//! away.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Outcome, Text};

/// The most **bytes** a file a connection links to may hold.
pub const MAX_QUERY_BYTES: u64 = 1_048_576;

/// The most **characters** the name of a connection may hold.
pub const MAX_QUERY_NAME: usize = 255;

/// The **kind** of the nodes that are connections.
pub const CONNECTION_KIND: &str = "grid.connection";

/// The **path** of the file a connection links to.
pub fn path_of(node: &craftkit_sdk::Node) -> String {
    node.data.get("path").and_then(Json::as_str).unwrap_or_default().to_string()
}

/// The **value** a connection last read, if it has read one.
pub fn value_of(node: &craftkit_sdk::Node) -> Option<String> {
    node.data.get("value").and_then(Json::as_str).map(|text| text.to_string())
}

/// A **path** that names the network is refused.
fn is_remote(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.starts_with("http:") || lower.starts_with("https:") || lower.starts_with("ftp:")
}

/// The **name** of a connection: what the tree calls a name.
fn name_of(text: &str, id: &str) -> Result<String, EngineError> {
    let name = text.trim().to_string();
    if name.is_empty() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a connection has a name".to_string(),
        });
    }
    if name.chars().count() > MAX_QUERY_NAME {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the name of a connection is at most {MAX_QUERY_NAME} characters"),
        });
    }
    Ok(name)
}

/// The **connections** of a workbook, by their node.
fn connections_of(workbook: &craftkit_sdk::Node) -> Vec<&craftkit_sdk::Node> {
    workbook
        .children
        .iter()
        .filter(|child| child.kind == CONNECTION_KIND)
        .map(|child| child.as_ref())
        .collect()
}

commands! {
    /// **Add** a **connection**: a named link to another file on disk.
    ///
    /// The connection reads the file at once, so it holds the value it
    /// read, and a **refresh** reads it again.
    ///
    /// A name that is already taken is refused by name, and so is a
    /// path that names the network: the tree reads what is on the
    /// machine and nothing else.
    grid.query.add {
        area: "grid",
        layer: "grid",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The workbook the connection belongs to.
            workbook: NodeRef,
            /// What to call the connection.
            name: Text,
            /// The file on disk the connection links to.
            path: Text,
        },
        run: {
            let id = "grid.query.add".to_string();
            let workbook = self.workbook.0;
            let Some(node) = session.document().node(workbook) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no workbook `{workbook}`"),
                });
            };
            if node.kind != "grid.workbook" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{workbook}` is not a workbook"),
                });
            }
            let name = name_of(&self.name.0, &id)?;
            let path = self.path.0.trim().to_string();
            if path.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a connection links to a file, and this is not a path".to_string(),
                });
            }
            if is_remote(&path) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "`{path}` names the network: the tree reads what is on the machine and nothing else"
                    ),
                });
            }
            if connections_of(node).iter().any(|other| other.name == name) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is already a connection called `{name}`"),
                });
            }
            // The **value**: the file, read.
            let value = read_the_file(&path).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message: format!("the file `{path}` cannot be read: {message}"),
            })?;
            let connection = session.document_mut()?.add_node_with_under(
                Some(workbook),
                name.clone(),
                CONNECTION_KIND,
                None,
                json!({ "path": path, "value": value }),
            );
            Ok(Outcome::changed(format!("added the connection `{name}`")).with_data(json!({
                "id": connection,
                "workbook": workbook,
                "name": name,
                "path": path,
            })))

        }
    }

    /// **Read** the **connections** of a workbook: what they are called,
    /// what file they link to, and the value they last read.
    grid.query.list {
        area: "grid",
        layer: "grid",
        icon: "list",
        params: {
            /// The workbook whose connections are read.
            workbook: NodeRef,
        },
        run: {
            let id = "grid.query.list".to_string();
            let workbook = self.workbook.0;
            let Some(node) = session.document().node(workbook) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no workbook `{workbook}`"),
                });
            };
            if node.kind != "grid.workbook" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{workbook}` is not a workbook"),
                });
            }
            let connections: Vec<Json> = connections_of(node)
                .into_iter()
                .map(|connection| {
                    json!({
                        "id": connection.id,
                        "name": connection.name,
                        "path": path_of(connection),
                        "value": value_of(connection),
                    })
                })
                .collect();
            Ok(Outcome::new(format!("{} connection(s)", connections.len())).with_data(json!({
                "workbook": workbook,
                "connections": connections,
            })))

        }
    }

    /// **Refresh** a **connection**: read its file again, and hold the
    /// value it read.
    ///
    /// A file that is gone is refused by name, and the connection keeps
    /// the value it last read: a value that was read is a value the
    /// document holds.
    grid.query.refresh {
        area: "grid",
        layer: "grid",
        icon: "refresh",
        mutates,
        undoable,
        params: {
            /// The connection that is refreshed.
            connection: NodeRef,
        },
        run: {
            let id = "grid.query.refresh".to_string();
            let connection = self.connection.0;
            let Some(node) = session.document().node(connection) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no connection `{connection}`"),
                });
            };
            if node.kind != CONNECTION_KIND {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{connection}` is a `{}` and not a connection", node.kind),
                });
            }
            let name = node.name.clone();
            let path = path_of(node);
            let value = read_the_file(&path).map_err(|message| EngineError::Failed {
                id: id.clone(),
                message: format!("the connection `{name}` cannot be refreshed: {message}"),
            })?;
            if let Some(node) = session.document_mut()?.node_mut(connection) {
                node.data["value"] = json!(value);
            }
            Ok(Outcome::changed(format!("refreshed the connection `{name}`")).with_data(json!({
                "id": connection,
                "name": name,
                "path": path,
                "value": value,
            })))

        }
    }

    /// **Take** a **connection** away.
    grid.query.remove {
        area: "grid",
        layer: "grid",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The connection that is taken away.
            connection: NodeRef,
        },
        run: {
            let id = "grid.query.remove".to_string();
            let connection = self.connection.0;
            let Some(node) = session.document().node(connection) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no connection `{connection}`"),
                });
            };
            if node.kind != CONNECTION_KIND {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{connection}` is a `{}` and not a connection", node.kind),
                });
            }
            let name = node.name.clone();
            session.document_mut()?.remove_node(connection);
            Ok(Outcome::changed(format!("took the connection `{name}` away")).with_data(json!({
                "id": connection,
                "name": name,
            })))

        }
    }
}

/// Read the file of a connection, within the tree's bound.
fn read_the_file(path: &str) -> Result<String, String> {
    craftkit_sdk::files::read_text_bounded(std::path::Path::new(path), MAX_QUERY_BYTES)
}
