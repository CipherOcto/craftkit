//! The **blocks** of a drawing, and the **attributes** they carry.
//!
//! A block is a part of a drawing that may be inserted more than once,
//! and an **attribute** is a value the block carries: a name and what
//! the name is worth. The insert of a block may change the value of an
//! attribute, and the value is the block's own — it is not the insert's
//! and it is not the drawing's.
//!
//! # The rules
//!
//! - **A block has a name.** A block that is not named is not a block.
//! - **An attribute has a name and a value.** An attribute without a
//!   name is not an attribute, and an attribute without a value says
//!   nothing, and a thing that says nothing is not carried.
//! - **The value of an attribute may change.** An attribute that is
//!   written again is the same attribute with a new value.
//! - **An attribute belongs to a block.** An attribute on a block that
//!   is not there is refused by name, and so is an attribute on a node
//!   that is not a block.
//!
//! # What the port found
//!
//! - **The upstream's attributes are more than a value.** An attribute
//!   there is a definition — a tag, a prompt, a default, a place, a
//!   height, a justification and a style — and the value that is put in
//!   is a separate thing that the insert carries. Here the attribute is
//!   **a name and a value**, and it is the block's own: the tree's
//!   block is a part of a drawing, and the value belongs to it.
//! - **The upstream's file carries attributes as entities.** A DXF file
//!   holds an attribute as an `ATTRIB` record inside the block, with
//!   its tag and its value in two different places of the record. Here
//!   the attribute is the block's **map** of names to values, and the
//!   file's records are read into it and written out of it.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, NodeRef, Outcome, Session, Text};

/// The **attributes** of a block, as the payload holds them.
pub(crate) fn attributes_of(node: &craftkit_sdk::Node) -> Vec<(String, String)> {
    node.data
        .get("attributes")
        .and_then(|attributes| attributes.as_object())
        .map(|attributes| {
            attributes
                .iter()
                .map(|(name, value)| {
                    (name.clone(), value.as_str().map(|value| value.to_string()).unwrap_or_default())
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The **block** a node is, if it is one.
fn the_block<'a>(
    session: &'a Session,
    id: u64,
    command: &str,
) -> Result<&'a craftkit_sdk::Node, EngineError> {
    let Some(node) = session.document().node(id) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no block `{id}`"),
        });
    };
    if node.kind != "cad.block" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{id}` is a `{}` and not a block", node.kind),
        });
    }
    Ok(node)
}

commands! {
    /// Put a **block** in a drawing.
    cad.block.add {
        area: "cad",
        layer: "cad",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The drawing it goes in.
            drawing: NodeRef,
            /// The block's name.
            name: Text,
        },
        run: {
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed {
                    id: "cad.block.add".to_string(),
                    message: "a block has a name".to_string(),
                });
            }
            let drawing = self.drawing.0;
            if session.document().node(drawing).is_none() {
                return Err(EngineError::Failed {
                    id: "cad.block.add".to_string(),
                    message: format!("there is no drawing `{drawing}`"),
                });
            }
            let id = session.document_mut()?.add_node_with_under(
                Some(drawing),
                name.clone(),
                "cad.block",
                None,
                json!({}),
            );
            Ok(Outcome::changed(format!("added the block `{name}`")).with_data(json!({ "id": id, "name": name })))

        }
    }

    /// Give a **block** an **attribute**.
    ///
    /// The attribute is a **name** and a **value**, and the value is the
    /// block's own. An attribute that is written again is the same
    /// attribute with a new value.
    cad.block.attribute.add {
        area: "cad",
        layer: "cad",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The block the attribute belongs to.
            block: NodeRef,
            /// The attribute's **name**.
            name: Text,
            /// What the name is worth.
            value: Text,
        },
        run: {
            let id = "cad.block.attribute.add".to_string();
            let block = self.block.0;
            the_block(session, block, &id)?;
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "an attribute has a name".to_string(),
                });
            }
            let value = self.value.0.clone();
            if value.is_empty() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the attribute `{name}` has no value, and a thing that says nothing \
                                      is not carried"),
                });
            }
            let Some(node) = session.document_mut()?.node_mut(block) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no block `{block}`"),
                });
            };
            let mut attributes = node
                .data
                .get("attributes")
                .and_then(|attributes| attributes.as_object())
                .cloned()
                .unwrap_or_default();
            attributes.insert(name.clone(), json!(value.clone()));
            node.data["attributes"] = Json::Object(attributes);
            Ok(Outcome::changed(format!("the block `{block}` has the attribute `{name}`")).with_data(
                json!({ "block": block, "name": name, "value": value }),
            ))

        }
    }

    /// **Read** the **attributes** of a block.
    ///
    /// The attributes are the block's own, and they are read back as
    /// they were written.
    cad.block.attribute.list {
        area: "cad",
        layer: "cad",
        icon: "list",
        params: {
            /// The block.
            block: NodeRef,
        },
        run: {
            let id = "cad.block.attribute.list".to_string();
            let block = self.block.0;
            let node = the_block(session, block, &id)?;
            let attributes: Vec<Json> = attributes_of(node)
                .into_iter()
                .map(|(name, value)| json!({ "name": name, "value": value }))
                .collect();
            Ok(Outcome::changed(format!("the block `{block}` has {} attributes", attributes.len()))
                .with_data(json!({ "block": block, "attributes": attributes })))

        }
    }
}
