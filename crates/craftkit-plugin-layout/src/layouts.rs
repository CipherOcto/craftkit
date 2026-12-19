//! The **layout** of a page: the alternate layout it takes and the liquid
//! rule it follows.
//!
//! A layout may change with the page it is on: a page says which
//! **alternate layout** it takes and which **liquid rule** it follows,
//! and a page that says nothing takes what its **spread** says. The
//! layout a page takes is therefore **derived** — the page's own saying
//! if it has one, and the spread's otherwise — so it cannot be out of
//! date with the document.
//!
//! The rules:
//!
//! - a **layout** is one the tree knows: `portrait`, `landscape` or
//!   `square`, and a layout that is not one of those is refused by name;
//! - a **liquid rule** is one the tree knows: `off`, `scale`, `recenter`,
//!   `guide_based`, `object_based` or `controlled_by_parent`, and a rule
//!   that is not one of those is refused by name;
//! - an **empty** layout or rule takes the saying away, so a page or a
//!   spread that once said something says nothing again;
//! - a node that is not a page or a spread may neither say a layout nor
//!   say a liquid rule.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Document, EngineError, Node, NodeRef, Outcome, Text};

/// The **layouts** the tree knows: the alternate layouts a page or a
/// spread may take.
pub const LAYOUTS: [&str; 3] = ["portrait", "landscape", "square"];

/// The **liquid rules** the tree knows: what a page's contents follow when
/// the page changes size.
pub const LIQUID_RULES: [&str; 6] =
    ["off", "scale", "recenter", "guide_based", "object_based", "controlled_by_parent"];

/// The **alternate layout** a node itself says, if it says one the tree
/// knows.
pub fn layout_said(node: &Node) -> Option<&'static str> {
    let layout = node.data.get("layout")?.as_str()?;
    let name = layout.trim().to_ascii_lowercase();
    LAYOUTS.iter().find(|known| **known == name).copied()
}

/// The **liquid rule** a node itself says, if it says one the tree knows.
pub fn liquid_said(node: &Node) -> Option<&'static str> {
    let rule = node.data.get("liquid")?.as_str()?;
    let name = rule.trim().to_ascii_lowercase();
    LIQUID_RULES.iter().find(|known| **known == name).copied()
}

/// The **alternate layout** a page takes: its own if it says one, and the
/// layout its spread says otherwise.
pub fn layout_of(document: &Document, page: u64) -> Option<&'static str> {
    let node = document.node(page)?;
    if let Some(layout) = layout_said(node) {
        return Some(layout);
    }
    let spread = crate::facing::spread_of(document, page)?;
    let spread_node = document.node(spread)?;
    layout_said(spread_node)
}

/// The **liquid rule** a page takes: its own if it says one, and the rule
/// its spread says otherwise.
pub fn liquid_of(document: &Document, page: u64) -> Option<&'static str> {
    let node = document.node(page)?;
    if let Some(rule) = liquid_said(node) {
        return Some(rule);
    }
    let spread = crate::facing::spread_of(document, page)?;
    let spread_node = document.node(spread)?;
    liquid_said(spread_node)
}

commands! {
    /// **Say** which alternate layout a page or a spread takes.
    ///
    /// A page that says nothing takes the layout its spread says. An
    /// empty layout takes the saying away.
    layout.alternate.set {
        area: "layout",
        layer: "layout",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The page or the spread.
            node: NodeRef,
            /// The layout: one of the tree's layouts, or an empty text to
            /// take the saying away.
            layout: Text,
        },
        run: {
            let command = "layout.alternate.set".to_string();
            let node = self.node.0;
            let Some(found) = session.document().node(node).cloned() else {
                return Err(EngineError::Failed {
                    id: command.clone(),
                    message: format!("there is no node `{node}`"),
                });
            };
            if found.kind != "layout.page" && found.kind != "layout.spread" {
                return Err(EngineError::Failed {
                    id: command.clone(),
                    message: format!("the node `{node}` is a `{}` and not a page or a spread", found.kind),
                });
            }
            let name = self.layout.0.trim().to_ascii_lowercase();
            let layout = if name.is_empty() {
                None
            } else {
                let Some(known) = LAYOUTS.iter().find(|known| **known == name).copied() else {
                    return Err(EngineError::Failed {
                        id: command.clone(),
                        message: format!(
                            "`{}` is not a layout: it is one of {}",
                            self.layout.0.trim(),
                            LAYOUTS.join(", ")
                        ),
                    });
                };
                Some(known)
            };
            if let Some(target) = session.document_mut()?.node_mut(node) {
                match layout {
                    Some(layout) => target.data["layout"] = json!(layout),
                    None => {
                        if let Some(map) = target.data.as_object_mut() {
                            map.remove("layout");
                        }
                    }
                }
            }
            Ok(Outcome::changed(match layout {
                Some(layout) => format!("the node `{node}` takes the layout `{layout}`"),
                None => format!("the node `{node}` says nothing about its layout"),
            })
            .with_data(
                json!({ "node": node, "layout": layout.map(|layout| json!(layout)).unwrap_or(Json::Null) }),
            ))

        }
    }

    /// **Say** which liquid rule a page or a spread follows.
    ///
    /// A page that says nothing follows the liquid rule its spread says.
    /// An empty rule takes the saying away.
    layout.liquid.set {
        area: "layout",
        layer: "layout",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The page or the spread.
            node: NodeRef,
            /// The liquid rule: one of the tree's rules, or an empty text
            /// to take the saying away.
            rule: Text,
        },
        run: {
            let command = "layout.liquid.set".to_string();
            let node = self.node.0;
            let Some(found) = session.document().node(node).cloned() else {
                return Err(EngineError::Failed {
                    id: command.clone(),
                    message: format!("there is no node `{node}`"),
                });
            };
            if found.kind != "layout.page" && found.kind != "layout.spread" {
                return Err(EngineError::Failed {
                    id: command.clone(),
                    message: format!("the node `{node}` is a `{}` and not a page or a spread", found.kind),
                });
            }
            let name = self.rule.0.trim().to_ascii_lowercase();
            let rule = if name.is_empty() {
                None
            } else {
                let Some(known) = LIQUID_RULES.iter().find(|known| **known == name).copied() else {
                    return Err(EngineError::Failed {
                        id: command.clone(),
                        message: format!(
                            "`{}` is not a liquid rule: it is one of {}",
                            self.rule.0.trim(),
                            LIQUID_RULES.join(", ")
                        ),
                    });
                };
                Some(known)
            };
            if let Some(target) = session.document_mut()?.node_mut(node) {
                match rule {
                    Some(rule) => target.data["liquid"] = json!(rule),
                    None => {
                        if let Some(map) = target.data.as_object_mut() {
                            map.remove("liquid");
                        }
                    }
                }
            }
            Ok(Outcome::changed(match rule {
                Some(rule) => format!("the node `{node}` follows the liquid rule `{rule}`"),
                None => format!("the node `{node}` says nothing about its liquid rule"),
            })
            .with_data(json!({ "node": node, "rule": rule.map(|rule| json!(rule)).unwrap_or(Json::Null) })))

        }
    }
}
