//! The **rules** the document holds: the visibility rules, the form fields,
//! the tags, the preflight rules and the state of an item.
//!
//! A document may hold five kinds of rule, each evaluated when it is read:
//!
//! - a **visibility rule** names an item and says whether it holds; an item
//!   with a rule that does not hold is not visible, and an item whose rules
//!   all hold is visible;
//! - a **form field** is a named control on the document — its kind and its
//!   value — read back as it was added;
//! - a **tag** is a name applied to an item, and it is a fact of the item;
//! - a **preflight rule** is a named check the document runs; the document's
//!   evaluated facts report every rule that is broken and the items that
//!   break it;
//! - a **state** is the name of the state a multi-state item is in, and it is
//!   a fact of the item.
//!
//! The rules:
//!
//! - a rule names something that is **in the document**: a node that is not
//!   there, an item that is not an item and a node that is not a document
//!   are refused;
//! - an empty **name** is refused, and a form field or a preflight rule whose
//!   name the document already holds is refused by name;
//! - a **form field kind** and a **preflight check** are closed tables, and a
//!   name the tree does not know is refused by name;
//! - a **locked** item may not be tagged or put into a state, like every
//!   other edit of an item;
//! - nothing is written before every check.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{Bool, Document, EngineError, Node, NodeRef, Outcome, Session, Text};

use crate::items::{item_of, may_edit};

/// The kind of a **visibility rule** node.
const VISIBILITY_KIND: &str = "layout.rule.visibility";

/// The kind of a **form field** node.
const FIELD_KIND: &str = "layout.form.field";

/// The kind of a **preflight rule** node.
const PREFLIGHT_KIND: &str = "layout.preflight.rule";

/// The kinds of **form field** the tree knows.
pub const FIELD_KINDS: [&str; 7] = ["text", "checkbox", "radio", "combo", "list", "button", "signature"];

/// The **checks** a preflight rule may run.
pub const CHECKS: [&str; 4] = ["alt_text", "hidden", "overflow", "tag"];

/// The **document** a command is about.
fn document_of(session: &Session, command: &str, document: u64) -> Result<Node, EngineError> {
    let Some(node) = session.document().node(document) else {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("there is no document `{document}`"),
        });
    };
    if node.kind != "layout.document" {
        return Err(EngineError::Failed {
            id: command.to_string(),
            message: format!("the node `{document}` is a `{}` and not a document", node.kind),
        });
    }
    Ok(node.clone())
}

/// The **tag** of an item, as it is reported: its name, or none.
pub fn tag_of(item: &Node) -> Json {
    match item.data.get("tag").and_then(|tag| tag.as_str()) {
        Some(tag) => json!(tag),
        None => Json::Null,
    }
}

/// The **state** of an item, as it is reported: its name, or none.
pub fn state_of(item: &Node) -> Json {
    match item.data.get("state").and_then(|state| state.as_str()) {
        Some(state) => json!(state),
        None => Json::Null,
    }
}

/// Whether an item is **visible**: it is visible unless a visibility rule
/// naming it does not hold.
pub fn visible_of(document: &Document, item: &Node) -> bool {
    document
        .walk()
        .filter(|rule| rule.kind == VISIBILITY_KIND)
        .filter(|rule| rule.data.get("item").and_then(Json::as_u64) == Some(item.id))
        .all(|rule| rule.data.get("holds").and_then(Json::as_bool) == Some(true))
}

/// The **form fields** of a document, as they are reported: each one's id,
/// name, kind and value, in the order they were added.
pub fn form_fields_of(document: &Node) -> Json {
    let fields: Vec<Json> = document
        .children
        .iter()
        .filter(|child| child.kind == FIELD_KIND)
        .map(|child| {
            json!({
                "id": child.id,
                "name": child.name,
                "kind": child.data.get("kind").cloned().unwrap_or(Json::Null),
                "value": child.data.get("value").cloned().unwrap_or(Json::Null),
            })
        })
        .collect();
    json!(fields)
}

