//! The **flex layout** of a frame, the **anchoring** of an item to a frame
//! and the **primary text frame** of a document.
//!
//! A **frame** may lay out the items inside its rectangle by a flex rule: a
//! **direction** (a row or a column), a **gap** between the children, a
//! **justification** along the direction and an **alignment** across it.
//! Setting the rule places the children inside the frame.
//!
//! An **item** may be **anchored** to a frame, and it stays with the frame
//! it is anchored to: moving the frame moves the anchored item by the same
//! distance, and the anchored item keeps its offset from the frame.
//!
//! One **primary text frame** belongs to a document at a time: setting a
//! frame primary makes it the only primary frame of its document, and a
//! frame with no text is not a text frame to be made primary.
//!
//! The rules:
//!
//! - a **direction** the tree does not know, a **justification** or an
//!   **alignment** the tree does not know, and a **gap** that is negative or
//!   not a number are refused;
//! - a frame with **no rectangle** and a frame with **no children** are
//!   refused, and children that do not fit in the frame are refused rather
//!   than moved out of it;
//! - an anchored item that is **locked** may not be moved with its frame,
//!   and an item may not be anchored to itself;
//! - nothing is written before every check.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Number, Outcome, Relation, Session, Text};

use crate::items::{item_of, may_edit};

/// The kind of the **anchoring** relation: from the item to the frame.
pub const ANCHORED_TO: &str = "layout.anchored_to";

/// The **directions** a flex frame may lay its children out in.
pub const DIRECTIONS: [&str; 2] = ["row", "column"];

/// The **places** a flex frame may justify or align its children by.
pub const PLACES: [&str; 3] = ["start", "centre", "end"];

