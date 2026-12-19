//! The **order** the items of a spread are drawn in.
//!
//! The items of a spread are its children, and the children are drawn
//! in the order they stand in: the first is drawn first and so it is
//! **at the back**, and the last is drawn last and so it is **at the
//! front**.
//!
//! The rules:
//!
//! - a command moves **one** item, because a command that takes a
//!   selection is a command that does not say what it does;
//! - the pages of a spread are **not** items, and they keep their
//!   places: only the order of the items among themselves changes;
//! - a **locked** item may not be edited, and the order is an edit;
//! - an item that is already where it was told to go **does not
//!   move**, and the command says so rather than saying that
//!   something changed.
//! - **aligning** puts a set of items on one edge or one centre line of
//!   their common box, and **distributing** spaces them evenly between
//!   the first and the last along an axis; a set of one item is refused
//!   rather than padded.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Outcome, Session, Text};

use crate::items::{item_of, may_edit};

/// The **spread** an item is in.
fn spread_of(session: &Session, item: u64) -> Option<u64> {
    session
        .document()
        .walk()
        .find(|node| node.kind == "layout.spread" && node.children.iter().any(|child| child.id == item))
        .map(|node| node.id)
}

/// The **items** of a spread, in the order they are drawn.
fn items_of(session: &Session, spread: u64) -> Vec<u64> {
    let Some(node) = session.document().node(spread) else { return Vec::new() };
    node.children
        .iter()
        .filter(|child| child.kind.starts_with("layout.item."))
        .map(|child| child.id)
        .collect()
}

/// The **container** of an item: the node that holds it — a spread, or
/// a group.
///
/// The items of a group are drawn in the order they stand in the
/// group, and that is the tree's own rule: a group is a container of
/// items like a spread is.
fn container_of(session: &Session, item: u64) -> Option<u64> {
    session
        .document()
        .walk()
        .find(|node| {
            (node.kind == "layout.spread" || node.kind == "layout.item.group")
                && node.children.iter().any(|child| child.id == item)
        })
        .map(|node| node.id)
}

/// **Move** an item in the order of its spread.
fn move_item(session: &mut Session, id: &str, item: u64, place: &str) -> Result<Outcome, EngineError> {
    let node = item_of(session, id, item)?;
    may_edit(session, &node, id)?;
    // The **container** of the item: the spread it is in, or the group
    // it is in.
    let Some(container) = container_of(session, item) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the item `{item}` is in nothing"),
        });
    };
    let spread = spread_of(session, item).unwrap_or(container);
    let items = items_of(session, container);
    let Some(index) = items.iter().position(|other| *other == item) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the item `{item}` is not in `{container}`"),
        });
    };
    let last = items.len().saturating_sub(1);
    let target = match place {
        "front" => last,
        "back" => 0,
        "forward" => (index + 1).min(last),
        _ => index.saturating_sub(1),
    };
    if target == index {
        return Ok(Outcome::new(format!("the item `{item}` is already `{place}`"))
            .with_data(json!({ "item": item, "spread": spread, "to": place, "moved": false })));
    }
    // The **order** of the items, with the item moved — and the pages
    // of the spread where they are.
    let mut order = items.clone();
    let moved = order.remove(index);
    order.insert(target, moved);
    // The children are `Arc<Node>`, so the order is written by hand:
    // the items take the places the items had.
    let slots: Vec<usize> = session
        .document()
        .node(container)
        .map(|node| {
            node.children
                .iter()
                .enumerate()
                .filter(|(_, child)| child.kind.starts_with("layout.item."))
                .map(|(index, _)| index)
                .collect()
        })
        .unwrap_or_default();
    let mut new_children: Vec<(usize, std::sync::Arc<Node>)> = Vec::new();
    let mut order = order.into_iter();
    for slot in slots {
        let id = order.next().unwrap_or_default();
        let Some(child) = session.document().node(id).cloned() else { continue };
        new_children.push((slot, std::sync::Arc::new(child)));
    }
    if let Some(node) = session.document_mut()?.node_mut(container) {
        for (slot, child) in new_children {
            node.children[slot] = child;
        }
    }
    Ok(Outcome::changed(format!("the item `{item}` is `{place}`")).with_data(json!({
        "item": item,
        "spread": spread,
        "container": container,
        "to": place,
        "moved": true,
    })))
}

