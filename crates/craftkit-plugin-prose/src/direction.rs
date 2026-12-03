//! The **direction** of a paragraph.
//!
//! A paragraph is read from the **left to the right** or from the
//! **right to the left**, and the direction is a fact of the paragraph
//! itself.
//!
//! # The rules
//!
//! - A paragraph has a **direction**: `left_to_right` or
//!   `right_to_left`. A direction that is not one of the tree's is
//!   refused by name.
//! - A paragraph with **no direction** of its own is read from the left
//!   to the right: that is the tree's own.
//! - The **alignment** of a paragraph is the tree's own — `left`,
//!   `centre`, `right`, `justify` or `distribute` — and it is the
//!   alignment **as it is seen on the page**: a paragraph that is read
//!   from the right to the left and stands to the left stands to the
//!   **right** on the page. The alignment that is seen is **derived**,
//!   and it is never stored.
//!
//! The tree **draws nothing**: the direction is a fact, and the front
//! end that draws the page lays the text out in it.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Outcome, Session, Text};

/// The **directions** a paragraph may have: the tree's own.
pub const DIRECTIONS: [&str; 2] = ["left_to_right", "right_to_left"];

/// The **direction** of a block, if it has one.
pub fn direction_of(node: &Node) -> Option<String> {
    node.data.get("direction").and_then(|direction| direction.as_str()).map(|direction| direction.to_string())
}

/// The **direction** a name says, if it is one of the tree's.
fn direction_of_name(name: &str, id: &str) -> Result<&'static str, EngineError> {
    DIRECTIONS
        .iter()
        .find(|direction| direction.eq_ignore_ascii_case(name.trim().replace(['-', ' '], "_").as_str()))
        .copied()
        .ok_or_else(|| EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no direction `{name}`: the directions are {}", DIRECTIONS.join(", ")),
        })
}

/// The **paragraph** a command is about, and its node.
fn the_paragraph(session: &Session, block: u64, id: &str) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(block) else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("there is no node `{block}`"),
        });
    };
    if node.kind != "prose.block.paragraph" {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("the node `{block}` is a `{}` and not a paragraph", node.kind),
        });
    }
    Ok(node.clone())
}

/// The **alignment** of a paragraph as it is seen on the page.
///
/// It is the paragraph's own alignment, or the one its style gives, and
/// a paragraph that is read from the right to the left has its left and
/// its right swapped.
fn alignment_on_the_page(session: &Session, block: u64, direction: &str) -> String {
    let document = session.document();
    let own = document
        .node(block)
        .and_then(|node| node.data.get("align"))
        .and_then(|align| align.as_str())
        .map(|align| align.to_string());
    let alignment = match own {
        Some(align) => align,
        None => crate::styles::style_of_block(document, block)
            .map(|style| crate::paragraph::effective_paragraph(document, style.id))
            .and_then(|paragraph| {
                paragraph.get("alignment").and_then(|align| align.as_str()).map(|align| align.to_string())
            })
            .unwrap_or_else(|| "left".to_string()),
    };
    if direction != "right_to_left" {
        return alignment;
    }
    match alignment.as_str() {
        "left" => "right".to_string(),
        "right" => "left".to_string(),
        other => other.to_string(),
    }
}

commands! {
    /// **Set** the **direction** of a paragraph.
    ///
    /// The paragraph is read from the **left to the right** or from the
    /// **right to the left**, and the direction that is not said keeps
    /// the one the paragraph had.
    prose.block.paragraph.direction {
        area: "prose",
        layer: "prose",
        icon: "align",
        mutates,
        undoable,
        params: {
            /// The paragraph.
            block: NodeRef,
            /// The direction of the paragraph: `left_to_right` or
            /// `right_to_left`.
            direction: Text,
        },
        run: {
            let id = "prose.block.paragraph.direction".to_string();
            let block = self.block.0;
            the_paragraph(session, block, &id)?;
            let direction = direction_of_name(&self.direction.0, &id)?;
            let Some(node) = session.document_mut()?.node_mut(block) else {
                return Err(EngineError::Failed {
                    id: id.clone(),
                    message: format!("there is no node `{block}`"),
                });
            };
            node.data["direction"] = Json::String(direction.to_string());
            Ok(Outcome::changed(format!("the paragraph `{block}` is read {direction}"))
                .with_data(json!({ "block": block, "direction": direction })))

        }
    }

    /// **Read** the **direction** of a paragraph.
    ///
    /// The direction is read back as it was set, and the **alignment as
    /// it is seen on the page** is read with it: a paragraph that is
    /// read from the right to the left has its left and its right
    /// swapped, and that is derived.
    prose.block.paragraph.direction.read {
        area: "prose",
        layer: "prose",
        icon: "list",
        params: {
            /// The paragraph.
            block: NodeRef,
        },
        run: {
            let id = "prose.block.paragraph.direction.read".to_string();
            let block = self.block.0;
            let node = the_paragraph(session, block, &id)?;
            let direction = direction_of(&node).unwrap_or_else(|| "left_to_right".to_string());
            let alignment = alignment_on_the_page(session, block, &direction);
            Ok(Outcome::new(format!("the paragraph `{block}` is read {direction}")).with_data(json!({
                "block": block,
                "direction": direction,
                "alignment": alignment,
            })))

        }
    }
}
