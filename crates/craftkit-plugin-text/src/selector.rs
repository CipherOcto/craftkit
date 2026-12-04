//! The **range selector**: a named range of a paragraph's text.
//!
//! A paragraph's text is its **words with a space between them**, and a
//! range of that text is counted in its **characters** — the same
//! characters the caret counts. A range selector is a **name** for such
//! a range: it is a node under the paragraph, and the document keeps
//! it, so that another thing may say "that range" and mean it.
//!
//! The session's **selection** is the range that is picked out right
//! now, and it is the session's own state and not a part of the
//! document. A range selector is not that: it is a fact of the
//! document, and it stays where it is.
//!
//! # What the port found
//!
//! - **The upstream's range selector lives inside a text animator**, and
//!   it is addressed by its **position** in the animator's own list of
//!   selectors: the second selector is the second one, and a selector
//!   that is moved is a different selector. Here a range selector is a
//!   **named node**, and a name is what addresses it.
//! - **The upstream's range is in percent**, and it may count
//!   characters, words or lines. Here the range is in **characters**,
//!   and there is one unit.
//! - **The upstream clamps the range** when it reads it: a start past
//!   the end of the text is the end of the text. Here a range that is
//!   not there is **refused**.
//!
//! # What it does not do
//!
//! - **There is no wiggly selector and no expression selector**: the
//!   tree's expression language is the battery's own arithmetic, and a
//!   wiggly selector is a noise the tree does not have.
//! - **The range is not animated**: an animated range is a property
//!   with keyframes on it, and the tree's keyframes are on a layer's
//!   properties.

use craftkit_derive::{Command, NodeKind};

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Number, Outcome, Session, Text};

use crate::{length_of, paragraph_of, words_of};

/// A **range selector**: a named range of a paragraph's text.
///
/// It is a node under the paragraph: the range is in the text, and the
/// text is in the paragraph. Its **place** is derived — the paragraph
/// is broken into lines every time somebody asks, and the range is
/// wherever its characters landed when it was broken.
#[derive(NodeKind)]
#[node_kind(kind = "text.selector", label = "Range Selector", layer = "text", evaluates, place)]
pub struct SelectorKind;

impl SelectorKind {
    /// A range selector is not drawn: the paragraph draws the text, and
    /// the range is a fact about it.
    fn paint(_node: &Node, _document: &Document, _canvas: &mut dyn craftkit_sdk::Canvas) {}

    /// A range selector is not hit: it is not a thing on the page.
    fn hit(_node: &Node, _document: &Document, _point: craftkit_sdk::Point) -> bool {
        false
    }

    /// Where the range **is**: the characters it names, where the
    /// paragraph put them.
    ///
    /// A range that crosses a line is more than one piece, and the
    /// place is the box that holds them all: a place is one box, and a
    /// range that is in two places has no one place.
    fn place(node: &Node, document: &Document) -> Option<craftkit_sdk::Rect> {
        let paragraph = paragraph_of(document, node)?;
        let drawn = crate::draw::draw(paragraph, document)?;
        let from = from_of(node)?;
        let to = to_of(node)?;
        union_of(&crate::draw::part(&drawn, from, to))
    }

    /// What a range selector **means**: the range, and how many
    /// characters it holds.
    fn evaluate(node: &Node, _document: &Document) -> Option<Json> {
        let from = from_of(node)?;
        let to = to_of(node)?;
        Some(json!({ "from": from, "to": to, "characters": to.saturating_sub(from) }))
    }
}

/// The character a range begins at, if the range says one.
fn from_of(node: &Node) -> Option<usize> {
    node.data.get("from")?.as_u64().map(|from| from as usize)
}

/// The character a range ends at, if the range says one.
fn to_of(node: &Node) -> Option<usize> {
    node.data.get("to")?.as_u64().map(|to| to as usize)
}

/// The box that holds them all.
fn union_of(rects: &[craftkit_sdk::Rect]) -> Option<craftkit_sdk::Rect> {
    let first = rects.first()?;
    let mut left = first.x;
    let mut top = first.y;
    let mut right = first.x + first.w;
    let mut bottom = first.y + first.h;
    for rect in &rects[1..] {
        left = left.min(rect.x);
        top = top.min(rect.y);
        right = right.max(rect.x + rect.w);
        bottom = bottom.max(rect.y + rect.h);
    }
    Some(craftkit_sdk::Rect::new(left, top, right - left, bottom - top))
}

/// The **range selectors** of a paragraph, by name.
fn selectors_of(node: &Node) -> Vec<(u64, String)> {
    node.children
        .iter()
        .filter(|child| child.kind == "text.selector")
        .map(|child| (child.id, child.name.clone()))
        .collect()
}

/// The **range selector** of a paragraph with that name, if it has one.
fn selector_of(node: &Node, name: &str) -> Option<u64> {
    node.children
        .iter()
        .find(|child| child.kind == "text.selector" && child.name == name)
        .map(|child| child.id)
}

/// A character index, if the number is one.
fn character(value: f64) -> Option<usize> {
    if !value.is_finite() || value < 0.0 || value.fract() != 0.0 {
        return None;
    }
    Some(value as usize)
}