/// A **rectangle** of an item, read as the numbers it is.
struct Placement {
    item: u64,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// The **rectangle** of one item, after checking that the item exists and
/// may be edited and that its rectangle is a box of finite numbers.
fn placement_of(session: &Session, command: &str, item: u64, what: &str) -> Result<Placement, EngineError> {
    let node = item_of(session, command, item)?;
    may_edit(session, &node, command)?;
    let Some(rect) = node.data.get("rect").and_then(|rect| rect.as_object()) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the item `{}` has no rectangle to {what}", node.name),
        });
    };
    let number =
        |name: &str| rect.get(name).and_then(|value| value.as_f64()).filter(|value| value.is_finite());
    let (Some(x), Some(y), Some(width), Some(height)) =
        (number("x"), number("y"), number("width"), number("height"))
    else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the item `{}` has no rectangle to {what}", node.name),
        });
    };
    Ok(Placement { item, x, y, width, height })
}

/// Write the **place** of an item's rectangle, keeping its size.
fn place_at(session: &mut Session, item: u64, x: f64, y: f64) -> Result<(), EngineError> {
    if let Some(node) = session.document_mut()?.node_mut(item)
        && let Some(rect) = node.data["rect"].as_object_mut()
    {
        rect.insert("x".to_string(), Json::from(x));
        rect.insert("y".to_string(), Json::from(y));
    }
    Ok(())
}

