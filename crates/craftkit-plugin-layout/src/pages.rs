//! The **pages** of a spread.
//!
//! The pages of a spread stand in a row, and they may be **inserted**,
//! **deleted**, **moved** and **resized**; the spread itself may be
//! **duplicated**.
//!
//! # The rules
//!
//! These are the tree's own rules.
//!
//! - A document needs **at least one page**: the last page of a
//!   document may not be deleted.
//! - The **items** that stand beyond the page that is deleted move
//!   left by the width of that page, because the pages close up.
//! - A page is **moved** to another place among the pages of its
//!   spread, and a place that is not there is refused by name.
//!
//! # What it does not do
//!
//! - **The items of a page do not go with it.** The tree's items are
//!   on a page, and the tree's page takes them with it; here the
//!   items are in the spread, and they stay.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Number, Outcome, Relation, Session, Text};

/// The **pages** of a spread, in the order they stand in.
fn pages_of(node: &Node) -> Vec<u64> {
    node.children.iter().filter(|child| child.kind == "layout.page").map(|child| child.id).collect()
}

/// The **width** of a page, as the page says it.
fn width_of(node: &Node) -> f64 {
    node.data.get("width").and_then(|width| width.as_f64()).filter(|width| width.is_finite()).unwrap_or(0.0)
}

/// The **height** of a page, as the page says it.
fn height_of(node: &Node) -> f64 {
    node.data
        .get("height")
        .and_then(|height| height.as_f64())
        .filter(|height| height.is_finite())
        .unwrap_or(0.0)
}

/// A **size** given to a page: a number above zero, or nothing said.
fn positive(value: &Option<Number>, id: &str, what: &str) -> Result<Option<f64>, EngineError> {
    match value {
        Some(size) if size.0.is_finite() && size.0 > 0.0 => Ok(Some(size.0)),
        Some(_) => {
            Err(EngineError::Failed { id: id.to_string(), message: format!("{what} is a number above zero") })
        }
        None => Ok(None),
    }
}

