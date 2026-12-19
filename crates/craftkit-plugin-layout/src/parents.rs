//! The **parent** of a page.
//!
//! A page may have a **parent**: the page it takes what it has not got
//! of its own from. That is the tree's **master page** — a page that
//! carries the margins and the columns, and that the pages of a
//! document follow.
//!
//! So the margins of a page are **derived**:
//!
//! - a page that has margins of its own keeps them;
//! - a page that has none takes the margins of the nearest parent
//!   that has some;
//! - and the same is true of the **columns**.
//!
//! And the rules:
//!
//! - the parent must be a **page**, and the page may not be its own
//!   parent;
//! - the parent may not be a **descendant** of the page: a page that
//!   is its own ancestor is a loop, and a loop has no end;
//! - the chain of parents is walked until it ends, and a chain that
//!   loops is stopped — a document that says something impossible
//!   must not hang the engine.
//!
//! A **spread** may also have a **parent spread**: the spread whose
//! pages it takes the facts it has not got of its own from. A page of a
//! spread that follows a parent spread reads its inherited facts — its
//! margins and its columns — from the page at the same **place** in the
//! parent spread, walking the parent spreads until one says, and a page
//! that has a margin or a column of its own has **overridden** the
//! parent's. An override on a page whose parent spread has no page at
//! its place is refused: there is then nothing to override.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::json;
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Number, Outcome, Session};

use crate::columns::Columns;
use crate::margins::Margin;

/// The **parent** of a page, if it has one.
pub fn parent_of(page: &Node) -> Option<u64> {
    page.data.get("parent").and_then(|parent| parent.as_u64())
}

/// The **chain** of parents of a page: its parent, its parent's
/// parent, and so on.
///
/// The chain stops at a page that has no parent, and at a page that
/// has been in the chain already — a loop has no end, and a walk that
/// never ends is a walk that never finishes.
pub fn parents_of(document: &Document, page: u64) -> Vec<u64> {
    let mut chain: Vec<u64> = Vec::new();
    let mut at = page;
    while let Some(node) = document.node(at) {
        let Some(parent) = parent_of(node) else { break };
        if chain.contains(&parent) {
            break;
        }
        chain.push(parent);
        at = parent;
    }
    chain
}

/// The **parent** spread of a spread, if it has one.
pub fn parent_spread_of(spread: &Node) -> Option<u64> {
    spread.data.get("parent").and_then(|parent| parent.as_u64())
}

/// The **chain** of parent spreads of a spread: its parent spread, its
/// parent's parent, and so on.
///
/// The chain stops at a spread that has no parent, and at a spread that
/// has been in the chain already — a loop has no end, and a walk that
/// never ends is a walk that never finishes.
pub fn parent_spreads_of(document: &Document, spread: u64) -> Vec<u64> {
    let mut chain: Vec<u64> = Vec::new();
    let mut at = spread;
    while let Some(node) = document.node(at) {
        let Some(parent) = parent_spread_of(node) else { break };
        if chain.contains(&parent) {
            break;
        }
        chain.push(parent);
        at = parent;
    }
    chain
}

/// The **spread** a page is in, and the **place** it sits at among that
/// spread's pages.
fn place_of_page(document: &Document, page: u64) -> Option<(u64, usize)> {
    for spread in document.walk().filter(|node| node.kind == "layout.spread") {
        let found = spread
            .children
            .iter()
            .filter(|child| child.kind == "layout.page")
            .position(|child| child.id == page);
        if let Some(place) = found {
            return Some((spread.id, place));
        }
    }
    None
}

/// The **parent pages** a page reads its inherited facts from, nearest
/// parent spread first: the page at the same place in each parent spread
/// that has one.
pub fn parent_pages_of(document: &Document, page: u64) -> Vec<u64> {
    let Some((spread, place)) = place_of_page(document, page) else { return Vec::new() };
    let mut out = Vec::new();
    for parent in parent_spreads_of(document, spread) {
        let Some(node) = document.node(parent) else { continue };
        if let Some(at) = node.children.iter().filter(|child| child.kind == "layout.page").nth(place) {
            out.push(at.id);
        }
    }
    out
}

/// The **margins** of a page: its own if it has them, the margins of the
/// nearest parent page that has some, and of the page at the same place
/// in a parent spread otherwise.
pub fn margins_of(document: &Document, page: u64) -> Margin {
    let Some(node) = document.node(page) else { return Margin::none() };
    if node.data.get("margin").is_some() {
        return crate::margins::margin_of(node);
    }
    for parent in parents_of(document, page) {
        let Some(node) = document.node(parent) else { continue };
        if node.data.get("margin").is_some() {
            return crate::margins::margin_of(node);
        }
    }
    for parent in parent_pages_of(document, page) {
        let Some(node) = document.node(parent) else { continue };
        if node.data.get("margin").is_some() {
            return crate::margins::margin_of(node);
        }
    }
    Margin::none()
}