commands! {
    /// **Read** the items of a spread, in the order they are drawn.
    layout.item.list {
        area: "layout",
        layer: "layout",
        icon: "list",
        params: {
            /// The spread.
            spread: NodeRef,
        },
        run: {
            let id = "layout.item.list".to_string();
            let spread = self.spread.0;
            let Some(node) = session.document().node(spread) else {
                return Err(EngineError::Failed { id, message: format!("there is no spread `{spread}`") });
            };
            if node.kind != "layout.spread" {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the node `{spread}` is a `{}` and not a spread", node.kind),
                });
            }
            let items = items_of(session, spread);
            Ok(Outcome::new(format!("the spread `{spread}` has {} item(s)", items.len()))
                .with_data(json!({ "spread": spread, "items": items })))

        }
    }

    /// **Bring** an item to the **front**.
    layout.item.front {
        area: "layout",
        layer: "layout",
        icon: "arrows",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
        },
        run: {
            move_item(session, "layout.item.front", self.item.0, "front")

        }
    }

    /// **Send** an item to the **back**.
    layout.item.back {
        area: "layout",
        layer: "layout",
        icon: "arrows",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
        },
        run: {
            move_item(session, "layout.item.back", self.item.0, "back")

        }
    }

    /// **Move** an item **one step** towards the front.
    layout.item.forward {
        area: "layout",
        layer: "layout",
        icon: "arrows",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
        },
        run: {
            move_item(session, "layout.item.forward", self.item.0, "forward")

        }
    }

    /// **Move** an item **one step** towards the back.
    layout.item.backward {
        area: "layout",
        layer: "layout",
        icon: "arrows",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
        },
        run: {
            move_item(session, "layout.item.backward", self.item.0, "backward")

        }
    }

    /// **Align** a set of items on one edge or one centre line of their
    /// common box.
    ///
    /// The edge is `left`, `hcenter`, `right`, `top`, `vcenter` or
    /// `bottom`, and it is `left` when it is not said. A set of fewer
    /// than two items is refused rather than padded, an edge that is not
    /// one of the six is refused by name, and a locked item refuses the
    /// whole command.
    layout.item.align {
        area: "layout",
        layer: "layout",
        icon: "align",
        mutates,
        undoable,
        params: {
            /// The items to align: at least two.
            items: Json,
            /// The edge or centre line: `left`, `hcenter`, `right`,
            /// `top`, `vcenter` or `bottom`.
            edge: Option<Text>,
        },
        run: {
            let command = "layout.item.align";
            let ids = crate::grouping::ids_of(&self.items, command)?;
            if ids.len() < 2 {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: "aligning needs at least two items, and one item is not aligned to anything"
                        .to_string(),
                });
            }
            let edge = self
                .edge
                .as_ref()
                .map(|edge| edge.0.trim().to_ascii_lowercase())
                .unwrap_or_else(|| "left".to_string());
            if !["left", "hcenter", "right", "top", "vcenter", "bottom"].contains(&edge.as_str()) {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!(
                        "`{edge}` is not an edge: it is `left`, `hcenter`, `right`, `top`, `vcenter` or `bottom`"
                    ),
                });
            }
            let mut places = Vec::with_capacity(ids.len());
            for id in &ids {
                places.push(placement_of(session, command, *id, "align")?);
            }
            let min_x = places.iter().map(|place| place.x).fold(f64::INFINITY, f64::min);
            let max_x = places.iter().map(|place| place.x + place.width).fold(f64::NEG_INFINITY, f64::max);
            let min_y = places.iter().map(|place| place.y).fold(f64::INFINITY, f64::min);
            let max_y = places.iter().map(|place| place.y + place.height).fold(f64::NEG_INFINITY, f64::max);
            let center_x = (min_x + max_x) / 2.0;
            let center_y = (min_y + max_y) / 2.0;
            let mut targets = Vec::with_capacity(places.len());
            for place in &places {
                let (x, y) = match edge.as_str() {
                    "left" => (min_x, place.y),
                    "hcenter" => (center_x - place.width / 2.0, place.y),
                    "right" => (max_x - place.width, place.y),
                    "top" => (place.x, min_y),
                    "vcenter" => (place.x, center_y - place.height / 2.0),
                    _ => (place.x, max_y - place.height),
                };
                targets.push((place.item, x, y));
            }
            for (item, x, y) in &targets {
                place_at(session, *item, *x, *y)?;
            }
            Ok(Outcome::changed(format!("aligned {} item(s) on `{edge}`", targets.len()))
                .with_data(json!({
                    "items": ids,
                    "edge": edge,
                    "box": {
                        "x": min_x,
                        "y": min_y,
                        "width": max_x - min_x,
                        "height": max_y - min_y,
                    },
                })))

        }
    }

    /// **Distribute** a set of items evenly between the first and the last
    /// along an axis.
    ///
    /// The axis is `horizontal` (the default) or `vertical`. The items are
    /// sorted by where they stand along the axis, the first and the last
    /// keep their places, and the space between them is divided into equal
    /// gaps between the items. Fewer than three items are refused rather
    /// than padded, and an axis that is not the two is refused by name.
    layout.item.distribute {
        area: "layout",
        layer: "layout",
        icon: "align",
        mutates,
        undoable,
        params: {
            /// The items to distribute: at least three.
            items: Json,
            /// The axis: `horizontal` or `vertical`.
            axis: Option<Text>,
        },
        run: {
            let command = "layout.item.distribute";
            let ids = crate::grouping::ids_of(&self.items, command)?;
            if ids.len() < 3 {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: "distributing needs at least three items, and a smaller set is not padded"
                        .to_string(),
                });
            }
            let axis = self
                .axis
                .as_ref()
                .map(|axis| axis.0.trim().to_ascii_lowercase())
                .unwrap_or_else(|| "horizontal".to_string());
            if axis != "horizontal" && axis != "vertical" {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("`{axis}` is not an axis: it is `horizontal` or `vertical`"),
                });
            }
            let horizontal = axis == "horizontal";
            let mut places = Vec::with_capacity(ids.len());
            for id in &ids {
                places.push(placement_of(session, command, *id, "distribute")?);
            }
            places.sort_by(|a, b| {
                let (left, right) = if horizontal { (a.x, b.x) } else { (a.y, b.y) };
                left.total_cmp(&right)
            });
            let low = |place: &Placement| if horizontal { place.x } else { place.y };
            let size = |place: &Placement| if horizontal { place.width } else { place.height };
            let count = places.len();
            let first = low(&places[0]);
            let last = low(&places[count - 1]) + size(&places[count - 1]);
            let total: f64 = places.iter().map(&size).sum();
            let gap = (last - first - total) / (count - 1) as f64;
            let mut position = first;
            let mut targets = Vec::with_capacity(count);
            for place in &places {
                let target = position;
                position += size(place) + gap;
                let (x, y) = if horizontal { (target, place.y) } else { (place.x, target) };
                targets.push((place.item, x, y));
            }
            for (item, x, y) in &targets {
                place_at(session, *item, *x, *y)?;
            }
            Ok(Outcome::changed(format!("distributed {count} item(s) along `{axis}`"))
                .with_data(json!({
                    "items": ids,
                    "axis": axis,
                    "gap": gap,
                    "first": first,
                    "last": last,
                })))

        }
    }
}
