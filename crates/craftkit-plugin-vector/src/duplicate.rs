//! The **duplicate** of a path.
//!
//! A copy of a path is a **path of its own**: it has its own id, it
//! has its own place in the document, and changing it does not change
//! the path it was made from.
//!
//! # What the port found
//!
//! - **The upstream duplicates the selection**, and the copies go
//!   **directly above** their originals and are **selected** afterwards.
//!   Here a path is duplicated on its own, and the copy is in front of
//!   the path it was made from.
//! - **The upstream's offset is optional** and is nothing when it is
//!   not given, so the copy is made **in place**. Here it is the same:
//!   the copy is in place until it is moved.
//! - **The upstream copies the object whole** — its paint, its
//!   transform, its name — and gives the copy a new id. Here the copy
//!   is the path's own payload with a new id and a transform that says
//!   where the copy is.
//!
//! # What it does not do
//!
//! - **There is no duplicate of a whole selection**: the path is the
//!   thing that is duplicated, and a selection of many is many
//!   duplications.
//! - **The copies of a grid, a mirror and a ring are not this**: they
//!   are copies that are placed by a rule (the modules `paths`), and
//!   this is a copy that is placed by hand.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Text};

use crate::geom;

commands! {
    /// **Duplicate** a path: a copy of it that is a path of its own.
    ///
    /// The copy is the **same shape with the same paint**, and it is
    /// moved by **dx** and **dy** — and by nothing when they are not
    /// said, so that the copy is made in place.
    ///
    /// The copy is a **node of its own**: it has its own id, and
    /// changing it does not change the path it was made from.
    vector.path.duplicate {
        area: "vector",
        layer: "vector",
        icon: "copy",
        mutates,
        undoable,
        menu: ("Edit"),
        params: {
            /// The path to duplicate.
            path: NodeRef,
            /// How far the copy is moved, across.
            dx: Option<Number>,
            /// How far the copy is moved, down.
            dy: Option<Number>,
            /// What to call the copy.
            name: Option<Text>,
        },
        run: {
            let id = "vector.path.duplicate".to_string();
            let path = self.path.0;
            let vector = crate::vector_of(session, path)?;
            let node = session.document().node(path).ok_or_else(|| EngineError::Failed {
                id: id.clone(),
                message: format!("there is no node `{path}`"),
            })?;
            // The **offset**: the copy is in place until it is moved.
            let dx = self.dx.map(|dx| dx.0).unwrap_or(0.0);
            let dy = self.dy.map(|dy| dy.0).unwrap_or(0.0);
            if !dx.is_finite() || !dy.is_finite() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "the offset of a copy is a number".to_string(),
                });
            }
            let name = match &self.name {
                Some(name) => {
                    let name = name.0.trim().to_string();
                    if name.is_empty() {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: "a copy has a name".to_string(),
                        });
                    }
                    name
                }
                None => format!("{} copy", node.name),
            };
            let move_by = geom::Matrix::translate(dx, dy);
            let copy = crate::a_copy(session, &vector, move_by, name.clone())?;
            Ok(Outcome::changed(format!("the path is duplicated as `{name}`")).with_data(json!({
                "id": path,
                "copy": copy,
                "name": name,
            })))

        }
    }
}
