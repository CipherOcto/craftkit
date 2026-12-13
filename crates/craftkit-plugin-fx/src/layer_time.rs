//! The **time of a layer**: its in point and its out point.
//!
//! A layer may be shown for only part of a composition: its **in point**
//! is the frame it starts at, and its **out point** is the frame it ends
//! at. Both are facts of the **layer**, and they are frames of the
//! composition the layer is in.
//!
//! # The rules
//!
//! - A point is a **whole number of frames**, and a number that is not
//!   one is refused.
//! - The in point is **not before the start** of the composition, and
//!   the out point is **not after the end** of it: a layer is shown
//!   inside the composition it is in.
//! - The out point is **after** the in point: a layer with no time in
//!   it is not a layer that is shown.
//! - A layer with **no points** of its own is shown for the whole of
//!   its composition: its in point is the start and its out point is
//!   the end.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{EngineError, NodeRef, Number, Outcome, Session};

/// The **composition** a node is, if it is one.
fn the_comp<'a>(
    session: &'a Session,
    command: &str,
    node: u64,
) -> Result<&'a craftkit_sdk::Node, EngineError> {
    let Some(found) = session.document().node(node) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no composition `{node}`"),
        });
    };
    if found.kind != "fx.comp" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{node}` is a `{}` and not a composition", found.kind),
        });
    }
    Ok(found)
}

/// The **layer** of a composition, if it is one.
fn the_layer(session: &Session, command: &str, comp: u64, layer: u64) -> Result<(), EngineError> {
    let node = the_comp(session, command, comp)?;
    if !node.children.iter().any(|child| child.id == layer && child.kind == "fx.layer") {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no layer `{layer}` in the composition `{comp}`"),
        });
    }
    Ok(())
}

/// The **length** of a composition in frames.
pub(crate) fn length_of(comp: &craftkit_sdk::Node) -> u64 {
    comp.data.get("duration").and_then(|frames| frames.as_u64()).unwrap_or(0)
}

/// A **frame** a number says, if it is one.
fn frame_of(id: &str, number: Number, what: &str) -> Result<u64, EngineError> {
    let frame = number.0;
    if !frame.is_finite() || frame.fract() != 0.0 || frame < 0.0 {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the {what} of a layer is a whole number of frames"),
        });
    }
    Ok(frame as u64)
}

/// The **points** of a layer, as they are kept: the in point and the
/// out point, and the composition's own end for the out point of a
/// layer that has none.
pub(crate) fn points_of(layer: &craftkit_sdk::Node, length: u64) -> (u64, u64) {
    let in_point = layer.data.get("in_point").and_then(|frame| frame.as_u64()).unwrap_or(0);
    let out_point = layer.data.get("out_point").and_then(|frame| frame.as_u64()).unwrap_or(length);
    (in_point, out_point)
}

commands! {
    /// **Set** the **in point** and the **out point** of a layer.
    ///
    /// The points are frames of the composition the layer is in, and a
    /// point that is not one is refused. The out point is **after** the
    /// in point, and both are inside the composition: a layer is shown
    /// inside the composition it is in.
    ///
    /// A point that is not named keeps the one the layer had.
    fx.layer.inout {
        area: "fx",
        layer: "fx",
        icon: "clock",
        mutates,
        undoable,
        params: {
            /// The composition.
            comp: NodeRef,
            /// The layer.
            layer: NodeRef,
            /// The frame the layer starts at.
            in_point: Option<Number>,
            /// The frame the layer ends at.
            out_point: Option<Number>,
        },
        run: {
            let id = "fx.layer.inout".to_string();
            let comp = self.comp.0;
            let layer = self.layer.0;
            the_layer(session, &id, comp, layer)?;
            if self.in_point.is_none() && self.out_point.is_none() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: "a point is named or it is not".to_string(),
                });
            }
            let node = the_comp(session, &id, comp)?;
            let length = length_of(node);
            let Some(found) = session.document().node(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no layer `{layer}`"),
                });
            };
            let (current_in, current_out) = points_of(found, length);
            let in_point = match &self.in_point {
                Some(point) => frame_of(&id, *point, "in point")?,
                None => current_in,
            };
            let out_point = match &self.out_point {
                Some(point) => frame_of(&id, *point, "out point")?,
                None => current_out,
            };
            // The points are **inside** the composition.
            if in_point > length || out_point > length {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the points of a layer are inside the composition, and it is {length} frames long"
                    ),
                });
            }
            if out_point <= in_point {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the out point {out_point} is not after the in point {in_point}"),
                });
            }
            let Some(node) = session.document_mut()?.node_mut(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no layer `{layer}`"),
                });
            };
            node.data["in_point"] = json!(in_point);
            node.data["out_point"] = json!(out_point);
            Ok(Outcome::changed(format!("the layer `{layer}` runs from {in_point} to {out_point}"))
                .with_data(json!({ "comp": comp, "layer": layer, "in_point": in_point, "out_point": out_point })))

        }
    }

    /// **Read** the **in point** and the **out point** of a layer.
    ///
    /// The points are read back as they were written, and a layer with
    /// no points of its own is shown for the whole of its composition:
    /// its in point is the start and its out point is the end.
    fx.layer.inout.get {
        area: "fx",
        layer: "fx",
        icon: "clock",
        params: {
            /// The composition.
            comp: NodeRef,
            /// The layer.
            layer: NodeRef,
        },
        run: {
            let id = "fx.layer.inout.get".to_string();
            let comp = self.comp.0;
            let layer = self.layer.0;
            the_layer(session, &id, comp, layer)?;
            let node = the_comp(session, &id, comp)?;
            let length = length_of(node);
            let Some(found) = session.document().node(layer) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no layer `{layer}`"),
                });
            };
            let (in_point, out_point) = points_of(found, length);
            Ok(Outcome::new(format!("the layer `{layer}` runs from {in_point} to {out_point}"))
                .with_data(json!({ "comp": comp, "layer": layer, "in_point": in_point, "out_point": out_point })))

        }
    }
}
