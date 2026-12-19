//! The **shuffled spread**.
//!
//! A spread's pages stand in a row, and a **shuffle rule** is the order
//! they are put in: a list of the spread's pages, one for each of them,
//! in the order they are to stand.
//!
//! The rule is a **fact of the spread** and it is **applied** when it is
//! set: the pages of the spread stand in the rule's order afterwards. A
//! rule is a permutation of the spread's own pages —
//!
//! - a rule that names a page that is not in the spread is refused by
//!   name;
//! - a rule that names a page twice is refused by name;
//! - a rule that leaves a page of the spread out is refused by name.
//!
//! A node that is not a spread has no pages to shuffle, and it is refused.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Outcome};

/// The **pages** of a spread, in the order they stand.
fn pages_of(node: &Node) -> Vec<u64> {
    node.children.iter().filter(|child| child.kind == "layout.page").map(|child| child.id).collect()
}

/// The **shuffle rule** of a spread, as it was last set, or nothing.
pub fn shuffle_of(node: &Node) -> Json {
    node.data.get("shuffle").cloned().unwrap_or(Json::Null)
}

commands! {
    /// **Put** the pages of a spread in the order a rule gives.
    ///
    /// The rule is a list of the spread's pages, one for each of them,
    /// in the order they are to stand. It is kept on the spread and the
    /// pages stand in its order afterwards.
    layout.spread.shuffle.set {
        area: "layout",
        layer: "layout",
        icon: "arrows",
        mutates,
        undoable,
        params: {
            /// The spread.
            spread: NodeRef,
            /// The order of its pages: a list of the spread's own pages.
            pages: Json,
        },
        run: {
            let command = "layout.spread.shuffle.set".to_string();
            let spread = self.spread.0;
            let Some(node) = session.document().node(spread).cloned() else {
                return Err(EngineError::Failed {
                    id: command.clone(),
                    message: format!("there is no spread `{spread}`"),
                });
            };
            if node.kind != "layout.spread" {
                return Err(EngineError::Failed {
                    id: command.clone(),
                    message: format!("the node `{spread}` is a `{}` and not a spread", node.kind),
                });
            }
            let current = pages_of(&node);
            let Some(given) = self.pages.as_array() else {
                return Err(EngineError::Failed {
                    id: command.clone(),
                    message: "the pages of a rule are a list of pages".to_string(),
                });
            };
            let mut order: Vec<u64> = Vec::new();
            for entry in given {
                let Some(id) = entry.as_u64().filter(|id| *id > 0) else {
                    return Err(EngineError::Failed {
                        id: command.clone(),
                        message: format!("the rule names `{entry}` and that is not a page"),
                    });
                };
                if !current.contains(&id) {
                    return Err(EngineError::Failed {
                        id: command.clone(),
                        message: format!("the rule names the page `{id}` and it is not in the spread `{spread}`"),
                    });
                }
                if order.contains(&id) {
                    return Err(EngineError::Failed {
                        id: command.clone(),
                        message: format!("the rule names the page `{id}` twice"),
                    });
                }
                order.push(id);
            }
            for page in &current {
                if !order.contains(page) {
                    return Err(EngineError::Failed {
                        id: command.clone(),
                        message: format!("the rule leaves out the page `{page}`"),
                    });
                }
            }
            let mut children = node.children.clone();
            let slots: Vec<usize> = children
                .iter()
                .enumerate()
                .filter(|(_, child)| child.kind == "layout.page")
                .map(|(index, _)| index)
                .collect();
            for (at, slot) in slots.iter().enumerate() {
                let Some(next) = order.get(at) else { continue };
                let Some(page) = session.document().node(*next).cloned() else { continue };
                children[*slot] = std::sync::Arc::new(page);
            }
            if let Some(target) = session.document_mut()?.node_mut(spread) {
                target.children = children;
                target.data["shuffle"] = json!(order);
            }
            Ok(Outcome::changed(format!("the pages of the spread `{spread}` stand in the rule's order"))
                .with_data(json!({ "spread": spread, "pages": order })))

        }
    }
}