/// The **columns** of a page: its own if it has them, the columns of the
/// nearest parent page that has some, and of the page at the same place
/// in a parent spread otherwise.
pub fn columns_of(document: &Document, page: u64) -> Columns {
    let Some(node) = document.node(page) else { return Columns::one() };
    if node.data.get("columns").is_some() {
        return crate::columns::columns_of(node);
    }
    for parent in parents_of(document, page) {
        let Some(node) = document.node(parent) else { continue };
        if node.data.get("columns").is_some() {
            return crate::columns::columns_of(node);
        }
    }
    for parent in parent_pages_of(document, page) {
        let Some(node) = document.node(parent) else { continue };
        if node.data.get("columns").is_some() {
            return crate::columns::columns_of(node);
        }
    }
    Columns::one()
}

/// The **margin box** of a page: the box inside the margins it has,
/// whether they are its own or its parent's.
pub fn margin_box_of(document: &Document, page: u64) -> Option<(f64, f64, f64, f64)> {
    let node = document.node(page)?;
    let width = node.data.get("width")?.as_f64()?;
    let height = node.data.get("height")?.as_f64()?;
    margins_of(document, page).box_of(width, height)
}

/// The **column boxes** of a page: the boxes of the margin box,
/// divided into columns.
pub fn column_boxes_of(document: &Document, page: u64) -> Option<Vec<(f64, f64, f64, f64)>> {
    let margin_box = margin_box_of(document, page)?;
    columns_of(document, page).boxes_of(margin_box)
}

