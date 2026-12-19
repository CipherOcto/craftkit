//! The **item** of a spread.
//!
//! An item is a frame, a graphic or a group, and it has **facts** of
//! its own: how **solid** it is, whether it is **hidden**, whether it
//! is **locked**, how **big** it is, where it **stands** and what it is
//! **called**.
//!
//! - the **rectangle** holds the item's **position** and its size, and
//!   the position may be moved after the item exists; a position that is
//!   off every page of the item's spread is refused, not clamped;
//! - the **opacity** is a percentage, the way the vector battery's is,
//!   and it is kept as the fraction it is;
//! - an item may be **hidden**: it is not drawn, and that is the kit's
//!   own word for it — a muted node is not drawn;
//! - an item may be **locked**, and a locked item may not be **edited**:
//!   every command that changes it is refused, and the refusal says
//!   which item and why;
//! - the **scale** of an item is a factor on the size of its shape, and
//!   a factor that is not a number above zero is refused — and so is
//!   a size that would not be a number;
//! - an item may be **repeated**: copies of it are written along a
//!   direction, one for each step of the count, and each copy is a node of
//!   its own;
//! - an item may say what it is: its **alt text** is a fact of the item,
//!   and an item that says nothing reports none, not an empty string;
//! - a **story** is read, not stored twice: its text and the length of
//!   that text are derived from the node the same way the story's kind
//!   derives them.
//!
//! # What the port found
//!
//! - **The tree's locked objects are skipped, not refused.** Its
//!   commands filter the locked ones out of the set they work on. Here
//!   an edit of a locked item is **refused**: a command that silently
//!   does nothing to half of what it was given is a command whose
//!   answer is a lie.
//! - **The tree's opacity is a percentage and so is this one.** The
//!   tree's scale is a factor and so is this one. The numbers are the
//!   tree's numbers, and the second spelling of a number is a second
//!   thing to get wrong.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Number, Outcome, Relation, Session, Text};