/// Whether an item **breaks** a check.
fn breaks(check: &str, document: &Document, item: &Node) -> bool {
    match check {
        "alt_text" => crate::items::alt_of(item).is_none(),
        "hidden" => item.muted || !visible_of(document, item),
        "overflow" => crate::frametext::overflow_of(document, item),
        "tag" => tag_of(item).as_str().is_none(),
        _ => false,
    }
}

/// The **preflight report** of a document: each preflight rule the document
/// breaks, with the items that break it, in the order the rules were added.
pub fn preflight_report(document: &Document) -> Json {
    let mut report: Vec<Json> = Vec::new();
    for rule in document.walk().filter(|node| node.kind == PREFLIGHT_KIND) {
        let check = rule.data.get("check").and_then(Json::as_str).unwrap_or_default();
        let items: Vec<Json> = document
            .walk()
            .filter(|item| item.kind.starts_with("layout.item.") && breaks(check, document, item))
            .map(|item| json!(item.id))
            .collect();
        if items.is_empty() {
            continue;
        }
        report.push(json!({
            "id": rule.id,
            "rule": rule.name,
            "check": check,
            "items": items,
        }));
    }
    json!(report)
}

commands! {
    /// **Add** a visibility rule to a document.
    ///
    /// A visibility rule names an item and says whether it holds: an item
    /// with a rule that does not hold is hidden, and an item whose rules
    /// all hold is visible.
    layout.rule.visibility.add {
        area: "layout",
        layer: "layout",
        icon: "eye",
        mutates,
        undoable,
        params: {
            /// The document it goes in.
            document: NodeRef,
            /// The item the rule is about.
            item: NodeRef,
            /// Whether the rule holds.
            holds: Bool,
        },
        run: {
            let id = "layout.rule.visibility.add".to_string();
            let document = self.document.0;
            let node = document_of(session, &id, document)?;
            let item = self.item.0;
            let target = item_of(session, &id, item)?;
            let holds = self.holds.0;
            let name = format!("visibility of {}", target.name);
            let rule = session.document_mut()?.add_node_with_under(
                Some(node.id),
                name,
                VISIBILITY_KIND,
                None,
                json!({ "item": item, "holds": holds }),
            );
            Ok(Outcome::changed(format!("added a visibility rule for `{}`", target.name)).with_data(json!({
                "document": document,
                "id": rule,
                "item": item,
                "holds": holds,
            })))
        }
    }

    /// **Add** a form field to a document.
    ///
    /// A form field is a name, a kind and a value, and the document's
    /// evaluated facts report it as it was added.
    layout.form.field.add {
        area: "layout",
        layer: "layout",
        icon: "plus",
        mutates,
        undoable,
        params: {
            /// The document it goes in.
            document: NodeRef,
            /// What to call it.
            name: Text,
            /// What kind of field it is: `text`, `checkbox`, `radio`,
            /// `combo`, `list`, `button` or `signature`.
            kind: Text,
            /// The value of the field, when it has one.
            value: Option<Text>,
        },
        run: {
            let id = "layout.form.field.add".to_string();
            let document = self.document.0;
            let node = document_of(session, &id, document)?;
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed { id, message: "a form field has a name".to_string() });
            }
            if node.children.iter().any(|child| child.kind == FIELD_KIND && child.name == name) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the document already has a form field named `{name}`"),
                });
            }
            let kind = self.kind.0.trim().to_ascii_lowercase();
            if !FIELD_KINDS.contains(&kind.as_str()) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "`{kind}` is not a kind of form field: a form field is one of {}",
                        FIELD_KINDS.join(", ")
                    ),
                });
            }
            let value = match self.value.as_ref() {
                Some(value) => json!(value.0),
                None => Json::Null,
            };
            let field = session.document_mut()?.add_node_with_under(
                Some(document),
                name.clone(),
                FIELD_KIND,
                None,
                json!({ "kind": kind, "value": value }),
            );
            Ok(Outcome::changed(format!("added the form field `{name}`")).with_data(json!({
                "document": document,
                "id": field,
                "name": name,
                "kind": kind,
                "value": value,
            })))
        }
    }

    /// **Apply** a tag to an item.
    ///
    /// The tag is a name on the item, and it is read back as a fact of the
    /// item.
    layout.tag.apply {
        area: "layout",
        layer: "layout",
        icon: "tag",
        mutates,
        undoable,
        params: {
            /// The item the tag is applied to.
            item: NodeRef,
            /// The tag, as a name.
            tag: Text,
        },
        run: {
            let id = "layout.tag.apply".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            let tag = self.tag.0.trim().to_string();
            if tag.is_empty() {
                return Err(EngineError::Failed { id, message: "a tag has a name".to_string() });
            }
            let document = session.document_mut()?;
            if let Some(node) = document.node_mut(item) {
                node.data["tag"] = json!(tag);
            }
            Ok(Outcome::changed(format!("tagged `{}` as `{tag}`", node.name)).with_data(json!({
                "item": item,
                "tag": tag,
            })))
        }
    }

    /// **Add** a preflight rule to a document.
    ///
    /// A preflight rule is a name and a check the document runs; the
    /// document's evaluated facts report every rule that is broken and the
    /// items that break it.
    layout.preflight.rule.add {
        area: "layout",
        layer: "layout",
        icon: "list",
        mutates,
        undoable,
        params: {
            /// The document it goes in.
            document: NodeRef,
            /// What to call the rule.
            name: Text,
            /// The check the rule runs: `alt_text`, `hidden`, `overflow` or
            /// `tag`.
            check: Text,
        },
        run: {
            let id = "layout.preflight.rule.add".to_string();
            let document = self.document.0;
            let node = document_of(session, &id, document)?;
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "a preflight rule has a name".to_string(),
                });
            }
            if node.children.iter().any(|child| child.kind == PREFLIGHT_KIND && child.name == name) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the document already has a preflight rule named `{name}`"),
                });
            }
            let check = self.check.0.trim().to_ascii_lowercase();
            if !CHECKS.contains(&check.as_str()) {
                return Err(EngineError::Failed {
                    id,
                    message: format!(
                        "`{check}` is not a check the tree runs: a preflight rule checks one of {}",
                        CHECKS.join(", ")
                    ),
                });
            }
            let rule = session.document_mut()?.add_node_with_under(
                Some(document),
                name.clone(),
                PREFLIGHT_KIND,
                None,
                json!({ "check": check }),
            );
            Ok(Outcome::changed(format!("added the preflight rule `{name}`")).with_data(json!({
                "document": document,
                "id": rule,
                "name": name,
                "check": check,
            })))
        }
    }

    /// **Set** the state a multi-state item is in.
    ///
    /// The state is a name, and the item's evaluated facts report it.
    layout.item.state.set {
        area: "layout",
        layer: "layout",
        icon: "rect",
        mutates,
        undoable,
        params: {
            /// The item.
            item: NodeRef,
            /// The state the item is in.
            state: Text,
        },
        run: {
            let id = "layout.item.state.set".to_string();
            let item = self.item.0;
            let node = item_of(session, &id, item)?;
            may_edit(session, &node, &id)?;
            let state = self.state.0.trim().to_string();
            if state.is_empty() {
                return Err(EngineError::Failed { id, message: "a state has a name".to_string() });
            }
            let document = session.document_mut()?;
            if let Some(node) = document.node_mut(item) {
                node.data["state"] = json!(state);
            }
            Ok(Outcome::changed(format!("`{}` is in the state `{state}`", node.name)).with_data(json!({
                "item": item,
                "state": state,
            })))
        }
    }
}
