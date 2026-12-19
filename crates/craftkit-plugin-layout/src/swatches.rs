//! The **swatches** and the **composite fonts**: resources the document refers
//! to by name.
//!
//! A **swatch** is a name and a colour, `#rrggbb`. A **composite font** is a
//! name and its entries: for each entry, the characters it is for and the
//! family it draws them in — the entry with no characters is the base entry.
//!
//! The rules:
//!
//! - a resource has a **name**: an empty name is refused;
//! - a resource's name is **unique** in the document: a second resource of
//!   the same name is refused, and the refusal names it;
//! - a colour that is not `#rrggbb` is refused;
//! - the entries of a composite font are a **list of objects**, each naming
//!   the family it draws its characters in; a list that is not a list, a
//!   list with no entry, an entry that is not an object and an entry with no
//!   family are refused, and so are characters that are not text;
//! - the document holds its resources as nodes under it, and its evaluated
//!   facts report `swatches` and `fonts` in the order they were added.

use craftkit_derive::commands;

use craftkit_sdk::serde_json::{Value as Json, json};
use craftkit_sdk::{EngineError, Node, NodeRef, Outcome, Session, Text};

/// The kind of a **swatch** node.
const SWATCH_KIND: &str = "layout.swatch";

/// The kind of a **composite font** node.
const FONT_KIND: &str = "layout.font";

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

/// The **swatches** of a document, as they are reported: each one's id, name
/// and colour, in the order they were added.
pub fn swatches_of(document: &Node) -> Json {
    let swatches: Vec<Json> = document
        .children
        .iter()
        .filter(|child| child.kind == SWATCH_KIND)
        .map(|child| {
            json!({
                "id": child.id,
                "name": child.name,
                "colour": child.data.get("colour").cloned().unwrap_or(Json::Null),
            })
        })
        .collect();
    json!(swatches)
}

/// The **composite fonts** of a document, as they are reported: each one's
/// id, name and entries, in the order they were added.
pub fn fonts_of(document: &Node) -> Json {
    let fonts: Vec<Json> = document
        .children
        .iter()
        .filter(|child| child.kind == FONT_KIND)
        .map(|child| {
            json!({
                "id": child.id,
                "name": child.name,
                "entries": child.data.get("entries").cloned().unwrap_or_else(|| json!([])),
            })
        })
        .collect();
    json!(fonts)
}

/// The **entries** of a composite font, checked: a list of objects, each
/// naming the family it draws its characters in.
fn checked_entries(entries: &Json, id: &str) -> Result<Vec<Json>, EngineError> {
    let Some(list) = entries.as_array() else {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: format!("{entries} is not a list of entries: a composite font's entries are a list"),
        });
    };
    if list.is_empty() {
        return Err(EngineError::Failed {
            id: id.to_string(),
            message: "a composite font has entries".to_string(),
        });
    }
    let mut checked: Vec<Json> = Vec::with_capacity(list.len());
    for entry in list {
        let Some(map) = entry.as_object() else {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: format!("{entry} is not an entry: an entry is an object"),
            });
        };
        let family = map
            .get("family")
            .and_then(|family| family.as_str())
            .map(|family| family.trim())
            .unwrap_or_default();
        if family.is_empty() {
            return Err(EngineError::Failed {
                id: id.to_string(),
                message: "an entry names the family it draws its characters in".to_string(),
            });
        }
        let characters = match map.get("characters") {
            Some(characters) => match characters.as_str() {
                Some(characters) => characters.to_string(),
                None => {
                    return Err(EngineError::Failed {
                        id: id.to_string(),
                        message: format!("{characters} is not text: the characters of an entry are text"),
                    });
                }
            },
            None => String::new(),
        };
        let mut entry = map.clone();
        entry.insert("characters".to_string(), json!(characters));
        entry.insert("family".to_string(), json!(family));
        checked.push(Json::Object(entry));
    }
    Ok(checked)
}

commands! {
    /// **Add** a colour swatch to a document.
    ///
    /// A swatch is a name and a colour, `#rrggbb`, and a second swatch of the
    /// same name is refused.
    layout.swatch.add {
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
            /// The colour of the swatch, as `#rrggbb`.
            colour: Text,
        },
        run: {
            let id = "layout.swatch.add".to_string();
            let document = self.document.0;
            let node = document_of(session, &id, document)?;
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed { id, message: "a swatch has a name".to_string() });
            }
            if node.children.iter().any(|child| child.kind == SWATCH_KIND && child.name == name) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the document already has a swatch named `{name}`"),
                });
            }
            let colour = match craftkit_sdk::Colour::from_hex(self.colour.0.trim()) {
                Ok(_) => self.colour.0.trim().to_ascii_lowercase(),
                Err(why) => return Err(EngineError::Failed { id, message: why }),
            };
            let swatch = session.document_mut()?.add_node_with_under(
                Some(document),
                name.clone(),
                SWATCH_KIND,
                None,
                json!({ "colour": colour }),
            );
            Ok(Outcome::changed(format!("added the swatch `{name}`")).with_data(json!({
                "document": document,
                "id": swatch,
                "name": name,
                "colour": colour,
            })))

        }
    }

    /// **Add** a composite font to a document.
    ///
    /// A composite font is a name and its entries: each entry names the
    /// characters it is for and the family it draws them in, and the entry
    /// with no characters is the base entry. A second composite font of the
    /// same name is refused.
    layout.font.composite.add {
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
            /// Its entries, as a list of objects with `characters` and
            /// `family`.
            entries: Json,
        },
        run: {
            let id = "layout.font.composite.add".to_string();
            let document = self.document.0;
            let node = document_of(session, &id, document)?;
            let name = self.name.0.trim().to_string();
            if name.is_empty() {
                return Err(EngineError::Failed {
                    id,
                    message: "a composite font has a name".to_string(),
                });
            }
            if node.children.iter().any(|child| child.kind == FONT_KIND && child.name == name) {
                return Err(EngineError::Failed {
                    id,
                    message: format!("the document already has a composite font named `{name}`"),
                });
            }
            let entries = checked_entries(&self.entries, &id)?;
            let font = session.document_mut()?.add_node_with_under(
                Some(document),
                name.clone(),
                FONT_KIND,
                None,
                json!({ "entries": Json::Array(entries.clone()) }),
            );
            Ok(Outcome::changed(format!("added the composite font `{name}`")).with_data(json!({
                "document": document,
                "id": font,
                "name": name,
                "entries": Json::Array(entries),
            })))

        }
    }
}
