//! The **content** of a shape layer.
//!
//! A shape layer is a layer whose content is a **path**: its vertices
//! in the layer's own space, and whether the path is closed. The path
//! is a group in the layer's property tree — `contents/path/vertices` —
//! so every point of it is addressable like any other property.
//!
//! # What the port found
//!
//! - **The upstream's shapes are contents of a layer**: a rectangle, an
//!   ellipse, a star, a path — each its own group, numbered. Here the
//!   content of a shape layer is **one path**, and it is the layer's
//!   own.
//! - **The upstream's shape layer carries the shape's own settings** —
//!   its fill, its stroke, its transform, its repeater. Here the shape
//!   is the path and nothing else: the tree draws nothing, and a
//!   setting of a thing that is not drawn is a fact of no use.
//!
//! # What it does not do
//!
//! - **There is no rectangle, no ellipse and no star**: a shape is a
//!   path, and a path is made of vertices.
//! - **The shape is not drawn**, and the layer's own transform is not
//!   the shape's transform.

use craftkit_derive::commands;

use craftkit_sdk::serde_json;
use craftkit_sdk::{Bool, EngineError, NodeRef, Outcome};

use crate::masks::vertices_of;

/// The **group** the content of a shape layer is in.
///
/// The name is the application's own — like `transform` and `effects` —
/// and the content in it is a **path**.
const CONTENTS: &str = "contents";

/// The **layer** a node is, if it is one.
fn the_layer<'a>(
    session: &'a craftkit_sdk::Session,
    command: &str,
    node: u64,
) -> Result<&'a craftkit_sdk::Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no node `{node}`"),
        });
    };
    if found.kind != "fx.layer" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{node}` is a `{}` and not a layer", found.kind),
        });
    }
    Ok(found)
}

commands! {
    /// Give a layer a **shape**: a path is its content.
    ///
    /// The path is a group in the layer's property tree, so every point
    /// of it is addressable like any other property, and the path it
    /// was given before is **replaced**.
    ///
    /// A path of **no** vertices is refused: a shape is made of
    /// vertices.
    fx.layer.shape {
        area: "fx",
        layer: "fx",
        icon: "path",
        mutates,
        undoable,
        params: {
            /// The layer the shape goes on.
            layer: NodeRef,
            /// The vertices of the shape: `[[x, y], …]` in the layer's space.
            vertices: serde_json::Value,
            /// Whether the path is closed.
            closed: Option<Bool>,
        },
        run: {
            let id = "fx.layer.shape".to_string();
            let layer = self.layer.0;
            let node = the_layer(session, &id, layer)?;
            let vertices =
                vertices_of(&self.vertices, "a shape").map_err(|message| EngineError::Failed { id: id.clone(), message })?;
            if vertices.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "a shape is made of vertices, and this one is made of none".to_string(),
                });
            }
            let path = serde_json::json!({
                "vertices": vertices,
                "closed": self.closed.map(|closed| closed.0).unwrap_or(false),
            });
            let mut props = node.data.get("props").cloned().unwrap_or(serde_json::json!({}));
            props[CONTENTS] = serde_json::json!({ "path": path.clone() });
            if let Some(node) = session.document_mut()?.node_mut(layer) {
                node.data["props"] = props;
            }
            Ok(Outcome::changed(format!("the layer `{layer}` has a shape of {} vertex/vertices", vertices.len()))
                .with_data(serde_json::json!({ "layer": layer, "path": path })))

        }
    }
}