/// The **item** a command is about, and whether it is an item.
pub fn item_of(session: &Session, command: &str, item: u64) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(item) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no item `{item}`"),
        });
    };
    if !node.kind.starts_with("layout.item.") {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{item}` is a `{}` and not an item", node.kind),
        });
    }
    Ok(node.clone())
}

/// Whether an item is **locked**: it may not be edited.
pub fn is_locked(item: &Node) -> bool {
    item.data.get("locked").and_then(|locked| locked.as_bool()).unwrap_or(false)
}

/// Whether an item may be **edited**.
///
/// It may not, when it is locked — and the refusal says which item and
/// why, because a refusal that says only "no" is a refusal that sends
/// the reader looking.
///
/// And it may not, when the **layer** it is on is locked: the kit's own
/// rule, that locking a layer locks everything on it.
pub fn may_edit(session: &Session, item: &Node, command: &str) -> Result<(), EngineError> {
    if is_locked(item) {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the item `{}` is locked, and a locked item may not be edited", item.name),
        });
    }
    if session.document().is_locked(item) {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!(
                "the item `{}` is on a locked layer, and a locked layer locks what is on it",
                item.name
            ),
        });
    }
    Ok(())
}

/// The **facts** of a story: its text and how long that text is, derived
/// from the node the way the story's kind derives them.
pub(crate) fn story_facts(node: &Node) -> Json {
    let text = node.data.get("text").and_then(|text| text.as_str()).unwrap_or_default();
    json!({
        "text": text,
        "characters": text.chars().count(),
        "runs": crate::typography::runs_json(node),
        "direction": crate::typography::direction_of(node),
    })
}

/// The **alt text** of an item: what it says about itself.
///
/// An item that says nothing has no alt text, and the answer is `None`,
/// not an empty string.
pub fn alt_of(item: &Node) -> Option<String> {
    item.data
        .get("alt")
        .and_then(|alt| alt.as_str())
        .map(|alt| alt.to_string())
        .filter(|alt| !alt.trim().is_empty())
}

/// The **opacity** of an item, as the fraction it is.
pub fn opacity_of(item: &Node) -> f64 {
    item.data
        .get("opacity")
        .and_then(|opacity| opacity.as_f64())
        .filter(|opacity| opacity.is_finite() && (0.0..=1.0).contains(opacity))
        .unwrap_or(1.0)
}

/// The **spread** an item is in, found by walking up from the item.
fn spread_of(session: &Session, item: u64) -> Option<Node> {
    let mut current = session.document().parent_of(item).flatten();
    while let Some(id) = current {
        let node = session.document().node(id)?;
        if node.kind == "layout.spread" {
            return Some(node.clone());
        }
        current = session.document().parent_of(id).flatten();
    }
    None
}

/// Whether a **position** lies on a page of a spread: the pages stand in
/// a row, and a position is on one when it is from its left edge to just
/// short of its right edge and from its top to just short of its bottom.
fn on_a_page(spread: &Node, x: f64, y: f64) -> bool {
    let mut place = 0.0;
    for child in spread.children.iter() {
        if child.kind != "layout.page" {
            continue;
        }
        let width = child
            .data
            .get("width")
            .and_then(|width| width.as_f64())
            .filter(|width| width.is_finite())
            .unwrap_or(0.0);
        let height = child
            .data
            .get("height")
            .and_then(|height| height.as_f64())
            .filter(|height| height.is_finite())
            .unwrap_or(0.0);
        if x >= place && x < place + width && y >= 0.0 && y < height {
            return true;
        }
        place += width;
    }
    false
}

commands! {
    /// **Set** the opacity of an item.
    ///
    /// The opacity is a **percentage**, from zero to a hundred, and a
    /// number outside it is refused.
    layout.item.opacity {
        area: "layout",
        layer: "layout",
        icon: "paint",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// The opacity, as a percentage: from zero to a hundred.
            opacity: Number,
        },
        run: {
            let id = "layout.item.opacity".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            let opacity = self.opacity.0;
            if !opacity.is_finite() || !(0.0..=100.0).contains(&opacity) {
                return Err(EngineError::Failed {
                    id,
                    message: "an opacity is a percentage from zero to a hundred".to_string(),
                });
            }
            if let Some(node) = session.document_mut()?.node_mut(item) {
                node.data["opacity"] = json!(opacity / 100.0);
            }
            Ok(Outcome::changed(format!("the item `{item}` is {opacity} per cent solid"))
                .with_data(json!({ "item": item, "opacity": opacity })))

        }
    }

    /// **Hide** an item.
    ///
    /// A hidden item is not drawn.
    layout.item.hide {
        area: "layout",
        layer: "layout",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
        },
        run: {
            let id = "layout.item.hide".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            let name = node.name.clone();
            if let Some(node) = session.document_mut()?.node_mut(item) {
                node.muted = true;
            }
            Ok(Outcome::changed(format!("the item `{name}` is hidden")).with_data(json!({ "item": item })))

        }
    }

    /// **Show** an item.
    layout.item.show {
        area: "layout",
        layer: "layout",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
        },
        run: {
            let id = "layout.item.show".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            let name = node.name.clone();
            if let Some(node) = session.document_mut()?.node_mut(item) {
                node.muted = false;
            }
            Ok(Outcome::changed(format!("the item `{name}` is shown")).with_data(json!({ "item": item })))

        }
    }

    /// **Lock** an item.
    ///
    /// A locked item may not be edited, and every command that changes it
    /// is refused until it is unlocked.
    layout.item.lock {
        area: "layout",
        layer: "layout",
        icon: "lock",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
        },
        run: {
            let id = "layout.item.lock".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            let name = node.name.clone();
            if let Some(node) = session.document_mut()?.node_mut(item) {
                node.data["locked"] = json!(true);
            }
            Ok(Outcome::changed(format!("the item `{name}` is locked")).with_data(json!({ "item": item })))

        }
    }

    /// **Unlock** an item.
    layout.item.unlock {
        area: "layout",
        layer: "layout",
        icon: "lock",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
        },
        run: {
            let id = "layout.item.unlock".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            let name = node.name.clone();
            if let Some(node) = session.document_mut()?.node_mut(item) {
                node.data["locked"] = json!(false);
            }
            Ok(Outcome::changed(format!("the item `{name}` is unlocked")).with_data(json!({ "item": item })))

        }
    }

    /// **Scale** an item.
    ///
    /// The factor is on the **size** of the shape, and the place of the
    /// item does not move. A factor that is not a number above zero is
    /// refused, and so is a size that would not be a number.
    layout.item.scale {
        area: "layout",
        layer: "layout",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// The factor: twice is twice as big.
            factor: Number,
        },
        run: {
            let id = "layout.item.scale".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            let factor = self.factor.0;
            if !factor.is_finite() || factor <= 0.0 {
                return Err(EngineError::Failed {
                    id,
                    message: format!("{factor} is not a factor: a factor is a number above zero"),
                });
            }
            let Some(rect) = node.data.get("rect").and_then(|rect| rect.as_object()) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the item `{}` has no shape to scale", node.name),
                });
            };
            let number = |name: &str| rect.get(name).and_then(|value| value.as_f64());
            let (Some(width), Some(height)) = (number("width"), number("height")) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the item `{}` has no shape to scale", node.name),
                });
            };
            let new_width = width * factor;
            let new_height = height * factor;
            if !new_width.is_finite() || !new_height.is_finite() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the shape of the item `{}` would not be a number", node.name),
                });
            }
            let mut new_rect = rect.clone();
            new_rect.insert("width".to_string(), Json::from(new_width));
            new_rect.insert("height".to_string(), Json::from(new_height));
            if let Some(node) = session.document_mut()?.node_mut(item) {
                node.data["rect"] = Json::Object(new_rect);
            }
            Ok(Outcome::changed(format!("the item `{item}` is scaled by {factor}"))
                .with_data(json!({ "item": item, "factor": factor, "width": new_width, "height": new_height })))

        }
    }

    /// **Move** an item: the position of its rectangle.
    ///
    /// The position is in the spread's own coordinates, the way the
    /// rectangle's x and y are; the size of the shape does not change.
    /// A position that is off every page of the item's spread is
    /// refused, not clamped.
    layout.item.move {
        area: "layout",
        layer: "layout",
        icon: "arrows",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// Where it goes, across the spread.
            x: Number,
            /// Where it goes, down the page.
            y: Number,
        },
        run: {
            let id = "layout.item.move".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            let x = self.x.0;
            let y = self.y.0;
            if !x.is_finite() || !y.is_finite() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("({x}, {y}) is not a position: a position is a number"),
                });
            }
            let Some(rect) = node.data.get("rect").and_then(|rect| rect.as_object()) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the item `{}` has no rectangle to move", node.name),
                });
            };
            let number = |name: &str| {
                rect.get(name).and_then(|value| value.as_f64()).filter(|value| value.is_finite())
            };
            if number("x").is_none() || number("y").is_none() {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the item `{}` has no rectangle to move", node.name),
                });
            }
            let Some(spread) = spread_of(session, item) else {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the item `{}` is not in a spread", node.name),
                });
            };
            if !on_a_page(&spread, x, y) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "the position ({x}, {y}) is off the page: the spread `{}` has no page there",
                        spread.name
                    ),
                });
            }
            let old_x = number("x").unwrap_or(0.0);
            let old_y = number("y").unwrap_or(0.0);
            let dx = x - old_x;
            let dy = y - old_y;
            // The **anchored items** move with the item they are anchored to.
            let anchored: Vec<(u64, f64, f64)> = {
                let document = session.document();
                let mut anchored: Vec<(u64, f64, f64)> = Vec::new();
                for relation in &document.relations {
                    if relation.kind != crate::flex::ANCHORED_TO || relation.to != item {
                        continue;
                    }
                    let Some(other) = document.node(relation.from) else { continue };
                    may_edit(session, other, &id)?;
                    let Some(other_rect) = other.data.get("rect").and_then(|rect| rect.as_object()) else {
                        continue;
                    };
                    let ox = other_rect.get("x").and_then(Json::as_f64).unwrap_or(0.0);
                    let oy = other_rect.get("y").and_then(Json::as_f64).unwrap_or(0.0);
                    if !on_a_page(&spread, ox + dx, oy + dy) {
                        return Err(EngineError::Failed {
                            id,
                            message: format!(
                                "the anchored item `{}` would be off the page at ({}, {})",
                                other.name,
                                ox + dx,
                                oy + dy
                            ),
                        });
                    }
                    anchored.push((other.id, ox, oy));
                }
                anchored
            };
            let mut new_rect = rect.clone();
            new_rect.insert("x".to_string(), Json::from(x));
            new_rect.insert("y".to_string(), Json::from(y));
            let document = session.document_mut()?;
            if let Some(node) = document.node_mut(item) {
                node.data["rect"] = Json::Object(new_rect);
            }
            for (other_id, ox, oy) in anchored {
                if let Some(other) = document.node_mut(other_id) {
                    let mut other_rect =
                        other.data.get("rect").and_then(|rect| rect.as_object()).cloned().unwrap_or_default();
                    other_rect.insert("x".to_string(), Json::from(ox + dx));
                    other_rect.insert("y".to_string(), Json::from(oy + dy));
                    other.data["rect"] = Json::Object(other_rect);
                }
            }
            Ok(Outcome::changed(format!("the item `{item}` is at ({x}, {y})"))
                .with_data(json!({ "item": item, "x": x, "y": y })))

        }
    }

    /// **Rename** an item.
    ///
    /// The name is the item's own; a name that is nothing is refused.
    layout.item.rename {
        area: "layout",
        layer: "layout",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// What to call it.
            name: Text,
        },
        run: {
            let id = "layout.item.rename".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed { id, message: "an item has a name".to_string() });
            }
            if let Some(node) = session.document_mut()?.node_mut(item) {
                node.name = name.clone();
            }
            Ok(Outcome::changed(format!("the item `{item}` is called `{name}`"))
                .with_data(json!({ "item": item, "name": name })))

        }
    }

    /// **Repeat** an item: copies of it along a direction.
    ///
    /// The copies stand one step apart: copy 1 at `dx` and `dy` from the
    /// item, copy 2 at twice the step, and so on, for the count that was
    /// asked for. Each copy is a node of its own, with the edges of what
    /// it was copied from where their ends were copied and the edges that
    /// point outside kept. A count that is not a whole number above zero,
    /// a step over the cap of a thousand copies, and a direction that is
    /// not a step are refused, and nothing is written before every check.
    layout.item.repeat {
        area: "layout",
        layer: "layout",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// How many copies: a whole number above zero.
            count: Number,
            /// How far across a copy stands from the one before it.
            dx: Option<Number>,
            /// How far down a copy stands from the one before it.
            dy: Option<Number>,
        },
        run: {
            let command = "layout.item.repeat";
            let item = self.item.0;
            let node = item_of(session, command, item)?;
            may_edit(session, &node, command)?;
            let count = self.count.0;
            if !count.is_finite() || count.fract() != 0.0 || count <= 0.0 {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("{count} is not a repeat count: a count is a whole number above zero"),
                });
            }
            if count > crate::grouping::MAX_ITEMS as f64 {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("the most copies one command may make is {}", crate::grouping::MAX_ITEMS),
                });
            }
            let count = count as usize;
            if self.dx.is_none() && self.dy.is_none() {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: "a repeat needs a direction: dx or dy".to_string(),
                });
            }
            let dx = self.dx.as_ref().map(|dx| dx.0).unwrap_or(0.0);
            let dy = self.dy.as_ref().map(|dy| dy.0).unwrap_or(0.0);
            if !dx.is_finite() || !dy.is_finite() {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: "a direction is a number".to_string(),
                });
            }
            if dx == 0.0 && dy == 0.0 {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: "a repeat needs a direction: dx or dy is not zero".to_string(),
                });
            }
            let Some(rect) = node.data.get("rect").and_then(|rect| rect.as_object()) else {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("the item `{}` has no rectangle to repeat", node.name),
                });
            };
            let number = |name: &str| {
                rect.get(name).and_then(|value| value.as_f64()).filter(|value| value.is_finite())
            };
            let (Some(x), Some(y)) = (number("x"), number("y")) else {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("the item `{}` has no rectangle to repeat", node.name),
                });
            };
            let Some(parent) = session.document().parent_of(item).flatten() else {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("the item `{}` is in nothing", node.name),
                });
            };
            let mut targets = Vec::with_capacity(count);
            for step in 1..=count {
                let new_x = x + dx * step as f64;
                let new_y = y + dy * step as f64;
                if !new_x.is_finite() || !new_y.is_finite() {
                    return Err(EngineError::Failed {
                        id: command.to_string(),
                        message: format!("the copy at step {step} would not be a number"),
                    });
                }
                targets.push((step, new_x, new_y));
            }
            let mut ids = Vec::new();
            crate::subtree_ids(&node, &mut ids);
            let relations: Vec<Relation> = session
                .document()
                .relations
                .iter()
                .filter(|relation| ids.contains(&relation.from))
                .cloned()
                .collect();
            let mut copies = Vec::with_capacity(count);
            for (step, new_x, new_y) in targets {
                let name = format!("{} {step}", node.name);
                let mut map: Vec<(u64, u64)> = Vec::new();
                let document_now = session.document_mut()?;
                let copy = crate::copy_tree(document_now, Some(parent), &node, name, &mut map);
                if let Some(copy_node) = document_now.node_mut(copy)
                    && let Some(rect) = copy_node.data["rect"].as_object_mut()
                {
                    rect.insert("x".to_string(), Json::from(new_x));
                    rect.insert("y".to_string(), Json::from(new_y));
                }
                for relation in &relations {
                    let Some(new_from) = crate::mapped_id(&map, relation.from) else { continue };
                    let new_to = crate::mapped_id(&map, relation.to).unwrap_or(relation.to);
                    document_now.add_relation(Relation::with_payload(
                        new_from,
                        new_to,
                        relation.kind.clone(),
                        relation.payload.clone(),
                    ));
                }
                copies.push(copy);
            }
            Ok(Outcome::changed(format!("made {count} copy(ies) of the item `{item}`")).with_data(json!({
                "item": item,
                "copies": copies,
                "count": count,
                "dx": dx,
                "dy": dy,
            })))

        }
    }

    /// **Say** what an item is: its alt text.
    ///
    /// The text is trimmed; an empty text takes the alt text away, so an
    /// item that says nothing has none rather than an empty string.
    layout.item.alt {
        area: "layout",
        layer: "layout",
        icon: "pencil",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// What the item says it is. An empty text takes the alt text
            /// away.
            alt: Text,
        },
        run: {
            let command = "layout.item.alt";
            let item = self.item.0;
            let node = item_of(session, command, item)?;
            may_edit(session, &node, command)?;
            let alt = self.alt.0.trim().to_string();
            if let Some(node) = session.document_mut()?.node_mut(item) {
                if alt.is_empty() {
                    if let Some(map) = node.data.as_object_mut() {
                        map.remove("alt");
                    }
                } else {
                    node.data["alt"] = json!(alt);
                }
            }
            let answer = if alt.is_empty() { Json::Null } else { json!(alt) };
            Ok(Outcome::changed(if alt.is_empty() {
                format!("the item `{item}` says nothing")
            } else {
                format!("the item `{item}` says `{alt}`")
            })
            .with_data(json!({ "item": item, "alt": answer })))

        }
    }

    /// **Read** a story: its text and how long it is.
    ///
    /// The text and the length are derived from the story node, the same
    /// way the story's kind derives them; the command writes nothing, and
    /// the same story read twice gives the same answer.
    layout.story.get {
        area: "layout",
        layer: "layout",
        icon: "list",
        params: {
            /// The story.
            story: NodeRef,
        },
        run: {
            let command = "layout.story.get";
            let story = self.story.0;
            let Some(node) = session.document().node(story) else {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("there is no story `{story}`"),
                });
            };
            if node.kind != "layout.story" {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("the node `{story}` is a `{}` and not a story", node.kind),
                });
            }
            let facts = story_facts(node);
            Ok(Outcome::new(format!(
                "the story `{story}` holds {} character(s)",
                facts["characters"].as_u64().unwrap_or(0)
            ))
            .with_data(json!({
                "story": story,
                "name": node.name,
                "text": facts["text"].clone(),
                "characters": facts["characters"].clone(),
            })))

        }
    }
}