/// The **page** a node is, if it is one.
fn page_of(session: &Session, id: u64, command: &str) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(id).cloned() else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no node `{id}`"),
        });
    };
    if node.kind != "layout.page" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{id}` is a `{}` and not a page", node.kind),
        });
    }
    Ok(node)
}

commands! {
    /// **Give** a page a parent: the page it takes what it has not got of
    /// its own from.
    layout.page.parent {
        area: "layout",
        layer: "layout",
        icon: "page",
        mutates,
        undoable,
        params: {
            /// The page.
            page: NodeRef,
            /// The page it follows.
            parent: NodeRef,
        },
        run: {
            let id = "layout.page.parent".to_string();
            let page = self.page.0;
            let parent = self.parent.0;
            page_of(session, page, &id)?;
            let parent_node = page_of(session, parent, &id)?;
            if page == parent {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the page `{page}` may not be its own parent"),
                });
            }
            // The parent may not be a **descendant** of the page: a page
            // that is its own ancestor is a loop.
            if crate::parents::parents_of(session.document(), parent).contains(&page) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the page `{parent}` follows the page `{page}`, and that is a loop"),
                });
            }
            let name = parent_node.name.clone();
            if let Some(node) = session.document_mut()?.node_mut(page) {
                node.data["parent"] = json!(parent);
            }
            Ok(Outcome::changed(format!("the page `{page}` follows the page `{name}`"))
                .with_data(json!({ "page": page, "parent": parent })))

        }
    }

    /// Take the **parent** of a page away.
    layout.page.parent.clear {
        area: "layout",
        layer: "layout",
        icon: "page",
        mutates,
        undoable,
        params: {
            /// The page.
            page: NodeRef,
        },
        run: {
            let id = "layout.page.parent.clear".to_string();
            let page = self.page.0;
            let node = page_of(session, page, &id)?;
            if crate::parents::parent_of(&node).is_none() {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the page `{page}` follows no page"),
                });
            }
            if let Some(node) = session.document_mut()?.node_mut(page) {
                node.data["parent"] = json!(null);
            }
            Ok(Outcome::changed(format!("the page `{page}` follows no page now"))
                .with_data(json!({ "page": page })))

        }
    }

    /// **Give** a spread a parent spread: the spread whose pages it takes
    /// the facts it has not got of its own from.
    ///
    /// A page of a spread that follows a parent spread reads its
    /// inherited facts — its margins and its columns — from the page at
    /// the same place in the parent spread, and from the parent's own
    /// parent spread when that page says nothing. Giving no parent takes
    /// the parent away.
    layout.parent.set {
        area: "layout",
        layer: "layout",
        icon: "page",
        mutates,
        undoable,
        params: {
            /// The spread.
            spread: NodeRef,
            /// The spread it follows; give none to take the parent away.
            parent: Option<NodeRef>,
        },
        run: {
            let id = "layout.parent.set".to_string();
            let spread = self.spread.0;
            let Some(node) = session.document().node(spread).cloned() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{spread}`"),
                });
            };
            if node.kind != "layout.spread" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{spread}` is a `{}` and not a spread", node.kind),
                });
            }
            let Some(given) = &self.parent else {
                if crate::parents::parent_spread_of(&node).is_none() {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the spread `{spread}` follows no spread"),
                    });
                }
                if let Some(node) = session.document_mut()?.node_mut(spread) {
                    node.data["parent"] = json!(null);
                }
                return Ok(Outcome::changed(format!("the spread `{spread}` follows no spread now"))
                    .with_data(json!({ "spread": spread, "parent": json!(null) })));
            };
            let parent = given.0;
            let Some(parent_node) = session.document().node(parent).cloned() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{parent}`"),
                });
            };
            if parent_node.kind != "layout.spread" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{parent}` is a `{}` and not a spread", parent_node.kind),
                });
            }
            if parent == spread {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the spread `{spread}` may not be its own parent"),
                });
            }
            if crate::parents::parent_spreads_of(session.document(), parent).contains(&spread) {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the spread `{parent}` follows the spread `{spread}`, and that is a loop"),
                });
            }
            let name = parent_node.name.clone();
            if let Some(node) = session.document_mut()?.node_mut(spread) {
                node.data["parent"] = json!(parent);
            }
            Ok(Outcome::changed(format!("the spread `{spread}` follows the spread `{name}`"))
                .with_data(json!({ "spread": spread, "parent": parent })))

        }
    }

    /// **Override** the inherited facts of a page: the margins and the
    /// columns it reads from its parent spread.
    ///
    /// An override is the page's own fact. It is refused when the page's
    /// spread follows no parent spread, and when the parent spread has no
    /// page at the page's place — there is then nothing to override.
    layout.parent.override.set {
        area: "layout",
        layer: "layout",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The page.
            page: NodeRef,
            /// The room at the top of the page.
            top: Option<Number>,
            /// The room at the bottom of the page.
            bottom: Option<Number>,
            /// The room at the left of the page.
            left: Option<Number>,
            /// The room at the right of the page.
            right: Option<Number>,
            /// How many columns there are.
            columns: Option<Number>,
            /// The room between the columns.
            gutter: Option<Number>,
        },
        run: {
            let id = "layout.parent.override.set".to_string();
            let page = self.page.0;
            let Some(node) = session.document().node(page).cloned() else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no page `{page}`"),
                });
            };
            if node.kind != "layout.page" {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the node `{page}` is a `{}` and not a page", node.kind),
                });
            }
            let margin_side = self.top.is_some()
                || self.bottom.is_some()
                || self.left.is_some()
                || self.right.is_some();
            let column_part = self.columns.is_some() || self.gutter.is_some();
            if !margin_side && !column_part {
                return Err(EngineError::Failed {
                    id,
                    message: "the command says nothing to change".to_string(),
                });
            }
            let Some((spread, place)) = crate::parents::place_of_page(session.document(), page) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the page `{page}` is in no spread"),
                });
            };
            let Some(parent_spread) =
                session.document().node(spread).and_then(crate::parents::parent_spread_of)
            else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("the page `{page}` follows no parent spread: its spread has no parent"),
                });
            };
            let has_at = session.document().node(parent_spread).is_some_and(|parent| {
                parent.children.iter().filter(|child| child.kind == "layout.page").count() > place
            });
            if !has_at {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!(
                        "the parent spread `{parent_spread}` has no page at the place of the page `{page}`"
                    ),
                });
            }
            let mut margin = crate::parents::margins_of(session.document(), page);
            if margin_side {
                for (side, given) in
                    [("top", &self.top), ("bottom", &self.bottom), ("left", &self.left), ("right", &self.right)]
                {
                    let Some(given) = given else { continue };
                    let value = given.0;
                    if !value.is_finite() || value < 0.0 {
                        return Err(EngineError::Failed {
                            id: id.clone(),
                            message: format!(
                                "{value} is not the room of a margin: the room is a number and not a negative one"
                            ),
                        });
                    }
                    match side {
                        "top" => margin.top = value,
                        "bottom" => margin.bottom = value,
                        "left" => margin.left = value,
                        _ => margin.right = value,
                    }
                }
                let width = node.data.get("width").and_then(|width| width.as_f64()).unwrap_or(0.0);
                let height = node.data.get("height").and_then(|height| height.as_f64()).unwrap_or(0.0);
                if margin.box_of(width, height).is_none() {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!("the margins leave no room for the page: the page is {width} by {height}"),
                    });
                }
            }
            let mut columns = crate::parents::columns_of(session.document(), page);
            if column_part {
                if let Some(given) = &self.columns {
                    columns.count = crate::columns::checked_count(given.0, &id)?;
                }
                if let Some(given) = &self.gutter {
                    columns.gutter = crate::columns::checked_gutter(given.0, &id)?;
                }
                let width = node.data.get("width").and_then(|width| width.as_f64()).unwrap_or(0.0);
                let height = node.data.get("height").and_then(|height| height.as_f64()).unwrap_or(0.0);
                let fits = margin.box_of(width, height).is_some_and(|box_of| columns.boxes_of(box_of).is_some());
                if !fits {
                    return Err(EngineError::Failed {
                        id: id.clone(),
                        message: format!(
                            "the columns do not fit in the margin box with a gutter of {}",
                            columns.gutter
                        ),
                    });
                }
            }
            let mut answer = json!({ "page": page });
            if let Some(node) = session.document_mut()?.node_mut(page) {
                if margin_side {
                    node.data["margin"] = margin.to_json();
                    answer["margin"] = margin.to_json();
                }
                if column_part {
                    node.data["columns"] = columns.to_json();
                    answer["columns"] = columns.to_json();
                }
            }
            Ok(Outcome::changed(format!("the page `{page}` overrides its parent's facts")).with_data(answer))

        }
    }
}