/// The **page** a command is about, and the spread it is in.
fn page_of(session: &Session, command: &str, page: u64) -> Result<u64, EngineError> {
    let Some(node) = session.document().node(page) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no page `{page}`"),
        });
    };
    if node.kind != "layout.page" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{page}` is a `{}` and not a page", node.kind),
        });
    }
    Ok(session
        .document()
        .walk()
        .find(|node| node.children.iter().any(|child| child.id == page))
        .map(|node| node.id)
        .unwrap_or(page))
}

/// The **place** a page stands at in its spread: the width of the
/// pages before it.
fn place_of(spread: &Node, page: u64) -> f64 {
    let mut place = 0.0;
    for child in spread.children.iter() {
        if child.id == page {
            break;
        }
        if child.kind == "layout.page" {
            place += width_of(child);
        }
    }
    place
}

commands! {
    /// **Delete** a page.
    ///
    /// The pages close up: the items that stand beyond the page that is
    /// deleted move left by its width. And a document needs at least one
    /// page.
    layout.page.delete {
        area: "layout",
        layer: "layout",
        icon: "minus",
        mutates,
        undoable,
        params: {
            /// The page.
            page: NodeRef,
        },
        run: {
            let command = "layout.page.delete";
            let page = self.page.0;
            let spread = page_of(session, command, page)?;
            // The **pages** of the document: a document needs at least one.
            let pages: usize = session.document().walk().filter(|node| node.kind == "layout.page").count();
            if pages < 2 {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: "a document needs at least one page".to_string(),
                });
            }
            let Some(spread_node) = session.document().node(spread).cloned() else {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("there is no spread `{spread}`"),
                });
            };
            // The **place** of the page and its **width**: the items that
            // stand beyond it move left by that width.
            let place = place_of(&spread_node, page);
            let width = spread_node
                .children
                .iter()
                .find(|child| child.id == page)
                .map(|child| width_of(child))
                .unwrap_or(0.0);
            let beyond = place + width;
            let mut moved = Vec::new();
            if let Some(node) = session.document_mut()?.node_mut(spread) {
                for child in node.children.iter_mut() {
                    if !child.kind.starts_with("layout.item.") {
                        continue;
                    }
                    let Some(rect) = child.data.get("rect").and_then(|rect| rect.as_object()).cloned() else {
                        continue;
                    };
                    let Some(x) = rect.get("x").and_then(|x| x.as_f64()) else { continue };
                    if x < beyond {
                        continue;
                    }
                    let mut rect = rect;
                    rect.insert("x".to_string(), Json::from(x - width));
                    let child = std::sync::Arc::make_mut(child);
                    child.data["rect"] = Json::Object(rect);
                    moved.push(child.id);
                }
            }
            // The **page** is gone.
            session.document_mut()?.remove_node(page);
            Ok(Outcome::changed(format!("the page `{page}` is gone")).with_data(json!({
                "page": page,
                "spread": spread,
                "items": moved,
            })))

        }
    }

    /// **Move** a page to another place among the pages of its spread.
    ///
    /// The place is counted in the order of the pages, and a place that is
    /// not there is refused by name.
    layout.page.move {
        area: "layout",
        layer: "layout",
        icon: "arrows",
        mutates,
        undoable,
        params: {
            /// The page.
            page: NodeRef,
            /// The place it goes: the first of the pages is 0.
            to: Number,
        },
        run: {
            let command = "layout.page.move";
            let page = self.page.0;
            let spread = page_of(session, command, page)?;
            let Some(spread_node) = session.document().node(spread).cloned() else {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("there is no spread `{spread}`"),
                });
            };
            let pages = pages_of(&spread_node);
            let to = self.to.0;
            if !to.is_finite() || to.fract() != 0.0 || to < 0.0 || to >= pages.len() as f64 {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("the place is a number from 0 to {}, and {to} is not one", pages.len()),
                });
            }
            let to = to as usize;
            let Some(index) = pages.iter().position(|held| *held == page) else {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("the page `{page}` is not in the spread `{spread}`"),
                });
            };
            // The **pages** in their new order, and the children of the
            // spread with them.
            let mut order = pages.clone();
            let moved = order.remove(index);
            order.insert(to.min(order.len()), moved);
            let mut children = spread_node.children.clone();
            let slots: Vec<usize> = children
                .iter()
                .enumerate()
                .filter(|(_, child)| child.kind == "layout.page")
                .map(|(index, _)| index)
                .collect();
            for (at, slot) in slots.iter().enumerate() {
                let Some(next) = order.get(at) else { continue };
                let Some(node) = session.document().node(*next).cloned() else { continue };
                children[*slot] = std::sync::Arc::new(node);
            }
            if let Some(node) = session.document_mut()?.node_mut(spread) {
                node.children = children;
            }
            Ok(Outcome::changed(format!("the page `{page}` is at {to}")).with_data(json!({
                "page": page,
                "spread": spread,
                "to": to,
                "pages": order,
            })))

        }
    }

    /// **Insert** a page into a spread at a place among its pages.
    ///
    /// The place is counted in the order of the pages, from zero, and a
    /// page may go after the last one: the places are zero to the count
    /// of the pages. A place outside that is refused, not clamped, and the
    /// pages after the new one move along. Without a place the page is
    /// added after the last page.
    layout.page.insert {
        area: "layout",
        layer: "layout",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The spread it goes in.
            spread: NodeRef,
            /// What to call it.
            name: Text,
            /// The place among the pages: from zero to the count of the pages.
            index: Option<Number>,
            /// How wide it is.
            width: Option<Number>,
            /// How high it is.
            height: Option<Number>,
        },
        run: {
            let command = "layout.page.insert";
            let spread = self.spread.0;
            let Some(spread_node) = session.document().node(spread).cloned() else {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("there is no spread `{spread}`"),
                });
            };
            if spread_node.kind != "layout.spread" {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("the node `{spread}` is a `{}` and not a spread", spread_node.kind),
                });
            }
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: "a page has a name".to_string(),
                });
            }
            let width = crate::size(self.width.as_ref(), 210.0, command, "a width")?;
            let height = crate::size(self.height.as_ref(), 297.0, command, "a height")?;
            let pages = pages_of(&spread_node);
            let index = match &self.index {
                Some(index) => {
                    let value = index.0;
                    if !value.is_finite() || value.fract() != 0.0 || value < 0.0 || value > pages.len() as f64 {
                        return Err(EngineError::Failed {
                            id: command.to_string(),
                            message: format!(
                                "the place is a number from 0 to {}, and {value} is not one",
                                pages.len()
                            ),
                        });
                    }
                    value as usize
                }
                None => pages.len(),
            };
            // The page goes before the page that stands at the place, or
            // after the last page when the place is the count of the pages.
            let slot = match pages.get(index) {
                Some(next) => spread_node
                    .children
                    .iter()
                    .position(|child| child.id == *next)
                    .unwrap_or(spread_node.children.len()),
                None => spread_node.children.len(),
            };
            let document = session.document_mut()?;
            let id = document.add_node_with_under(
                Some(spread),
                name.clone(),
                "layout.page",
                None,
                json!({ "width": width, "height": height }),
            );
            if index < pages.len()
                && let Some(node) = document.node_mut(spread)
                && let Some(added) = node.children.pop()
            {
                let at = slot.min(node.children.len());
                node.children.insert(at, added);
            }
            Ok(Outcome::changed(format!("added the page `{name}` at {index}")).with_data(json!({
                "id": id,
                "spread": spread,
                "name": name,
                "index": index,
                "width": width,
                "height": height,
            })))

        }
    }

    /// **Set** the size of a page.
    ///
    /// A side that is not said keeps the size it had; a width or a height
    /// of zero or less is refused, and a page that is not in the document
    /// — or a node that is not a page — is refused by name.
    layout.page.set {
        area: "layout",
        layer: "layout",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The page.
            page: NodeRef,
            /// How wide it is.
            width: Option<Number>,
            /// How high it is.
            height: Option<Number>,
        },
        run: {
            let command = "layout.page.set";
            let page = self.page.0;
            let _ = page_of(session, command, page)?;
            let Some(node) = session.document().node(page).cloned() else {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("there is no page `{page}`"),
                });
            };
            let new_width = positive(&self.width, command, "a width")?;
            let new_height = positive(&self.height, command, "a height")?;
            if new_width.is_none() && new_height.is_none() {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: "a page is set to a width or a height".to_string(),
                });
            }
            let width = new_width.unwrap_or_else(|| width_of(&node));
            let height = new_height.unwrap_or_else(|| height_of(&node));
            let Some(node) = session.document_mut()?.node_mut(page) else {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("there is no page `{page}`"),
                });
            };
            if !node.data.is_object() {
                node.data = Json::Object(Default::default());
            }
            node.data["width"] = json!(width);
            node.data["height"] = json!(height);
            Ok(Outcome::changed(format!("the page `{page}` is {width} by {height}")).with_data(json!({
                "page": page,
                "width": width,
                "height": height,
            })))

        }
    }

    /// **Duplicate** a spread: the copy holds copies of its pages and its
    /// items.
    ///
    /// Every page and item of the copy is a node of its own, so an edit of
    /// the copy leaves the original alone. The copy is put beside its
    /// original, under the same parent. A spread that is not in the
    /// document — or a node that is not a spread — is refused, and nothing
    /// is written before the checks.
    layout.spread.duplicate {
        area: "layout",
        layer: "layout",
        icon: "copy",
        mutates,
        undoable,
        params: {
            /// The spread to duplicate.
            spread: NodeRef,
            /// What to call the copy; the original's name and " (copy)"
            /// when it is not given.
            name: Option<Text>,
        },
        run: {
            let command = "layout.spread.duplicate";
            let spread = self.spread.0;
            let Some(source) = session.document().node(spread).cloned() else {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("there is no spread `{spread}`"),
                });
            };
            if source.kind != "layout.spread" {
                return Err(EngineError::Failed {
                    id: command.to_string(),
                    message: format!("the node `{spread}` is a `{}` and not a spread", source.kind),
                });
            }
            let name = match &self.name {
                Some(name) => {
                    let name = name.0.trim().to_string();
                    if name.is_empty() {
                        return Err(EngineError::Failed {
                            id: command.to_string(),
                            message: "a spread has a name".to_string(),
                        });
                    }
                    name
                }
                None => format!("{} (copy)", source.name),
            };
            let parent = session.document().parent_of(spread).flatten();
            let mut ids = Vec::new();
            subtree_ids(&source, &mut ids);
            let relations: Vec<Relation> =
                session.document().relations.iter().filter(|relation| ids.contains(&relation.from)).cloned().collect();
            let document = session.document_mut()?;
            let mut map: Vec<(u64, u64)> = Vec::new();
            let copy = copy_spread(document, parent, &source, name.clone(), &mut map);
            // A reference to a node **inside** the copy points at the copy's
            // node; a reference to a node outside it still points outside.
            for (_, new) in &map {
                let target = document.node(*new).and_then(|node| node.appearance_from);
                if let Some(target) = target
                    && let Some(new_target) = mapped(&map, target)
                    && let Some(node) = document.node_mut(*new)
                {
                    node.appearance_from = Some(new_target);
                }
            }
            // The relations of the copied nodes go with them: an edge whose
            // two ends are in the copy joins the copy's nodes, and an edge to
            // a layer or a story of the document joins the same layer or
            // story.
            for relation in relations {
                let Some(new_from) = mapped(&map, relation.from) else { continue };
                let new_to = mapped(&map, relation.to).unwrap_or(relation.to);
                document.add_relation(Relation::with_payload(
                    new_from,
                    new_to,
                    relation.kind,
                    relation.payload,
                ));
            }
            let (pages, items) = match document.node(copy) {
                Some(node) => (
                    node.children
                        .iter()
                        .filter(|child| child.kind == "layout.page")
                        .map(|child| child.id)
                        .collect::<Vec<u64>>(),
                    node.children
                        .iter()
                        .filter(|child| child.kind.starts_with("layout.item."))
                        .map(|child| child.id)
                        .collect::<Vec<u64>>(),
                ),
                None => (Vec::new(), Vec::new()),
            };
            Ok(Outcome::changed(format!("duplicated the spread `{spread}` as `{name}`")).with_data(json!({
                "spread": spread,
                "copy": copy,
                "name": name,
                "pages": pages,
                "items": items,
            })))

        }
    }
}

/// The **ids** of a node and everything under it.
fn subtree_ids(node: &Node, ids: &mut Vec<u64>) {
    ids.push(node.id);
    for child in &node.children {
        subtree_ids(child, ids);
    }
}

/// The **copy** a source id was given, if it was copied.
fn mapped(map: &[(u64, u64)], source: u64) -> Option<u64> {
    map.iter().find(|(old, _)| *old == source).map(|(_, new)| *new)
}

/// Copy a node — and everything under it — into a document under a parent,
/// with new ids, and collect the map of old ids to new ones.
fn copy_spread(
    document: &mut Document,
    parent: Option<u64>,
    source: &Node,
    name: String,
    map: &mut Vec<(u64, u64)>,
) -> u64 {
    let id =
        document.add_node_with_under(parent, name, source.kind.clone(), source.rect, source.data.clone());
    if let Some(node) = document.node_mut(id) {
        node.muted = source.muted;
        node.hidden = source.hidden;
        node.locked = source.locked;
        node.appearance = source.appearance.clone();
        node.appearance_from = source.appearance_from;
        node.unknown = source.unknown.clone();
        node.stream = source.stream.clone();
    }
    map.push((source.id, id));
    for child in &source.children {
        copy_spread(document, Some(id), child, child.name.clone(), map);
    }
    id
}