#[derive(Command)]
#[command(id = "text.range.selector", area = "text", layer = "text", icon = "select", mutates, undoable)]
pub struct SetRangeSelector {
    /// The paragraph the range is in.
    pub paragraph: NodeRef,
    /// What to call the range.
    pub name: Text,
    /// The character the range begins at.
    pub from: Number,
    /// The character the range ends at.
    pub to: Number,
}

impl SetRangeSelector {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.paragraph.0;
        let Some(node) = session.document().node(id) else {
            return Err(EngineError::Failed {
                id: "text.range.selector".to_string(),
                message: format!("there is no node `{id}`"),
            });
        };
        if node.kind != "text.paragraph" {
            return Err(EngineError::Failed {
                id: "text.range.selector".to_string(),
                message: format!("the node `{id}` is a `{}` and not a paragraph", node.kind),
            });
        }
        let name = self.name.0.clone();
        if name.trim().is_empty() {
            return Err(EngineError::Failed {
                id: "text.range.selector".to_string(),
                message: "a range selector has a name".to_string(),
            });
        }
        let Some(from) = character(self.from.0) else {
            return Err(EngineError::Failed {
                id: "text.range.selector".to_string(),
                message: "a character is a whole number of characters".to_string(),
            });
        };
        let Some(to) = character(self.to.0) else {
            return Err(EngineError::Failed {
                id: "text.range.selector".to_string(),
                message: "a character is a whole number of characters".to_string(),
            });
        };
        if from > to {
            return Err(EngineError::Failed {
                id: "text.range.selector".to_string(),
                message: format!("the range `{name}` ends at {to} and begins at {from}"),
            });
        }
        let Some(words) = words_of(node) else {
            return Err(EngineError::Failed {
                id: "text.range.selector".to_string(),
                message: format!("the paragraph `{id}` has no words to put a range in"),
            });
        };
        let length = length_of(&words);
        if to > length {
            return Err(EngineError::Failed {
                id: "text.range.selector".to_string(),
                message: format!("the range `{name}` ends at {to} and the text is {length} characters long"),
            });
        }
        // A name is the range's own, so a node of another kind with
        // that name is in the way and is not overwritten.
        if node.children.iter().any(|child| child.name == name && child.kind != "text.selector") {
            return Err(EngineError::Failed {
                id: "text.range.selector".to_string(),
                message: format!("the paragraph `{id}` already has a `{name}`"),
            });
        }
        // The selector is a **child** of the paragraph: the range is in
        // the text, and the text is in the paragraph.
        let selector = match selector_of(node, &name) {
            Some(selector) => selector,
            None => session.document_mut()?.add_node_with_under(
                Some(id),
                name.clone(),
                "text.selector",
                None,
                json!({ "from": from, "to": to }),
            ),
        };
        let Some(node) = session.document_mut()?.node_mut(selector) else {
            return Err(EngineError::Failed {
                id: "text.range.selector".to_string(),
                message: format!("there is no range selector `{name}` in the paragraph `{id}`"),
            });
        };
        node.data["from"] = json!(from);
        node.data["to"] = json!(to);
        Ok(Outcome::changed(format!("the range `{name}` of the paragraph `{id}` is from {from} to {to}"))
            .with_data(json!({
                "paragraph": id,
                "selector": selector,
                "name": name,
                "from": from,
                "to": to,
            })))
    }
}

#[derive(Command)]
#[command(id = "text.range.selector.get", area = "text", layer = "text", icon = "list")]
pub struct GetRangeSelector {
    /// The paragraph the range is in.
    pub paragraph: NodeRef,
    /// What the range is called.
    pub name: Text,
}

impl GetRangeSelector {
    fn run(&self, session: &mut Session) -> Result<Outcome, EngineError> {
        let id = self.paragraph.0;
        let Some(node) = session.document().node(id) else {
            return Err(EngineError::Failed {
                id: "text.range.selector.get".to_string(),
                message: format!("there is no node `{id}`"),
            });
        };
        if node.kind != "text.paragraph" {
            return Err(EngineError::Failed {
                id: "text.range.selector.get".to_string(),
                message: format!("the node `{id}` is a `{}` and not a paragraph", node.kind),
            });
        }
        let name = self.name.0.clone();
        let Some(selector) = selector_of(node, &name) else {
            let names = selectors_of(node).into_iter().map(|(_, name)| name).collect::<Vec<_>>().join(", ");
            return Err(EngineError::Failed {
                id: "text.range.selector.get".to_string(),
                message: format!(
                    "there is no range selector `{name}` in the paragraph `{id}`: the ranges are {names}"
                ),
            });
        };
        let Some(node) = session.document().node(selector) else {
            return Err(EngineError::Failed {
                id: "text.range.selector.get".to_string(),
                message: format!("there is no range selector `{name}` in the paragraph `{id}`"),
            });
        };
        let from = from_of(node).unwrap_or(0);
        let to = to_of(node).unwrap_or(0);
        Ok(Outcome::new(format!("the range `{name}` of the paragraph `{id}`")).with_data(json!({
            "paragraph": id,
            "selector": selector,
            "name": name,
            "from": from,
            "to": to,
            "characters": to.saturating_sub(from),
        })))
    }
}
