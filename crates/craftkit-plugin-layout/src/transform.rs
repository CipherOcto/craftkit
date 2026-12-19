//! The **transformations** of an item: its shear, its flip and the stack of
//! the transformations it carries.
//!
//! An item may be turned (its rotation, in `rotation.rs`), **sheared** and
//! **flipped** about its middle. The shear and the flip are facts of the
//! item, and the **stack** of transformations — the rotation, the shear
//! and the flip — may be **cleared** in one go, which takes the facts
//! away rather than writing none of them down.
//!
//! The rules:
//!
//! - a **shear** is an angle in degrees, from minus eighty-five to
//!   eighty-five: a slant wider than that is not a shear of a shape, and
//!   a shear that is not a number is refused;
//! - a **flip** is whether the item is flipped horizontally and whether it
//!   is flipped vertically, and an item that has not been flipped is
//!   flipped neither way;
//! - an item that is **locked** may not be sheared, flipped or cleared,
//!   like every other edit;
//! - an item with **no transformations** says none: its rotation and its
//!   shear are zero and its flip is neither way, and a cleared item has no
//!   transformation facts written in it at all.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, EngineError, Node, NodeRef, Number, Outcome};

use crate::items::{item_of, may_edit};

/// The **most** an item may be sheared, in degrees.
const MAX_SHEAR: f64 = 85.0;

/// The **shear** of an item, in degrees. An item that is not sheared is
/// sheared by no degrees at all.
pub fn shear_of(item: &Node) -> f64 {
    item.data.get("shear").and_then(|shear| shear.as_f64()).filter(|shear| shear.is_finite()).unwrap_or(0.0)
}

/// The **flip** of an item: whether it is flipped horizontally and whether
/// it is flipped vertically.
pub fn flip_of(item: &Node) -> (bool, bool) {
    let flip = item.data.get("flip");
    let flag =
        |name: &str| flip.and_then(|flip| flip.get(name)).and_then(|value| value.as_bool()).unwrap_or(false);
    (flag("horizontal"), flag("vertical"))
}

/// The **flip** of an item, as it is reported.
pub fn flip_json(item: &Node) -> Json {
    let (horizontal, vertical) = flip_of(item);
    json!({ "horizontal": horizontal, "vertical": vertical })
}

commands! {
    /// **Shear** an item: the slant of its shape, in degrees.
    ///
    /// A shear is an angle from minus eighty-five to eighty-five degrees,
    /// and a shear outside that is refused rather than clamped.
    layout.item.shear.set {
        area: "layout",
        layer: "layout",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// The shear, in degrees, from minus eighty-five to
            /// eighty-five.
            degrees: Number,
        },
        run: {
            let id = "layout.item.shear.set".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            let degrees = self.degrees.0;
            if !degrees.is_finite() || !(-MAX_SHEAR..=MAX_SHEAR).contains(&degrees) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "{degrees} is not a shear: a shear is an angle from minus {MAX_SHEAR} to {MAX_SHEAR} degrees"
                    ),
                });
            }
            if let Some(node) = session.document_mut()?.node_mut(item) {
                node.data["shear"] = json!(degrees);
            }
            Ok(Outcome::changed(format!("the item `{item}` is sheared {degrees} degrees"))
                .with_data(json!({ "item": item, "degrees": degrees })))

        }
    }

    /// **Flip** an item about its middle.
    ///
    /// A flip is horizontal, vertical, both or neither; a side that is
    /// not said keeps the flip it had.
    layout.item.flip.set {
        area: "layout",
        layer: "layout",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// Whether it is flipped horizontally.
            horizontal: Option<Bool>,
            /// Whether it is flipped vertically.
            vertical: Option<Bool>,
        },
        run: {
            let id = "layout.item.flip.set".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            if self.horizontal.is_none() && self.vertical.is_none() {
                return Err(EngineError::Failed {
                    id,
                    message: "the command says nothing to change".to_string(),
                });
            }
            let (mut horizontal, mut vertical) = flip_of(&node);
            if let Some(given) = &self.horizontal {
                horizontal = given.0;
            }
            if let Some(given) = &self.vertical {
                vertical = given.0;
            }
            if let Some(node) = session.document_mut()?.node_mut(item) {
                node.data["flip"] = json!({ "horizontal": horizontal, "vertical": vertical });
            }
            Ok(Outcome::changed(format!(
                "the item `{item}` is flipped {}",
                match (horizontal, vertical) {
                    (true, true) => "both ways",
                    (true, false) => "horizontally",
                    (false, true) => "vertically",
                    (false, false) => "neither way",
                }
            ))
            .with_data(json!({
                "item": item,
                "flip": { "horizontal": horizontal, "vertical": vertical },
            })))

        }
    }

    /// **Clear** the transformations of an item: its rotation, its shear
    /// and its flip.
    ///
    /// The facts are taken away rather than written down as none, so a
    /// cleared item carries no transformation fact at all.
    layout.item.transform.clear {
        area: "layout",
        layer: "layout",
        icon: "trash",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
        },
        run: {
            let id = "layout.item.transform.clear".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            if let Some(node) = session.document_mut()?.node_mut(item)
                && let Some(map) = node.data.as_object_mut()
            {
                map.remove("rotation");
                map.remove("shear");
                map.remove("flip");
            }
            Ok(Outcome::changed(format!("the transformations of the item `{item}` are cleared"))
                .with_data(json!({
                    "item": item,
                    "rotation": 0.0,
                    "radians": 0.0,
                    "shear": 0.0,
                    "flip": { "horizontal": false, "vertical": false },
                })))

        }
    }
}