/// The **frame** a command is about.
fn frame_of(session: &Session, command: &str, frame: u64) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(frame) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no frame `{frame}`"),
        });
    };
    if node.kind != "layout.item.frame" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{frame}` is a `{}` and not a frame", node.kind),
        });
    }
    Ok(node.clone())
}

/// The **rectangle** of a node, if it has one.
fn rect_of(node: &Node) -> Option<(f64, f64, f64, f64)> {
    let rect = node.data.get("rect")?.as_object()?;
    let x = rect.get("x")?.as_f64().filter(|value| value.is_finite())?;
    let y = rect.get("y")?.as_f64().filter(|value| value.is_finite())?;
    let width = rect.get("width")?.as_f64().filter(|value| value.is_finite())?;
    let height = rect.get("height")?.as_f64().filter(|value| value.is_finite())?;
    Some((x, y, width, height))
}

/// The **document** a frame belongs to, found by walking up from the frame.
fn document_of(session: &Session, frame: u64) -> Option<u64> {
    let mut current = Some(frame);
    while let Some(id) = current {
        let node = session.document().node(id)?;
        if node.kind == "layout.document" {
            return Some(id);
        }
        current = session.document().parent_of(id).flatten();
    }
    None
}

/// The **flex rule** of a frame, as it is reported: its facts, or none.
pub fn flex_of(node: &Node) -> Json {
    match node.data.get("flex") {
        Some(value) if value.is_object() => value.clone(),
        _ => Json::Null,
    }
}

/// The **frame** an item is anchored to, if it is anchored.
pub fn anchor_frame_of(document: &Document, item: u64) -> Option<u64> {
    document
        .relations
        .iter()
        .find(|relation| relation.kind == ANCHORED_TO && relation.from == item)
        .map(|relation| relation.to)
}

/// The **anchor** of an item, as it is reported: the name of its frame, or
/// none.
pub fn anchor_of(document: &Document, item: u64) -> Json {
    match anchor_frame_of(document, item).and_then(|frame| document.node(frame)) {
        Some(frame) => json!(frame.name),
        None => Json::Null,
    }
}

/// Whether an item is the **primary text frame** of its document.
pub fn is_primary(document: &Document, item: &Node) -> bool {
    let mut current = Some(item.id);
    while let Some(id) = current {
        let Some(node) = document.node(id) else { return false };
        if node.kind == "layout.document" {
            return node.data.get("primary_frame").and_then(Json::as_u64) == Some(item.id);
        }
        current = document.parent_of(id).flatten();
    }
    false
}

/// The **primary text frame** of a document, as it is reported: its id, or
/// none.
pub fn primary_frame_of(document: &Node) -> Json {
    match document.data.get("primary_frame").and_then(Json::as_u64) {
        Some(frame) => json!(frame),
        None => Json::Null,
    }
}

commands! {
    /// **Lay out** the children of a frame by a flex rule.
    ///
    /// The children are the items inside the frame's rectangle. A row places
    /// them left to right and a column places them top to bottom, with the
    /// gap between them, the justification along the direction and the
    /// alignment across it.
    layout.frame.flex.set {
        area: "layout",
        layer: "layout",
        icon: "align",
        mutates,
        undoable,
        params: {
            /// The frame.
            frame: NodeRef,
            /// The direction of the flex rule: `row` or `column`.
            direction: Text,
            /// The gap between the children, in points; none is no gap.
            gap: Option<Number>,
            /// Where the row or the column sits inside the frame: `start`,
            /// `centre` or `end`.
            justify: Option<Text>,
            /// Where each child sits across the direction: `start`,
            /// `centre` or `end`.
            align: Option<Text>,
        },
        run: {
            let id = "layout.frame.flex.set".to_string();
            let frame = self.frame.0;
            let node = frame_of(session, &id, frame)?;
            may_edit(session, &node, &id)?;
            let direction = self.direction.0.trim().to_ascii_lowercase();
            if !DIRECTIONS.contains(&direction.as_str()) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("`{direction}` is not a direction: it is `row` or `column`"),
                });
            }
            let gap = match self.gap.as_ref() {
                Some(gap) => {
                    let value = gap.0;
                    if !value.is_finite() || value < 0.0 {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "{value} is not a gap: a gap is a number and not a negative one"
                            ),
                        });
                    }
                    value
                }
                None => 0.0,
            };
            let justify = match self.justify.as_ref() {
                Some(justify) => {
                    let value = justify.0.trim().to_ascii_lowercase();
                    if !PLACES.contains(&value.as_str()) {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "`{value}` is not a justification: it is `start`, `centre` or `end`"
                            ),
                        });
                    }
                    value
                }
                None => "start".to_string(),
            };
            let align = match self.align.as_ref() {
                Some(align) => {
                    let value = align.0.trim().to_ascii_lowercase();
                    if !PLACES.contains(&value.as_str()) {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "`{value}` is not an alignment: it is `start`, `centre` or `end`"
                            ),
                        });
                    }
                    value
                }
                None => "start".to_string(),
            };
            let Some((fx, fy, fw, fh)) = rect_of(&node) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the frame `{}` has no rectangle", node.name),
                });
            };
            let document = session.document();
            let mut children: Vec<(u64, f64, f64, f64, f64)> = document
                .walk()
                .filter(|other| other.id != frame && other.kind.starts_with("layout.item."))
                .filter_map(|other| {
                    let (x, y, width, height) = rect_of(other)?;
                    if x >= fx && y >= fy && x + width <= fx + fw && y + height <= fy + fh {
                        Some((other.id, x, y, width, height))
                    } else {
                        None
                    }
                })
                .collect();
            if children.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the frame `{}` has no children to lay out", node.name),
                });
            }
            if direction == "row" {
                children.sort_by(|a, b| {
                    a.1.partial_cmp(&b.1)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then(a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
                        .then(a.0.cmp(&b.0))
                });
            } else {
                children.sort_by(|a, b| {
                    a.2.partial_cmp(&b.2)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then(a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                        .then(a.0.cmp(&b.0))
                });
            }
            for child in &children {
                let other = document.node(child.0).cloned();
                let Some(other) = other else { continue };
                may_edit(session, &other, &id)?;
            }
            let count = children.len() as f64;
            let gap_total = gap * (count - 1.0);
            let total = if direction == "row" {
                children.iter().map(|child| child.3).sum::<f64>() + gap_total
            } else {
                children.iter().map(|child| child.4).sum::<f64>() + gap_total
            };
            if direction == "row" && total > fw {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the children of the frame `{}` do not fit: {total} is wider than {fw}",
                        node.name
                    ),
                });
            }
            if direction == "column" && total > fh {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the children of the frame `{}` do not fit: {total} is taller than {fh}",
                        node.name
                    ),
                });
            }
            let mut cursor = if direction == "row" {
                fx + match justify.as_str() {
                    "centre" => (fw - total) / 2.0,
                    "end" => fw - total,
                    _ => 0.0,
                }
            } else {
                fy + match justify.as_str() {
                    "centre" => (fh - total) / 2.0,
                    "end" => fh - total,
                    _ => 0.0,
                }
            };
            let mut placed: Vec<(u64, f64, f64, f64, f64)> = Vec::with_capacity(children.len());
            for child in children {
                let (child_id, _, _, width, height) = child;
                let (x, y) = if direction == "row" {
                    let y = fy + match align.as_str() {
                        "centre" => (fh - height) / 2.0,
                        "end" => fh - height,
                        _ => 0.0,
                    };
                    let x = cursor;
                    cursor += width + gap;
                    (x, y)
                } else {
                    let x = fx + match align.as_str() {
                        "centre" => (fw - width) / 2.0,
                        "end" => fw - width,
                        _ => 0.0,
                    };
                    let y = cursor;
                    cursor += height + gap;
                    (x, y)
                };
                placed.push((child_id, x, y, width, height));
            }
            let document = session.document_mut()?;
            for (child_id, x, y, width, height) in &placed {
                if let Some(child) = document.node_mut(*child_id) {
                    child.data["rect"] = json!({
                        "x": x,
                        "y": y,
                        "width": width,
                        "height": height,
                    });
                }
            }
            let flex = json!({
                "direction": direction,
                "gap": gap,
                "justify": justify,
                "align": align,
            });
            if let Some(frame_node) = document.node_mut(frame) {
                frame_node.data["flex"] = flex.clone();
            }
            let ids: Vec<Json> = placed.iter().map(|(child, _, _, _, _)| json!(child)).collect();
            Ok(Outcome::changed(format!("laid out the children of `{}`", node.name)).with_data(json!({
                "frame": frame,
                "flex": flex,
                "children": ids,
            })))
        }
    }

    /// **Anchor** an item to a frame.
    ///
    /// The anchored item stays with its frame: moving the frame moves the
    /// item by the same distance, keeping its offset.
    layout.item.anchor.set {
        area: "layout",
        layer: "layout",
        icon: "link",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// The frame it is anchored to.
            frame: NodeRef,
        },
        run: {
            let id = "layout.item.anchor.set".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            let frame = self.frame.0;
            let Some(target) = session.document().node(frame) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("there is no frame `{frame}`"),
                });
            };
            if target.kind != "layout.item.frame" {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{frame}` is a `{}` and not a frame", target.kind),
                });
            }
            if frame == item {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the item `{}` cannot be anchored to itself", node.name),
                });
            }
            let name = target.name.clone();
            let document = session.document_mut()?;
            document.remove_relations(|relation| relation.kind == ANCHORED_TO && relation.from == item);
            document.add_relation(Relation::with_payload(item, frame, ANCHORED_TO, json!({})));
            Ok(Outcome::changed(format!("anchored `{}` to `{name}`", node.name)).with_data(json!({
                "item": item,
                "frame": frame,
                "anchor": name,
            })))
        }
    }

    /// **Make** a frame the primary text frame of its document.
    ///
    /// Only one frame of a document is primary at a time; a frame with no
    /// text is not a text frame and is refused.
    layout.frame.primary.set {
        area: "layout",
        layer: "layout",
        icon: "list",
        mutates,
        undoable,
        params: {
            /// The frame.
            frame: NodeRef,
        },
        run: {
            let id = "layout.frame.primary.set".to_string();
            let frame = self.frame.0;
            let node = frame_of(session, &id, frame)?;
            let has_text = session
                .document()
                .relations
                .iter()
                .any(|relation| relation.kind == "layout.text" && relation.from == frame);
            if !has_text {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the frame `{}` has no text, and a primary frame is a text frame", node.name),
                });
            }
            let Some(document) = document_of(session, frame) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the frame `{}` is not in a document", node.name),
                });
            };
            if let Some(document_node) = session.document_mut()?.node_mut(document) {
                document_node.data["primary_frame"] = json!(frame);
            }
            Ok(Outcome::changed(format!("`{}` is the primary text frame", node.name)).with_data(json!({
                "document": document,
                "frame": frame,
                "primary": true,
            })))
        }
    }
}
